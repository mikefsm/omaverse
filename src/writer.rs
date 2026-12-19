//! Writing a sermon: a page of plain Markdown and nothing else.
//!
//! An outline is a thing of sections that open and close. A sermon is prose,
//! and what prose wants is a column of text and no apparatus. This is that
//! way of writing, modelled on Omawrite, the Markdown writing app that ships
//! with Omarchy (github.com/omacom/omawrite, MIT, David Heinemeier Hansson):
//! the file is shown as it is written, its markers greyed back and its
//! emphasis drawn, in one column of a typewriter's face.
//!
//! What it does while typing is Omawrite's too. Return ends a paragraph with
//! a blank line and carries a list on; Backspace takes that blank line back
//! in one; Tab nests a list item and Shift+Tab lifts it out; and bold, italic,
//! strikethrough and a link are a key each.
//!
//! Everything here works on text and offsets, counted in characters as a
//! text buffer counts them. Nothing here is a widget.

use crate::docview::{self, Emphasis};
use crate::interlinear::Interlinear;

/// How a run of a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A `#`, a list's bullet, a rule: there, but greyed back.
    Marker,
    Heading,
    Strong,
    Em,
    Code,
    Strike,
    Underline,
    Quote,
    Link,
    /// The words a note is attached to.
    Note,
    /// A prompt: something for the preacher to do, not to say.
    Prompt,
    /// The markers of emphasis and of a link, out of sight until the caret
    /// comes to them.
    Hidden,
}

/// A run within a line, in characters from the line's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paint {
    pub from: usize,
    pub to: usize,
    pub look: Look,
}

/// A line as it is to be drawn, and whether it is prose, which is what is
/// checked for spelling.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Painted {
    pub runs: Vec<Paint>,
    pub prose: bool,
}

/// A fence of code: the character it is made of, and how many.
fn fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let mark = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = trimmed.chars().take_while(|c| *c == mark).count();
    // A backtick fence's word may not hold a backtick: that is inline code.
    (run >= 3 && !(mark == '`' && trimmed[run..].contains('`'))).then_some((mark, run))
}

/// What marks a quotation as a prompt: a note to the preacher -- pause here,
/// show the map -- that is on the page and is not said. It is a callout, as
/// other Markdown programs write them, and so is read by them as a quotation.
pub const PROMPT: &str = "[!prompt]";

/// Where a prompt's words begin on the line that opens it, past its `>` and
/// its label; nothing for any other line.
pub fn prompt_opens(line: &str) -> Option<usize> {
    let chars: Vec<char> = line.chars().collect();
    let lead = chars.iter().take_while(|c| **c == ' ' || **c == '\t').count();
    if chars.get(lead) != Some(&'>') {
        return None;
    }
    let label = lead + 1 + chars[lead + 1..].iter().take_while(|c| **c == ' ').count();
    let said: String = chars[label..].iter().take(PROMPT.len()).collect();
    if !said.eq_ignore_ascii_case(PROMPT) {
        return None;
    }
    let end = label + PROMPT.len();
    Some(end + chars[end..].iter().take_while(|c| **c == ' ').count())
}

/// For each line of a page, whether it is part of a prompt: the line that
/// opens one, and the quoted lines that follow it without a break.
pub fn prompts(text: &str) -> Vec<bool> {
    let mut within = false;
    text.lines()
        .map(|line| {
            let quoted = line.trim_start().starts_with('>');
            within = quoted && (within || prompt_opens(line).is_some());
            within
        })
        .collect()
}

/// Ctrl+Shift+M: make the paragraph the caret is in a prompt, or, if it is
/// one, an ordinary paragraph again.
pub fn toggle_prompt(text: &str, caret: usize) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let caret = caret.min(chars.len());
    let (from, to) = (line_start(&chars, caret), line_end(&chars, caret));
    let line: String = chars[from..to].iter().collect();
    let lead = line.chars().take_while(|c| *c == ' ' || *c == '\t').count();
    let (new, shift): (String, isize) = match prompt_opens(&line) {
        Some(words) => {
            let kept: String = line.chars().take(lead).chain(line.chars().skip(words)).collect();
            (kept, -((words - lead) as isize))
        }
        None => {
            // A quotation is given the label; anything else, the whole mark.
            let rest: String = line.chars().skip(lead).collect();
            let body = rest.strip_prefix('>').map(|r| r.trim_start()).unwrap_or(&rest);
            let made = format!("{}> {PROMPT} {body}", " ".repeat(lead));
            let grown = made.chars().count() as isize - line.chars().count() as isize;
            (made, grown)
        }
    };
    let at = (caret as isize + shift).max((from + lead) as isize) as usize;
    let at = at.min(from + new.chars().count());
    Edit { from, to, text: new, select: (at, at) }
}

/// A line of three or more `-`, `*` or `_`, with or without spaces between:
/// a rule across the page, not a list and not emphasis.
fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3
        && matches!(marks[0], '-' | '*' | '_')
        && marks.iter().all(|c| *c == marks[0])
        && line.len() - line.trim_start().len() <= 3
}

/// Where a list item's marker ends, spaces after it included: `- `, `12. `.
fn list_marker(chars: &[char]) -> Option<usize> {
    let lead = chars.iter().take_while(|c| **c == ' ' || **c == '\t').count();
    let mut at = lead;
    match chars.get(at) {
        Some('-' | '+' | '*') => at += 1,
        Some(c) if c.is_ascii_digit() => {
            while chars.get(at).is_some_and(|c| c.is_ascii_digit()) {
                at += 1;
            }
            if !matches!(chars.get(at), Some('.' | ')')) {
                return None;
            }
            at += 1;
        }
        // A list within a list is counted in letters, `a.`, or in Roman
        // numerals, `iv.`. Only one set in from the margin is taken for one:
        // at the margin, `a. ` may as well be the start of a sentence.
        Some(c) if lead > 0 && c.is_ascii_lowercase() => {
            let run = chars[at..].iter().take_while(|c| c.is_ascii_lowercase()).count();
            let roman = run <= 7 && chars[at..at + run].iter().all(|c| "ivxlc".contains(*c));
            if run > 1 && !roman {
                return None;
            }
            at += run;
            if !matches!(chars.get(at), Some('.' | ')')) {
                return None;
            }
            at += 1;
        }
        _ => return None,
    }
    let spaces = chars[at..].iter().take_while(|c| **c == ' ' || **c == '\t').count();
    (spaces > 0).then_some(at + spaces)
}

/// How many characters in the lines of a paragraph are to begin once they
/// run on: under the words of a list item, past its bullet or its count, and
/// under the first line of anything set in beneath one.
pub fn hang(line: &str) -> Option<usize> {
    let chars: Vec<char> = line.chars().collect();
    if blank(&chars) {
        return None;
    }
    if !is_rule(line) {
        if let Some(end) = list_marker(&chars) {
            return Some(end);
        }
    }
    let lead = chars.iter().take_while(|c| **c == ' ' || **c == '\t').count();
    (lead > 0).then_some(lead)
}

/// The lists of a page: for each line that is an item, which list it is an
/// item of; the longest bullet or count in each list; and the lines that are
/// code, where nothing is a list.
fn lists(lines: &[Vec<char>]) -> (Vec<Option<usize>>, Vec<usize>, Vec<bool>) {
    // The lists open above the line in hand: how far in each is, and which
    // of the lists met so far it is.
    let mut open: Vec<(usize, usize)> = Vec::new();
    // The longest bullet or count in each list, and the list each line is in.
    let mut longest: Vec<usize> = Vec::new();
    let mut list_of: Vec<Option<usize>> = vec![None; lines.len()];
    let mut fenced: Option<(char, usize)> = None;
    let mut skip = vec![false; lines.len()];
    for (n, line) in lines.iter().enumerate() {
        let raw: String = line.iter().collect();
        // Code is set as it is written.
        match (fenced, fence(&raw)) {
            (Some((mark, run)), Some((m, r))) if m == mark && r >= run => fenced = None,
            (None, Some(found)) => fenced = Some(found),
            (None, None) => {}
            _ => {}
        }
        if fenced.is_some() || fence(&raw).is_some() {
            skip[n] = true;
            continue;
        }
        if blank(line) {
            continue;
        }
        let column = columns(line);
        while open.last().is_some_and(|(c, _)| *c > column) {
            open.pop();
        }
        let item = list_marker(line).filter(|_| !is_rule(&raw));
        let Some(end) = item else {
            // Words at the depth of a list, and not of it, are its end.
            if open.last().is_some_and(|(c, _)| *c == column) {
                open.pop();
            }
            continue;
        };
        let lead = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
        let list = match open.last() {
            Some((c, list)) if *c == column => *list,
            _ => {
                longest.push(0);
                open.push((column, longest.len() - 1));
                longest.len() - 1
            }
        };
        longest[list] = longest[list].max(end - lead);
        list_of[n] = Some(list);
    }
    (list_of, longest, skip)
}

/// Every item of every list on a page: which list it is in, how many
/// characters in it begins, and where its bullet or count ends.
pub fn list_items(text: &str) -> Vec<Option<(usize, usize, usize)>> {
    let lines: Vec<Vec<char>> = text.lines().map(|l| l.chars().collect()).collect();
    let (list_of, _, _) = lists(&lines);
    lines
        .iter()
        .zip(list_of)
        .map(|(line, list)| {
            let lead = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
            Some((list?, lead, list_marker(line)?))
        })
        .collect()
}

/// For every line of a page, how its paragraph is to be set: how many
/// characters in its lines begin once they run on, and how many characters of
/// room are to be let in after its bullet or count. The items of one list do
/// not all have counts of one length -- `i.` and `iii.`, `9.` and `10.` -- and
/// the room is what makes their words begin in line with one another all the
/// same.
pub fn hangs(text: &str) -> Vec<Option<(usize, usize)>> {
    let lines: Vec<Vec<char>> = text.lines().map(|l| l.chars().collect()).collect();
    let (list_of, longest, skip) = lists(&lines);
    lines
        .iter()
        .enumerate()
        .map(|(n, line)| {
            if skip[n] {
                return None;
            }
            let raw: String = line.iter().collect();
            let end = hang(&raw)?;
            let Some(list) = list_of[n] else { return Some((end, 0)) };
            let lead = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
            Some((end, longest[list] - (end - lead)))
        })
        .collect()
}

/// How the items of an ordered list are counted: in numbers at the margin,
/// in letters a step in, in Roman numerals a step further, and round again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Count {
    Number,
    Letter,
    Roman,
}

impl Count {
    fn at(depth: usize) -> Count {
        match depth % 3 {
            0 => Count::Number,
            1 => Count::Letter,
            _ => Count::Roman,
        }
    }

    fn write(self, number: u64) -> String {
        let number = number.max(1);
        match self {
            Count::Number => number.to_string(),
            Count::Letter => {
                // a to z, and then aa, ab.
                let mut left = number;
                let mut out = Vec::new();
                while left > 0 {
                    left -= 1;
                    out.push((b'a' + (left % 26) as u8) as char);
                    left /= 26;
                }
                out.iter().rev().collect()
            }
            Count::Roman => {
                let mut left = number.min(399);
                let mut out = String::new();
                for (value, mark) in
                    [(100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")]
                {
                    while left >= value {
                        out.push_str(mark);
                        left -= value;
                    }
                }
                out
            }
        }
    }

    fn read(self, body: &str) -> Option<u64> {
        match self {
            Count::Number => body.parse().ok(),
            Count::Letter => body.chars().try_fold(0u64, |sum, c| {
                c.is_ascii_lowercase().then(|| sum * 26 + (c as u64 - 'a' as u64 + 1))
            }),
            Count::Roman => {
                let values: Option<Vec<u64>> = body
                    .chars()
                    .map(|c| match c {
                        'i' => Some(1),
                        'v' => Some(5),
                        'x' => Some(10),
                        'l' => Some(50),
                        'c' => Some(100),
                        _ => None,
                    })
                    .collect();
                let values = values.filter(|v| !v.is_empty())?;
                Some((0..values.len()).fold(0i64, |sum, n| {
                    let less = values.get(n + 1).is_some_and(|next| *next > values[n]);
                    sum + if less { -(values[n] as i64) } else { values[n] as i64 }
                }) as u64)
            }
        }
    }
}

/// An item of an ordered list: where its count begins, the count itself,
/// and where the count ends, which is where its `.` or `)` stands.
fn ordered(line: &[char]) -> Option<(usize, String, usize)> {
    list_marker(line)?;
    let lead = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
    let body: String = line[lead..].iter().take_while(|c| c.is_ascii_alphanumeric()).collect();
    (!body.is_empty()).then(|| (lead, body.clone(), lead + body.chars().count()))
}

/// What comes after an item counted in letters or Roman numerals. An `i.`
/// may be either; which is told by how its list began, with `a.` or with `i.`.
fn next_lettered(chars: &[char], from: usize, marker: &str) -> Option<String> {
    let body: String = marker.chars().take_while(|c| c.is_ascii_lowercase()).collect();
    if body.is_empty() {
        return None;
    }
    let column = columns(&chars[from..]);
    let mut first = body.clone();
    let mut at = from;
    while at > 0 {
        let start = line_start(chars, at - 1);
        let line = &chars[start..at - 1];
        at = start;
        if blank(line) || columns(line) > column {
            continue;
        }
        if columns(line) < column {
            break;
        }
        match ordered(line) {
            Some((_, above, _)) if above.chars().all(|c| c.is_ascii_lowercase()) => first = above,
            _ => break,
        }
    }
    let count = if first == "i" {
        Count::Roman
    } else if first == "a" || body.chars().count() == 1 {
        Count::Letter
    } else {
        Count::Roman
    };
    Some(format!("{}{}", count.write(count.read(&body)? + 1), &marker[body.len()..]))
}

/// The lines of the list that these lines are part of: its items, the lines
/// set in under them, and the blank lines between.
fn list_block(lines: &[Vec<char>], first: usize, last: usize) -> (usize, usize) {
    let belongs = |line: &Vec<char>| {
        line[0].is_whitespace() || (list_marker(line).is_some() && !is_rule(&line.iter().collect::<String>()))
    };
    let (mut top, mut bottom) = (first, last);
    while let Some(above) = (0..top).rev().find(|n| !blank(&lines[*n])) {
        if !belongs(&lines[above]) {
            break;
        }
        top = above;
    }
    while let Some(below) = (bottom + 1..lines.len()).find(|n| !blank(&lines[*n])) {
        if !belongs(&lines[below]) {
            break;
        }
        bottom = below;
    }
    (top, bottom)
}

/// Count the ordered items of a list afresh: each in the way of its depth,
/// and each one more than the item before it at that depth.
fn renumber(lines: &mut [Vec<char>]) {
    // What is open above the line in hand: how far in, and the count it has
    // reached, or nothing for an item with a bullet.
    let mut open: Vec<(usize, Option<u64>)> = Vec::new();
    for line in lines.iter_mut() {
        if blank(line) || list_marker(line).is_none() || is_rule(&line.iter().collect::<String>()) {
            continue;
        }
        let column = columns(line);
        while open.last().is_some_and(|(c, _)| *c > column) {
            open.pop();
        }
        let before = open.last().filter(|(c, _)| *c == column).map(|(_, count)| *count);
        if before.is_some() {
            open.pop();
        }
        let Some((lead, body, end)) = ordered(line) else {
            open.push((column, None));
            continue;
        };
        let depth = open.iter().filter(|(_, count)| count.is_some()).count();
        let number = match before {
            Some(Some(count)) => count + 1,
            // A list at the margin may begin where it was told to.
            _ if depth == 0 => body.parse().unwrap_or(1),
            _ => 1,
        };
        open.push((column, Some(number)));
        let mut counted: Vec<char> = line[..lead].to_vec();
        counted.extend(Count::at(depth).write(number).chars());
        counted.extend_from_slice(&line[end..]);
        *line = counted;
    }
}

/// Work out how every line of a document is drawn. The caret is a line and a
/// place in it; the markers of whatever it stands in are left showing.
pub fn paint(text: &str, caret: Option<(usize, usize)>) -> Vec<Painted> {
    let mut out = Vec::new();
    let mut in_front = text.lines().next().is_some_and(|l| l.trim_end() == "---");
    let mut open: Option<(char, usize)> = None;
    let prompted = prompts(text);

    for (n, raw) in text.lines().enumerate() {
        let chars: Vec<char> = raw.chars().collect();
        let whole = |look| vec![Paint { from: 0, to: chars.len(), look }];
        if in_front {
            if n > 0 && raw.trim_end() == "---" {
                in_front = false;
            }
            out.push(Painted { runs: whole(Look::Marker), prose: false });
            continue;
        }
        if let Some((mark, run)) = open {
            // Only a fence of the same kind, at least as long, closes it.
            let closes = fence(raw).is_some_and(|(m, r)| m == mark && r >= run)
                && raw.trim().chars().all(|c| c == mark);
            if closes {
                open = None;
            }
            out.push(Painted { runs: whole(if closes { Look::Marker } else { Look::Code }), prose: false });
            continue;
        }
        if let Some(found) = fence(raw) {
            open = Some(found);
            out.push(Painted { runs: whole(Look::Marker), prose: false });
            continue;
        }
        if raw.trim().is_empty() {
            out.push(Painted::default());
            continue;
        }

        let mut runs = Vec::new();
        let mut prose = true;
        let hashes = chars.iter().take_while(|c| **c == '#').count();
        let lead = chars.iter().take_while(|c| c.is_whitespace()).count();
        if (1..=6).contains(&hashes) && chars.get(hashes).is_none_or(|c| c.is_whitespace()) {
            let gap = chars[hashes..].iter().take_while(|c| c.is_whitespace()).count();
            runs.push(Paint { from: 0, to: hashes + gap, look: Look::Marker });
            runs.push(Paint { from: hashes + gap, to: chars.len(), look: Look::Heading });
            prose = false;
        } else if is_rule(raw) {
            out.push(Painted { runs: whole(Look::Marker), prose: false });
            continue;
        } else if chars.get(lead) == Some(&'>') {
            let mut end = lead + chars[lead..].iter().take_while(|c| **c == '>').count();
            if chars.get(end) == Some(&' ') {
                end += 1;
            }
            // A prompt's label is part of its mark.
            let end = prompt_opens(raw).unwrap_or(end);
            let prompt = prompted.get(n).copied().unwrap_or(false);
            runs.push(Paint { from: 0, to: end, look: Look::Marker });
            runs.push(Paint { from: end, to: chars.len(), look: if prompt { Look::Prompt } else { Look::Quote } });
        } else if let Some(end) = list_marker(&chars) {
            runs.push(Paint { from: 0, to: end, look: Look::Marker });
        }

        // The markers of what the caret is in or against stay in sight, so
        // that what is being edited is never hidden.
        let here = caret.filter(|(line, _)| *line == n).map(|(_, at)| at);
        let shown = |from: usize, to: usize| here.is_some_and(|at| at >= from && at <= to);
        let hide = |runs: &mut Vec<Paint>, from: usize, to: usize, within: (usize, usize)| {
            if !shown(within.0, within.1) && to > from {
                runs.push(Paint { from, to, look: Look::Hidden });
            }
        };

        for span in docview::emphasis(raw) {
            let look = match span.kind {
                Emphasis::Strong => Look::Strong,
                Emphasis::Em => Look::Em,
                Emphasis::Code => Look::Code,
                Emphasis::Underline => Look::Underline,
            };
            runs.push(Paint { from: span.text.0, to: span.text.1, look });
            hide(&mut runs, span.whole.0, span.text.0, span.whole);
            hide(&mut runs, span.text.1, span.whole.1, span.whole);
        }
        for (from, to) in struck(&chars) {
            runs.push(Paint { from: from + 2, to: to - 2, look: Look::Strike });
            hide(&mut runs, from, from + 2, (from, to));
            hide(&mut runs, to - 2, to, (from, to));
        }
        for (open, close, end) in links(&chars) {
            runs.push(Paint { from: open + 1, to: close, look: Look::Link });
            hide(&mut runs, open, open + 1, (open, end));
            hide(&mut runs, close, end, (open, end));
        }
        for anchor in docview::anchors(raw) {
            runs.push(Paint { from: anchor.text.0, to: anchor.text.1, look: Look::Note });
            runs.push(Paint { from: anchor.span.0, to: anchor.text.0, look: Look::Hidden });
            runs.push(Paint { from: anchor.text.1, to: anchor.span.1, look: Look::Hidden });
        }
        out.push(Painted { runs, prose });
    }
    out
}

/// Put `<u>` and `</u>` about what is selected, or take them away if they
/// are there already. With nothing selected the pair is put down empty, the
/// caret between.
pub fn toggle_underline(text: &str, start: usize, end: usize) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()).max(start.min(chars.len())));
    let (open, close) = (['<', 'u', '>'], ['<', '/', 'u', '>']);
    let selected: String = chars[start..end].iter().collect();
    if start >= 3 && chars[start - 3..start] == open && chars[end..].starts_with(&close) {
        return Edit { from: start - 3, to: end + 4, text: selected, select: (start - 3, end - 3) };
    }
    if end - start >= 7 && chars[start..].starts_with(&open) && chars[..end].ends_with(&close) {
        let inner: String = chars[start + 3..end - 4].iter().collect();
        return Edit { from: start, to: end, text: inner, select: (start, end - 7) };
    }
    Edit { from: start, to: end, text: format!("<u>{selected}</u>"), select: (start + 3, end + 3) }
}

/// `~~struck~~`: where each begins and ends, markers included.
fn struck(chars: &[char]) -> Vec<(usize, usize)> {
    let pair = |at: usize| chars.get(at) == Some(&'~') && chars.get(at + 1) == Some(&'~');
    let mut found = Vec::new();
    let mut at = 0;
    while at + 1 < chars.len() {
        if !pair(at) {
            at += 1;
            continue;
        }
        match (at + 3..chars.len()).find(|&close| pair(close)) {
            Some(close) => {
                found.push((at, close + 2));
                at = close + 2;
            }
            None => break,
        }
    }
    found
}

/// `[words](where)`: the opening bracket, the closing one, and the end.
fn links(chars: &[char]) -> Vec<(usize, usize, usize)> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        // `[^id]` is a note, not a link.
        if chars[at] != '[' || chars.get(at + 1) == Some(&'^') {
            at += 1;
            continue;
        }
        let close = (at + 1..chars.len()).find(|&n| chars[n] == ']' || chars[n] == '[');
        match close {
            Some(close) if chars[close] == ']' && chars.get(close + 1) == Some(&'(') => {
                match (close + 2..chars.len()).find(|&n| chars[n] == ')') {
                    Some(end) => {
                        found.push((at, close, end + 1));
                        at = end + 1;
                    }
                    None => break,
                }
            }
            _ => at += 1,
        }
    }
    found
}

// ---- what the keys do ------------------------------------------------------

/// A change to make: put `text` in place of what lies between `from` and
/// `to`, and leave the selection where `select` says, in the text as changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub from: usize,
    pub to: usize,
    pub text: String,
    pub select: (usize, usize),
}

impl Edit {
    fn insert(from: usize, to: usize, text: &str) -> Edit {
        let after = from + text.chars().count();
        Edit { from, to, text: text.to_string(), select: (after, after) }
    }
}

fn line_start(chars: &[char], at: usize) -> usize {
    chars[..at].iter().rposition(|c| *c == '\n').map_or(0, |n| n + 1)
}

fn line_end(chars: &[char], at: usize) -> usize {
    chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |n| at + n)
}

fn blank(chars: &[char]) -> bool {
    chars.iter().all(|c| c.is_whitespace())
}

/// Whether a place is inside a fenced run of code, where nothing is clever.
fn inside_fence(chars: &[char], at: usize) -> bool {
    let before: String = chars[..line_start(chars, at)].iter().collect();
    let mut open: Option<(char, usize)> = None;
    for line in before.lines() {
        match (open, fence(line)) {
            (Some((mark, run)), Some((m, r))) if m == mark && r >= run => open = None,
            (None, Some(found)) => open = Some(found),
            _ => {}
        }
    }
    open.is_some()
}

/// Return. A paragraph ends with a blank line after it; a list goes on to
/// its next item, and an empty item ends the list; and a soft break, or one
/// inside code, is a single new line.
pub fn smart_return(text: &str, start: usize, end: usize, soft: bool) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()).max(start.min(chars.len())));
    if soft || inside_fence(&chars, start) {
        return Edit::insert(start, end, "\n");
    }
    let from = line_start(&chars, start);
    let head = &chars[from..start];

    // A list item, or a quotation: what it began with begins the next line.
    let lead = head.iter().take_while(|c| **c == ' ' || **c == '\t').count();
    let quote = head[lead..].iter().take_while(|c| **c == '>').count();
    let marker_end = match quote {
        0 => list_marker(head),
        n => {
            let spaces = head[lead + n..].iter().take_while(|c| **c == ' ').count();
            (spaces > 0).then_some(lead + n + spaces)
        }
    };
    if let Some(marker_end) = marker_end {
        if blank(&head[marker_end..]) {
            // An item with nothing in it: the list is over.
            return Edit::insert(from, end, "\n");
        }
        let indent: String = head[..lead].iter().collect();
        let marker: String = head[lead..marker_end].iter().collect();
        let marker = marker.trim_end();
        let digits = marker.chars().take_while(|c| c.is_ascii_digit()).count();
        let next = match marker[..digits].parse::<u64>() {
            Ok(number) => format!("{}{}", number + 1, &marker[digits..]),
            Err(_) => next_lettered(&chars, from, marker).unwrap_or_else(|| marker.to_string()),
        };
        return Edit::insert(start, end, &format!("\n{indent}{next} "));
    }

    // A line that is already blank has nothing to stand apart from.
    let rest = &chars[end..line_end(&chars, end)];
    if blank(head) && blank(rest) {
        return Edit::insert(start, end, "\n");
    }
    Edit::insert(start, end, "\n\n")
}

/// Backspace, where it stands just after the blank line that ended a
/// paragraph: both breaks go at once, as both came at once. Anywhere else it
/// is an ordinary Backspace, and this says nothing.
pub fn backspace_break(text: &str, caret: usize) -> Option<Edit> {
    let chars: Vec<char> = text.chars().collect();
    if caret < 2 || caret > chars.len() || chars[caret - 2] != '\n' || chars[caret - 1] != '\n' {
        return None;
    }
    let start = caret - 2;
    let end = line_end(&chars, caret);
    if blank(&chars[caret..end]) {
        // On a blank line the pair may be one break that was written and
        // one that was there before: both go only where a gap is left.
        if blank(&chars[line_start(&chars, start)..start]) || end >= chars.len() {
            return None;
        }
        let below = &chars[end + 1..line_end(&chars, end + 1)];
        if !blank(below) {
            return None;
        }
    }
    Some(Edit { from: start, to: caret, text: String::new(), select: (start, start) })
}

/// How far in a line begins, a tab running to the next stop of four.
fn columns(line: &[char]) -> usize {
    line.iter()
        .take_while(|c| **c == ' ' || **c == '\t')
        .fold(0, |column, c| if *c == '\t' { column + 4 - column % 4 } else { column + 1 })
}

/// Tab and Shift+Tab on a list: the items the selection touches go four
/// spaces deeper, or come back out. Anything that is not a list is left to
/// Tab's own devices, and this says nothing.
pub fn indent_list(text: &str, start: usize, end: usize, outdent: bool) -> Option<Edit> {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()));
    let from = line_start(&chars, start);
    let to = line_end(&chars, end.saturating_sub(1).max(start));
    if inside_fence(&chars, from) || inside_fence(&chars, to) {
        return None;
    }
    let block: String = chars[from..to].iter().collect();
    let lines: Vec<Vec<char>> = block.split('\n').map(|l| l.chars().collect()).collect();
    let item = |line: &[char]| list_marker(line).is_some() && !is_rule(&line.iter().collect::<String>());
    let filled: Vec<&Vec<char>> = lines.iter().filter(|l| !blank(l)).collect();
    // It begins at an item and holds only what belongs to one: other items,
    // blank lines, and lines indented under them.
    if !filled.first().is_some_and(|l| item(l))
        || filled.iter().any(|l| !l[0].is_whitespace() && !item(l))
    {
        return None;
    }
    // Every line moves by the same step, so the nesting among them is kept;
    // and none is lifted further than the shallowest can go.
    let shallowest = filled.iter().map(|l| columns(l)).min().unwrap_or(0);
    let step: isize = if outdent { -(shallowest.min(4) as isize) } else { 4 };
    let moved: Vec<String> = lines
        .iter()
        .map(|line| {
            if blank(line) {
                return line.iter().collect();
            }
            let lead = line.iter().take_while(|c| **c == ' ' || **c == '\t').count();
            let mut rest: String = line[lead..].iter().collect();
            let column = (columns(line) as isize + step).max(0) as usize;
            // Letters are read as a count only away from the margin, so an
            // item coming out to it is given a number before it gets there.
            if let (0, Some((_, body, end))) = (column, ordered(line)) {
                if body.parse::<u64>().is_err() {
                    rest = format!("1{}", line[end..].iter().collect::<String>());
                }
            }
            format!("{}{rest}", " ".repeat(column))
        })
        .collect();
    let new = moved.join("\n");
    // An ordered list is counted again, so that an item gone deeper is `a.`
    // and those it left behind close up.
    if lines.iter().any(|line| ordered(line).is_some()) {
        let before: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
        let first = chars[..from].iter().filter(|c| **c == '\n').count();
        let last = first + lines.len() - 1;
        let mut after = before.clone();
        for (n, line) in moved.iter().enumerate() {
            after[first + n] = line.chars().collect();
        }
        let (top, bottom) = list_block(&after, first, last);
        renumber(&mut after[top..=bottom]);
        let offset = |lines: &[Vec<char>], n: usize| lines[..n].iter().map(|l| l.len() + 1).sum::<usize>();
        let select = if start == end {
            // The caret stays in its word, counted from the end of its line.
            let from_end = (from + lines[0].len()).saturating_sub(start);
            let begins = offset(&after, first);
            let at = begins + after[first].len().saturating_sub(from_end);
            (at, at)
        } else {
            (offset(&after, first), offset(&after, last) + after[last].len())
        };
        let block: Vec<String> = after[top..=bottom].iter().map(|l| l.iter().collect()).collect();
        return Some(Edit {
            from: offset(&before, top),
            to: offset(&before, bottom) + before[bottom].len(),
            text: block.join("\n"),
            select,
        });
    }
    let grown = new.chars().count() as isize - (to - from) as isize;
    let select = if start == end {
        // The caret stays in its word.
        let first = moved[0].chars().count() as isize - lines[0].len() as isize;
        let at = (start as isize + first).max(from as isize) as usize;
        (at, at)
    } else {
        (from, (to as isize + grown) as usize)
    };
    Some(Edit { from, to, text: new, select })
}

/// Bold, italic or strikethrough, on and off. Around a selection the marker
/// is put on, or taken off where it is already there. With nothing selected
/// a pair is written with the caret between; and at the end of what is
/// marked, the caret steps out past the marker so that typing goes on plain.
pub fn toggle_wrap(text: &str, start: usize, end: usize, marker: &str) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()).max(start.min(chars.len())));
    let mark: Vec<char> = marker.chars().collect();
    let size = mark.len();
    let is_mark = |at: usize| chars.get(at) == Some(&mark[0]);
    // A marker counts only as a whole run of its character, so that the `*`
    // of `**bold**` is not taken for italic. `***` is both at once.
    let run_before = |at: usize| (0..at).rev().take_while(|n| is_mark(*n)).count();
    let run_after = |at: usize| (at..chars.len()).take_while(|n| is_mark(*n)).count();
    let holds = |run: usize| run == size || (mark[0] == '*' && run == 3);

    if start == end {
        if holds(run_after(start)) && run_before(start) == 0 {
            let past = start + size;
            return Edit { from: start, to: start, text: String::new(), select: (past, past) };
        }
        let at = start + size;
        return Edit { from: start, to: start, text: format!("{marker}{marker}"), select: (at, at) };
    }
    let selected: String = chars[start..end].iter().collect();
    let length = end - start;
    if holds(run_before(start)) && holds(run_after(end)) {
        return Edit {
            from: start - size,
            to: end + size,
            text: selected,
            select: (start - size, end - size),
        };
    }
    if length >= 2 * size && holds(run_after(start).min(length)) && holds(run_before(end).min(length)) {
        let inner: String = chars[start + size..end - size].iter().collect();
        return Edit { from: start, to: end, text: inner, select: (start, end - 2 * size) };
    }
    Edit {
        from: start,
        to: end,
        text: format!("{marker}{selected}{marker}"),
        select: (start + size, end + size),
    }
}

/// A link around the selection, with where it goes ready to be typed over;
/// or, with nothing selected, a link whose words are.
pub fn link(text: &str, start: usize, end: usize) -> Edit {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()).max(start.min(chars.len())));
    if start == end {
        let words = "link text";
        return Edit {
            from: start,
            to: end,
            text: format!("[{words}](url)"),
            select: (start + 1, start + 1 + words.len()),
        };
    }
    let selected: String = chars[start..end].iter().collect();
    let url = start + (end - start) + 3;
    Edit { from: start, to: end, text: format!("[{selected}](url)"), select: (url, url + 3) }
}

/// A line with each `--` made the dash it was typed for. Two hyphens and no
/// more: a row of three or more is a rule, or something else, and is left.
pub fn dashes(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut n = 0;
    while n < chars.len() {
        let run = chars[n..].iter().take_while(|c| **c == '-').count();
        match run {
            0 => {
                out.push(chars[n]);
                n += 1;
            }
            2 => {
                out.push('\u{2014}');
                n += 2;
            }
            run => {
                out.extend(std::iter::repeat_n('-', run));
                n += run;
            }
        }
    }
    out
}

/// How many words there are to be said: the frontmatter is not among
/// them, and neither are the headings, which are the page's signposts, nor
/// the prompts, which are for the preacher alone.
pub fn word_count(text: &str) -> usize {
    counted(text).iter().map(|(_, words)| words).sum()
}

/// How many words are said under each heading, by the line the heading is
/// on. What is under a heading runs to the next one of its own rank or
/// above, so a point's count has its sub-points' within it.
pub fn section_counts(text: &str) -> Vec<(usize, usize)> {
    let lines = counted(text);
    let mut found = Vec::new();
    for (n, (rank, _)) in lines.iter().enumerate() {
        let Some(rank) = rank else { continue };
        let words = lines[n + 1..]
            .iter()
            .take_while(|(other, _)| other.is_none_or(|other| other > *rank))
            .map(|(_, words)| words)
            .sum();
        found.push((n, words));
    }
    found
}

/// Each line as the count has it: a heading's rank if it is one, and
/// otherwise the words on it that are said.
fn counted(text: &str) -> Vec<(Option<usize>, usize)> {
    let mut in_front = text.lines().next().is_some_and(|l| l.trim_end() == "---");
    let mut out = Vec::new();
    let prompted = prompts(text);
    for (n, line) in text.lines().enumerate() {
        if prompted[n] || is_note(line) {
            out.push((None, 0));
            continue;
        }
        if in_front {
            if n > 0 && line.trim_end() == "---" {
                in_front = false;
            }
            out.push((None, 0));
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && line.chars().nth(hashes).is_none_or(char::is_whitespace) {
            out.push((Some(hashes), 0));
            continue;
        }
        let words =
            without_calls(line).split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
        out.push((None, words));
    }
    out
}

/// Is this line a footnote, as it is written at the foot of the file:
/// `[^n1]: where the words are from`? A footnote is read and not said.
pub(crate) fn is_note(line: &str) -> bool {
    line.trim_start().strip_prefix("[^").and_then(|rest| rest.split_once("]:")).is_some_and(|(id, _)| {
        !id.is_empty() && !id.contains(char::is_whitespace)
    })
}

/// A line without the marks that call its footnotes, which are not words.
fn without_calls(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("[^") {
        let Some(end) = rest[at..].find(']').filter(|end| !rest[at..at + end].contains(char::is_whitespace)) else { break };
        out.push_str(&rest[..at]);
        rest = &rest[at + end + 1..];
    }
    out.push_str(rest);
    out
}

// ---- what is set beside the page -------------------------------------------

/// A sheet read as running text, a verse at a time: either what it was
/// glossed as, which is the writer's own English, or the words themselves.
/// Words not yet glossed leave a dot, so that the gap can be seen.
pub fn verses(sheet: &Interlinear, english: bool) -> Vec<(String, String)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for word in &sheet.words {
        let verse = word.verse.clone().unwrap_or_default();
        let said = match english {
            true => word.gloss.as_deref().map(str::trim).filter(|g| !g.is_empty()).unwrap_or("·").to_string(),
            false => word.text.clone(),
        };
        match out.last_mut() {
            // A word with no verse of its own belongs to the one before.
            Some((last, words)) if *last == verse || verse.is_empty() => {
                // A run of words not yet glossed is one gap, not a row of them.
                if !(said == "·" && words.last().is_some_and(|w| w == "·")) {
                    words.push(said);
                }
            }
            _ => out.push((verse, vec![said])),
        }
    }
    out.into_iter().map(|(verse, words)| (verse, words.join(" "))).collect()
}

/// The part of a book's outline that is about a passage: each line of it,
/// with how deep it sits under the section's own heading when it is a
/// heading itself. The section is the one given exactly those verses, the
/// outermost if several are; failing that, the smallest that holds them.
pub fn outline_of(outline: &str, passage: &crate::reference::Reference) -> Option<Vec<(Option<usize>, String)>> {
    use crate::docview::Line;
    use crate::reference::Reference;
    let lines: Vec<&str> = outline.lines().collect();
    let kinds = docview::classify(outline);
    let mut exact: Option<usize> = None;
    let mut holding: Option<(usize, usize)> = None;
    for (n, kind) in kinds.iter().enumerate() {
        let Line::Heading { marker, .. } = kind else { continue };
        let title = lines[n].get(*marker..).unwrap_or("").trim();
        // What the line beneath says wins over what the heading says.
        let beneath = (n + 1..kinds.len())
            .find(|m| kinds[*m] != Line::Blank)
            .filter(|m| kinds[*m] == Line::Ref)
            .and_then(|m| docview::ref_marker(lines[m]))
            .and_then(Reference::parse);
        let Some(covers) = beneath.or_else(|| crate::reference::in_title(title).map(|(r, _)| r)) else {
            continue;
        };
        if covers.start == passage.start && covers.end == passage.end {
            exact = Some(n);
            break;
        }
        if covers.start <= passage.start && passage.end <= covers.end {
            let size = docview::section_range(outline, n).1 - n;
            if holding.is_none_or(|(_, least)| size < least) {
                holding = Some((n, size));
            }
        }
    }
    let at = exact.or(holding.map(|(n, _)| n))?;
    let top = match kinds[at] {
        Line::Heading { depth, .. } => depth,
        _ => 0,
    };
    let (from, to) = docview::section_range(outline, at);
    let mut out = Vec::new();
    for n in from..to.min(lines.len()) {
        match &kinds[n] {
            Line::Heading { depth, marker } => out.push((
                Some(depth.saturating_sub(top)),
                lines[n].get(*marker..).unwrap_or("").trim().to_string(),
            )),
            Line::Body { .. } => out.push((None, lines[n].trim().to_string())),
            _ => {}
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looks(text: &str, caret: Option<(usize, usize)>) -> Vec<Vec<(usize, usize, Look)>> {
        paint(text, caret).into_iter().map(|l| l.runs.iter().map(|r| (r.from, r.to, r.look)).collect()).collect()
    }

    fn apply(text: &str, edit: &Edit) -> String {
        let chars: Vec<char> = text.chars().collect();
        let mut out: String = chars[..edit.from].iter().collect();
        out.push_str(&edit.text);
        out.extend(&chars[edit.to..]);
        out
    }

    #[test]
    fn a_heading_keeps_its_hashes_and_is_bold() {
        let painted = paint("## Opening\n\nIn the beginning.", None);
        assert_eq!(painted[0].runs, [
            Paint { from: 0, to: 3, look: Look::Marker },
            Paint { from: 3, to: 10, look: Look::Heading },
        ]);
        assert!(!painted[0].prose && painted[2].prose);
        assert!(painted[1].runs.is_empty());
        // A hash hard against a word is not a heading.
        assert!(paint("#hashtag", None)[0].runs.is_empty());
    }

    #[test]
    fn frontmatter_and_fenced_code_are_not_prose() {
        let painted = paint("---\ntitle: A\n---\n\ntext\n\n```\n**not bold**\n```\nafter", None);
        for n in [0, 1, 2] {
            assert_eq!(painted[n].runs, [Paint { from: 0, to: painted[n].runs[0].to, look: Look::Marker }]);
            assert!(!painted[n].prose);
        }
        assert!(painted[4].prose);
        assert_eq!(painted[6].runs[0].look, Look::Marker);
        assert_eq!(painted[7].runs, [Paint { from: 0, to: 12, look: Look::Code }]);
        assert_eq!(painted[8].runs[0].look, Look::Marker);
        assert!(painted[9].prose);
    }

    #[test]
    fn lists_quotes_and_rules_have_their_markers_greyed() {
        assert_eq!(looks("- one", None)[0], [(0, 2, Look::Marker)]);
        assert_eq!(looks("    12. twelve", None)[0], [(0, 8, Look::Marker)]);
        assert_eq!(looks("> said", None)[0], [(0, 2, Look::Marker), (2, 6, Look::Quote)]);
        assert_eq!(looks("- - -", None)[0], [(0, 5, Look::Marker)]);
        assert_eq!(looks("***", None)[0], [(0, 3, Look::Marker)]);
        assert!(looks("-not a list", None)[0].is_empty());
    }

    #[test]
    fn emphasis_hides_its_markers_until_the_caret_comes() {
        let away = looks("a **bold** word", None);
        assert_eq!(away[0], [(4, 8, Look::Strong), (2, 4, Look::Hidden), (8, 10, Look::Hidden)]);
        let inside = looks("a **bold** word", Some((0, 5)));
        assert_eq!(inside[0], [(4, 8, Look::Strong)]);
        // On the line, but not in it or against it: still hidden.
        assert_eq!(looks("a **bold** word", Some((0, 14)))[0].len(), 3);
        // And the caret on another line is no reason to show them.
        assert_eq!(looks("a **bold** word\nnext", Some((1, 2)))[0].len(), 3);
    }

    #[test]
    fn strikethrough_and_links_are_drawn() {
        assert_eq!(
            looks("~~gone~~", None)[0],
            [(2, 6, Look::Strike), (0, 2, Look::Hidden), (6, 8, Look::Hidden)]
        );
        assert_eq!(
            looks("see [here](http://x) now", None)[0],
            [(5, 9, Look::Link), (4, 5, Look::Hidden), (9, 20, Look::Hidden)]
        );
        assert_eq!(looks("see [here](http://x) now", Some((0, 12)))[0], [(5, 9, Look::Link)]);
        // A note's `[^id]` is not a link.
        assert!(links(&"x[^a] (y)".chars().collect::<Vec<_>>()).is_empty());
    }

    #[test]
    fn return_ends_a_paragraph_with_a_blank_line() {
        let text = "One.";
        let edit = smart_return(text, 4, 4, false);
        assert_eq!(apply(text, &edit), "One.\n\n");
        assert_eq!(edit.select, (6, 6));
        // On a blank line there is nothing to stand apart from.
        let text = "One.\n\n";
        assert_eq!(apply(text, &smart_return(text, 6, 6, false)), "One.\n\n\n");
        // In the middle of a paragraph, it is split into two.
        assert_eq!(apply("One two", &smart_return("One two", 3, 4, false)), "One\n\ntwo");
        // Shift+Return, and Return inside code, are a single line.
        assert_eq!(apply("One.", &smart_return("One.", 4, 4, true)), "One.\n");
        let code = "```\nlet a;";
        assert_eq!(apply(code, &smart_return(code, 10, 10, false)), "```\nlet a;\n");
    }

    #[test]
    fn return_carries_a_list_on_and_an_empty_item_ends_it() {
        assert_eq!(apply("- one", &smart_return("- one", 5, 5, false)), "- one\n- ");
        assert_eq!(apply("  * one", &smart_return("  * one", 7, 7, false)), "  * one\n  * ");
        assert_eq!(apply("9. nine", &smart_return("9. nine", 7, 7, false)), "9. nine\n10. ");
        assert_eq!(apply("3) c", &smart_return("3) c", 4, 4, false)), "3) c\n4) ");
        assert_eq!(apply("> said", &smart_return("> said", 6, 6, false)), "> said\n> ");
        let text = "- one\n- ";
        let edit = smart_return(text, 8, 8, false);
        assert_eq!(apply(text, &edit), "- one\n\n");
        assert_eq!(edit.select, (7, 7));
    }

    #[test]
    fn backspace_takes_a_paragraph_break_back_in_one() {
        let text = "One.\n\nTwo.";
        let edit = backspace_break(text, 6).unwrap();
        assert_eq!(apply(text, &edit), "One.Two.");
        assert_eq!(edit.select, (4, 4));
        // Straight after Return at the end of everything, there is no gap
        // to leave standing, so it is an ordinary Backspace.
        assert_eq!(backspace_break("One.\n\n", 6), None);
        // Above a paragraph that would be pulled up against, likewise.
        assert_eq!(backspace_break("One.\n\n\nTwo.", 6), None);
        // With a gap still left below, both go.
        assert!(backspace_break("One.\n\n\n\nTwo.", 6).is_some());
        assert_eq!(backspace_break("One.\nTwo.", 5), None);
        assert_eq!(backspace_break("x", 1), None);
    }

    #[test]
    fn tab_nests_a_list_item_and_shift_tab_lifts_it() {
        let text = "- one\n- two";
        let edit = indent_list(text, 8, 8, false).unwrap();
        assert_eq!(apply(text, &edit), "- one\n    - two");
        assert_eq!(edit.select, (12, 12), "the caret stays in its word");
        let nested = "- one\n    - two";
        let edit = indent_list(nested, 12, 12, true).unwrap();
        assert_eq!(apply(nested, &edit), text);
        assert_eq!(edit.select, (8, 8));
        // Several at once keep the nesting among them.
        let both = "- a\n  - b\ntext";
        assert_eq!(apply(both, &indent_list(both, 0, 9, false).unwrap()), "    - a\n      - b\ntext");
        // None is lifted further than the shallowest can go.
        let shallow = "  - a\n      - b";
        assert_eq!(apply(shallow, &indent_list(shallow, 0, 15, true).unwrap()), "- a\n    - b");
        // Prose, a rule and code leave Tab alone.
        assert_eq!(indent_list("just words", 3, 3, false), None);
        assert_eq!(indent_list("- - -", 1, 1, false), None);
        assert_eq!(indent_list("```\n- x", 6, 6, false), None);
    }

    #[test]
    fn an_ordered_list_within_a_list_is_lettered() {
        // Tab makes the second item the first of a list of its own, and the
        // third closes up behind it.
        let text = "1. one\n2. two\n3. three";
        let edit = indent_list(text, 13, 13, false).unwrap();
        assert_eq!(apply(text, &edit), "1. one\n    a. two\n2. three");
        assert_eq!(edit.select, (17, 17), "the caret stays in its word");
        // Shift+Tab brings it back to a number.
        let nested = "1. one\n    a. two\n2. three";
        let edit = indent_list(nested, 17, 17, true).unwrap();
        assert_eq!(apply(nested, &edit), text);
        assert_eq!(edit.select, (13, 13));
        // A step further in is counted in Roman numerals.
        let deep = "1. one\n    a. two\n    b. three";
        assert_eq!(apply(deep, &indent_list(deep, 30, 30, false).unwrap()), "1. one\n    a. two\n        i. three");
        // Bullets are left as they are, and so is a list under one.
        let bullets = "- one\n- two";
        assert_eq!(apply(bullets, &indent_list(bullets, 8, 8, false).unwrap()), "- one\n    - two");
        // A list elsewhere on the page is not touched.
        let two = "1. a\n2. b\n\nWords.\n\n5. e\n6. f";
        assert_eq!(apply(two, &indent_list(two, 8, 8, false).unwrap()), "1. a\n    a. b\n\nWords.\n\n5. e\n6. f");
    }

    #[test]
    fn return_carries_letters_and_numerals_on() {
        let text = "1. one\n    a. two";
        assert_eq!(apply(text, &smart_return(text, 17, 17, false)), "1. one\n    a. two\n    b. ");
        let roman = "1. one\n    a. two\n        i. three";
        assert_eq!(apply(roman, &smart_return(roman, 34, 34, false)), format!("{roman}\n        ii. "));
        // An `i.` that follows `h.` is a letter.
        let letters = "1. x\n    h. eight\n    i. nine";
        assert_eq!(apply(letters, &smart_return(letters, 30, 30, false)), format!("{letters}\n    j. "));
        assert_eq!(Count::Roman.write(14), "xiv");
        assert_eq!(Count::Roman.read("xiv"), Some(14));
        assert_eq!(Count::Letter.write(27), "aa");
        // At the margin a letter is a word, not a count.
        assert_eq!(list_marker(&"a. word".chars().collect::<Vec<_>>()), None);
    }

    #[test]
    fn a_list_item_runs_on_under_its_own_words() {
        assert_eq!(hang("1. one"), Some(3));
        assert_eq!(hang("    a. two"), Some(7));
        assert_eq!(hang("- three"), Some(2));
        assert_eq!(hang("    said under an item"), Some(4));
        assert_eq!(hang("Plain words."), None);
        assert_eq!(hang("- - -"), None);
        assert_eq!(hang("   "), None);
    }

    #[test]
    fn the_items_of_a_list_begin_their_words_in_line() {
        let text = "1. one\n    a. two\n        i. three\n        ii. four\n        iii. five\n    b. six\n        i. seven\n\nWords.\n\n9. nine\n10. ten";
        let set = hangs(text);
        // `i.` is let two characters of room, and `ii.` one, to match `iii.`.
        assert_eq!(set[2], Some((11, 2)));
        assert_eq!(set[3], Some((12, 1)));
        assert_eq!(set[4], Some((13, 0)));
        // A list further on is its own, though it is as deep.
        assert_eq!(set[6], Some((11, 0)));
        assert_eq!((set[1], set[5]), (Some((7, 0)), Some((7, 0))));
        assert_eq!(set[8], None);
        // And so with numbers: nine and ten.
        assert_eq!((set[10], set[11]), (Some((3, 1)), Some((4, 0))));
    }

    #[test]
    fn two_hyphens_are_a_dash_and_no_other_number_is() {
        assert_eq!(dashes("my heir.\" -- Gen. 15:3"), "my heir.\" \u{2014} Gen. 15:3");
        assert_eq!(dashes("word--word, well-known, ---, a - b"), "word\u{2014}word, well-known, ---, a - b");
    }

    #[test]
    fn a_prompt_is_marked_and_is_not_counted() {
        let text = "Said aloud here.\n\n> [!prompt] Pause. Let it sit.\n> Then go on.\n\n> A quotation, which is said.\n";
        assert_eq!(prompts(text), [false, false, true, true, false, false]);
        assert_eq!(word_count(text), 8, "three, and the quotation's five");
        // Nor is a footnote, or the mark that calls it.
        assert_eq!(word_count("Said here [^n1] and here.[^luther8]\n\n[^n1]: Not said at all.\n[^luther8]: Nor this.\n"), 4);
        assert_eq!(prompt_opens("> [!prompt] Pause"), Some(12));
        assert_eq!(prompt_opens(">[!PROMPT]Pause"), Some(10));
        assert_eq!(prompt_opens("> Pause"), None);
        // The key makes one, and unmakes it, the caret staying in its word.
        let made = toggle_prompt("One.\n\nPause here.", 9);
        assert_eq!(apply("One.\n\nPause here.", &made), "One.\n\n> [!prompt] Pause here.");
        assert_eq!(made.select, (21, 21));
        let back = toggle_prompt("One.\n\n> [!prompt] Pause here.", 21);
        assert_eq!(apply("One.\n\n> [!prompt] Pause here.", &back), "One.\n\nPause here.");
        assert_eq!(back.select, (9, 9));
        assert_eq!(apply("> said", &toggle_prompt("> said", 3)), "> [!prompt] said");
        // It is drawn as a prompt, its label greyed with its mark.
        let runs = &paint("> [!prompt] Pause", None)[0].runs;
        assert_eq!((runs[0].to, runs[0].look), (12, Look::Marker));
        assert_eq!(runs[1].look, Look::Prompt);
    }

    #[test]
    fn bold_goes_on_and_comes_off() {
        let text = "a word here";
        let on = toggle_wrap(text, 2, 6, "**");
        assert_eq!(apply(text, &on), "a **word** here");
        assert_eq!(on.select, (4, 8));
        // With the words selected inside their markers, it comes off.
        let bold = "a **word** here";
        let off = toggle_wrap(bold, 4, 8, "**");
        assert_eq!(apply(bold, &off), text);
        assert_eq!(off.select, (2, 6));
        // And so it does with the markers selected too.
        assert_eq!(apply(bold, &toggle_wrap(bold, 2, 10, "**")), text);
        // Italic inside bold is put on, not taken for the bold's own star.
        assert_eq!(apply(bold, &toggle_wrap(bold, 4, 8, "*")), "a ***word*** here");
        assert_eq!(apply("~~x~~", &toggle_wrap("~~x~~", 2, 3, "~~")), "x");
    }

    #[test]
    fn with_nothing_selected_a_pair_is_written_or_stepped_out_of() {
        let pair = toggle_wrap("ab", 1, 1, "**");
        assert_eq!(apply("ab", &pair), "a****b");
        assert_eq!(pair.select, (3, 3));
        // At the end of what is bold, the caret steps past the marker.
        let out = toggle_wrap("**word** x", 6, 6, "**");
        assert_eq!(out.text, "");
        assert_eq!(out.select, (8, 8));
    }

    #[test]
    fn a_link_is_made_ready_to_be_filled_in() {
        let around = link("see here now", 4, 8);
        assert_eq!(apply("see here now", &around), "see [here](url) now");
        assert_eq!(around.select, (11, 14), "where it goes is selected");
        let bare = link("x ", 2, 2);
        assert_eq!(apply("x ", &bare), "x [link text](url)");
        assert_eq!(bare.select, (3, 12));
    }

    #[test]
    fn words_are_counted_without_the_frontmatter() {
        assert_eq!(word_count("---\ntitle: A Sermon\n---\n\n# Opening\n\nIn the beginning — God.\n\n## Two more\n"), 4);
        assert_eq!(word_count("#hashtag is said\n# Not said"), 3);
        assert_eq!(word_count(""), 0);
        assert_eq!(word_count("- one\n- two ** --"), 2);
    }

    #[test]
    fn the_part_of_an_outline_about_a_passage_is_found() {
        use crate::reference::Reference;
        let outline = "---\ntitle: Genesis\n---\n\n# Creation — 1:1-2:3\n\n## Part One — 1:1\n\nIn the beginning.\n\n## Part Two — 1:2-2:3\n\n### Day One\n<!-- ref: 1:3-5 -->\n\nLight.\n\n# The Garden — 2:4-25\n\nEden.\n";
        let whole = outline_of(outline, &Reference::parse("Genesis 1:1-2:3").unwrap()).unwrap();
        assert_eq!(whole[0], (Some(0), "Creation — 1:1-2:3".to_string()));
        assert_eq!(whole[1], (Some(1), "Part One — 1:1".to_string()));
        assert_eq!(whole[2], (None, "In the beginning.".to_string()));
        assert_eq!(whole.last().unwrap(), &(None, "Light.".to_string()));
        assert!(!whole.iter().any(|(_, line)| line.contains("Eden") || line.contains("ref:")));
        // A section marked beneath its heading is found by that.
        let day = outline_of(outline, &Reference::parse("1:3-5").unwrap()).unwrap();
        assert_eq!(day, [(Some(0), "Day One".to_string()), (None, "Light.".to_string())]);
        // Verses no section is given exactly come from the smallest holding them.
        let within = outline_of(outline, &Reference::parse("1:6-8").unwrap()).unwrap();
        assert_eq!(within[0].1, "Part Two — 1:2-2:3");
        assert_eq!(outline_of(outline, &Reference::parse("9:1-7").unwrap()), None);
    }

    #[test]
    fn underline_is_put_on_and_taken_off() {
        let on = toggle_underline("a word here", 2, 6);
        assert_eq!(apply("a word here", &on), "a <u>word</u> here");
        assert_eq!(on.select, (5, 9));
        // Taken off with the words selected, or the words and their marks.
        assert_eq!(apply("a <u>word</u> here", &toggle_underline("a <u>word</u> here", 5, 9)), "a word here");
        assert_eq!(apply("a <u>word</u> here", &toggle_underline("a <u>word</u> here", 2, 13)), "a word here");
        let empty = toggle_underline("ab", 1, 1);
        assert_eq!(apply("ab", &empty), "a<u></u>b");
        assert_eq!(empty.select, (4, 4));
        assert_eq!(
            looks("<u>**x**</u>", None)[0][..3],
            [(3, 8, Look::Underline), (0, 3, Look::Hidden), (8, 12, Look::Hidden)]
        );
    }

    #[test]
    fn a_sheet_is_read_as_running_text_a_verse_at_a_time() {
        use crate::interlinear::Word;
        let mut sheet = Interlinear::parse("reference = \"John 1:1-2\"\nlanguage = \"greek\"\n").unwrap();
        for (n, (text, gloss, verse)) in
            [("Ἐν", Some("In"), "1:1"), ("ἀρχῇ", Some("beginning"), "1:1"), ("οὗτος", None, "1:2")]
                .into_iter()
                .enumerate()
        {
            let mut word = Word::new(format!("w{n}"), text);
            word.gloss = gloss.map(String::from);
            word.verse = Some(verse.into());
            sheet.words.push(word);
        }
        assert_eq!(
            verses(&sheet, true),
            [("1:1".to_string(), "In beginning".to_string()), ("1:2".to_string(), "·".to_string())]
        );
        assert_eq!(verses(&sheet, false)[0].1, "Ἐν ἀρχῇ");
    }
    #[test]
    fn a_heading_is_given_the_words_under_it_and_under_its_own() {
        let text = "# Title\n\none two\n\n## First\n\nthree four five\n\n### Within\n\nsix\n\n> [!prompt] pause here\n\n## Second\n\nseven eight[^n1]\n\n[^n1]: not said at all\n";
        assert_eq!(section_counts(text), [(0, 8), (4, 4), (8, 1), (14, 2)]);
        assert_eq!(word_count(text), 8);
    }
}
