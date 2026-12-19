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
        _ => return None,
    }
    let spaces = chars[at..].iter().take_while(|c| **c == ' ' || **c == '\t').count();
    (spaces > 0).then_some(at + spaces)
}

/// Work out how every line of a document is drawn. The caret is a line and a
/// place in it; the markers of whatever it stands in are left showing.
pub fn paint(text: &str, caret: Option<(usize, usize)>) -> Vec<Painted> {
    let mut out = Vec::new();
    let mut in_front = text.lines().next().is_some_and(|l| l.trim_end() == "---");
    let mut open: Option<(char, usize)> = None;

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
            runs.push(Paint { from: 0, to: end, look: Look::Marker });
            runs.push(Paint { from: end, to: chars.len(), look: Look::Quote });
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
            Err(_) => marker.to_string(),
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
            let rest: String = line[lead..].iter().collect();
            format!("{}{rest}", " ".repeat((columns(line) as isize + step).max(0) as usize))
        })
        .collect();
    let new = moved.join("\n");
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

/// How many words there are to be said: the frontmatter is not among
/// them, and neither are the headings, which are the page's signposts.
pub fn word_count(text: &str) -> usize {
    let mut in_front = text.lines().next().is_some_and(|l| l.trim_end() == "---");
    let mut count = 0;
    for (n, line) in text.lines().enumerate() {
        if in_front {
            if n > 0 && line.trim_end() == "---" {
                in_front = false;
            }
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && line.chars().nth(hashes).is_none_or(char::is_whitespace) {
            continue;
        }
        count += line.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    }
    count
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
}
