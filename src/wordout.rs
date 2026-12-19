//! A sermon as a document for a word processor: RTF, and Word's own `.docx`.
//!
//! Both are set as the sermon is printed: Times New Roman, three eighths of
//! an inch of margin, headings from twenty-four points down, the words at
//! sixteen, what is recorded of the sermon small at its head, its footnotes
//! at the foot of the page, and the page's number at the bottom right. Pages
//! has no format that can be written from outside it, and opens either of
//! these.
//!
//! Nothing here is a widget, and nothing here needs a library: RTF is text,
//! and a `.docx` is a few small files of XML in a zip, written here without
//! being packed down.

use crate::docview;

/// A stretch of words set one way, or the call of a footnote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    Text { text: String, bold: bool, italic: bool, underline: bool, code: bool },
    Call(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A heading, a single `#` being the first.
    Head(usize),
    /// An item of a list, with how many lists it is inside, and its bullet
    /// or count.
    Item { depth: usize, marker: String },
    /// Words, with how many lists they are set in under.
    Para { depth: usize, quoted: bool },
    /// A prompt: for the preacher, and set apart from what is said.
    Prompt { depth: usize },
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    pub runs: Vec<Run>,
    /// Whether a blank line stood before it.
    pub gap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sermon {
    pub title: String,
    pub about: Vec<String>,
    pub blocks: Vec<Block>,
    /// Each footnote, by the number it is called by.
    pub notes: Vec<(usize, Vec<Run>)>,
}

fn note_definition(line: &str) -> Option<(String, String)> {
    let rest = line.trim_start().strip_prefix("[^")?;
    let (id, words) = rest.split_once("]:")?;
    (!id.is_empty() && !id.contains(char::is_whitespace)).then(|| (id.to_string(), words.trim().to_string()))
}

/// A line's words as runs, its emphasis read and the marks that made it left
/// out, and its footnotes numbered as they are called.
fn runs(line: &str, numbers: &mut Vec<String>) -> Vec<Run> {
    // `--` is typed for a dash, and is set as one.
    let line = &crate::writer::dashes(line);
    let chars: Vec<char> = line.chars().collect();
    let mut looks = vec![[false; 4]; chars.len()];
    let mut hidden = vec![false; chars.len()];
    let mut calls: Vec<Option<String>> = vec![None; chars.len() + 1];
    for span in docview::emphasis(line) {
        let which = match span.kind {
            docview::Emphasis::Strong => 0,
            docview::Emphasis::Em => 1,
            docview::Emphasis::Underline => 2,
            docview::Emphasis::Code => 3,
        };
        for look in looks.iter_mut().take(span.text.1).skip(span.text.0) {
            look[which] = true;
        }
        for at in (span.whole.0..span.text.0).chain(span.text.1..span.whole.1) {
            hidden[at] = true;
        }
    }
    for anchor in docview::anchors(line) {
        for at in (anchor.span.0..anchor.text.0).chain(anchor.text.1..anchor.span.1) {
            hidden[at] = true;
        }
        calls[anchor.span.1] = Some(anchor.id.clone());
    }
    let mut at = 0;
    while at + 1 < chars.len() {
        if chars[at] == '[' && chars[at + 1] == '^' && !hidden[at] {
            if let Some(close) = (at + 2..chars.len()).find(|n| chars[*n] == ']') {
                let id: String = chars[at + 2..close].iter().collect();
                if !id.is_empty() && !id.contains(char::is_whitespace) {
                    for gone in hidden.iter_mut().take(close + 1).skip(at) {
                        *gone = true;
                    }
                    calls[close + 1] = Some(id);
                    at = close + 1;
                    continue;
                }
            }
        }
        at += 1;
    }
    let mut out = Vec::new();
    let mut call = |out: &mut Vec<Run>, id: &Option<String>| {
        let Some(id) = id else { return };
        let number = match numbers.iter().position(|n| n == id) {
            Some(at) => at + 1,
            None => {
                numbers.push(id.clone());
                numbers.len()
            }
        };
        out.push(Run::Call(number));
    };
    let mut at = 0;
    while at < chars.len() {
        call(&mut out, &calls[at]);
        let mut to = at + 1;
        while to < chars.len() && hidden[to] == hidden[at] && looks[to] == looks[at] && calls[to].is_none() {
            to += 1;
        }
        if !hidden[at] {
            let [bold, italic, underline, code] = looks[at];
            out.push(Run::Text { text: chars[at..to].iter().collect(), bold, italic, underline, code });
        }
        at = to;
    }
    call(&mut out, &calls[chars.len()]);
    out
}

/// Read a sermon into what a word processor is to be told of it.
pub fn read(text: &str, title: &str, about: &[String]) -> Sermon {
    let lines: Vec<&str> = text.lines().collect();
    let front = match lines.first().is_some_and(|l| l.trim_end() == "---") {
        true => lines.iter().skip(1).position(|l| l.trim_end() == "---").map_or(0, |n| n + 2),
        false => 0,
    };
    let items = crate::writer::list_items(text);
    let defined: Vec<(String, String)> = lines.iter().filter_map(|l| note_definition(l)).collect();
    let prompted = crate::writer::prompts(text);
    let mut numbers: Vec<String> = Vec::new();
    let mut blocks = Vec::new();
    // How far in each list open above the line in hand is written.
    let mut open: Vec<usize> = Vec::new();
    let mut gap = false;
    for (n, raw) in lines.iter().enumerate() {
        if n < front || note_definition(raw).is_some() {
            continue;
        }
        if raw.trim().is_empty() {
            gap = true;
            continue;
        }
        let column = raw.chars().take_while(|c| *c == ' ' || *c == '\t').fold(0, |column, c| match c {
            '\t' => column + 4 - column % 4,
            _ => column + 1,
        });
        let hashes = raw.chars().take_while(|c| *c == '#').count();
        let trimmed = raw.trim();
        let rule = trimmed.len() >= 3
            && trimmed.starts_with(['-', '*', '_'])
            && trimmed.chars().all(|c| c == trimmed.chars().next().unwrap_or(' ') || c == ' ');
        let (kind, words) = if let Some((_, lead, end)) = items.get(n).copied().flatten() {
            while open.last().is_some_and(|c| *c >= column) {
                open.pop();
            }
            let depth = open.len();
            open.push(column);
            let said: String = raw.chars().skip(lead).take(end - lead).collect();
            let marker = match said.trim() {
                "-" | "*" | "+" => "\u{2022}".to_string(),
                other => other.to_string(),
            };
            (Kind::Item { depth, marker }, raw.chars().skip(end).collect::<String>())
        } else if rule {
            open.clear();
            (Kind::Rule, String::new())
        } else if (1..=6).contains(&hashes) && raw[hashes..].starts_with([' ', '\t']) {
            open.clear();
            (Kind::Head(hashes), raw[hashes..].trim().to_string())
        } else {
            while open.last().is_some_and(|c| *c >= column) {
                open.pop();
            }
            let quoted = raw.trim_start().starts_with('>');
            let words = match crate::writer::prompt_opens(raw) {
                Some(at) => raw.chars().skip(at).collect(),
                None => raw.trim_start().trim_start_matches('>').trim_start().to_string(),
            };
            match prompted.get(n).copied().unwrap_or(false) {
                true => (Kind::Prompt { depth: open.len() }, words),
                false => (Kind::Para { depth: open.len(), quoted }, words),
            }
        };
        blocks.push(Block { kind, runs: runs(&words, &mut numbers), gap });
        gap = false;
    }
    let notes = numbers
        .iter()
        .enumerate()
        .filter_map(|(n, id)| {
            let said = &defined.iter().find(|(d, _)| d == id)?.1;
            let words: Vec<Run> =
                runs(said, &mut Vec::new()).into_iter().filter(|run| matches!(run, Run::Text { .. })).collect();
            Some((n + 1, words))
        })
        .collect();
    Sermon { title: title.to_string(), about: about.to_vec(), blocks, notes }
}

// What both are set by. Sizes are in half points, and lengths in twentieths
// of a point, which is how both formats count them.
const FACE: &str = "Times New Roman";
const BODY: u32 = 32;
const SMALL: u32 = 16;
const HEADS: [u32; 4] = [48, 44, 40, 36];
const MARGIN: u32 = 540;
/// How far each list is set in from the one it is inside.
const STEP: u32 = 580;

fn head_size(level: usize) -> u32 {
    HEADS[(level.max(1) - 1).min(HEADS.len() - 1)]
}

/// How far in a block's words begin, and how far back its first line hangs.
fn inset(kind: &Kind) -> (u32, u32) {
    match kind {
        Kind::Item { depth, .. } => ((*depth as u32 + 1) * STEP, STEP),
        Kind::Para { depth, quoted } => (*depth as u32 * STEP + if *quoted { 400 } else { 0 }, 0),
        Kind::Prompt { depth } => (*depth as u32 * STEP, 0),
        _ => (0, 0),
    }
}

/// The room left above a block.
fn above(block: &Block) -> u32 {
    match (&block.kind, block.gap) {
        (Kind::Head(_), _) => 280,
        (_, true) => 180,
        // A little air between one item of a list and the next.
        (Kind::Item { .. }, false) => 130,
        _ => 60,
    }
}

// ---- RTF -----------------------------------------------------------------

fn rtf_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_ascii() => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{}?", *unit as i16));
                }
            }
        }
    }
    out
}

fn rtf_runs(runs: &[Run], notes: &[(usize, Vec<Run>)]) -> String {
    let mut out = String::new();
    for run in runs {
        match run {
            Run::Text { text, bold, italic, underline, code } => {
                let mut how = String::new();
                for (on, word) in [(bold, "\\b"), (italic, "\\i"), (underline, "\\ul"), (code, "\\f1")] {
                    if *on {
                        how.push_str(word);
                    }
                }
                match how.is_empty() {
                    true => out.push_str(&rtf_text(text)),
                    false => out.push_str(&format!("{{{how} {}}}", rtf_text(text))),
                }
            }
            Run::Call(number) => {
                // The notes are at the end, under their numbers: here, the
                // number alone, raised.
                if notes.iter().any(|(n, _)| n == number) {
                    out.push_str(&format!("{{\\super {number}}}"));
                }
            }
        }
    }
    out
}

pub fn rtf(sermon: &Sermon) -> String {
    let mut out = String::new();
    out.push_str("{\\rtf1\\ansi\\ansicpg1252\\deff0\n");
    out.push_str(&format!("{{\\fonttbl{{\\f0\\froman\\fcharset0 {FACE};}}{{\\f1\\fmodern\\fcharset0 Courier New;}}}}\n"));
    // The ground a prompt is set on.
    out.push_str("{\\colortbl;\\red0\\green0\\blue0;\\red232\\green232\\blue232;}\n");
    out.push_str(&format!(
        "\\paperw12240\\paperh15840\\margl{MARGIN}\\margr{MARGIN}\\margt{MARGIN}\\margb{MARGIN}\\footery360\\ftnbj\n"
    ));
    out.push_str("{\\footer\\pard\\plain\\qr\\f0\\fs18 \\chpgn\\par}\n");
    let mut head: Vec<String> = Vec::new();
    if !sermon.title.is_empty() {
        head.push(format!("{{\\b {}}}", rtf_text(&sermon.title)));
    }
    head.extend(sermon.about.iter().filter(|l| !l.is_empty()).map(|l| rtf_text(l)));
    if !head.is_empty() {
        out.push_str(&format!("\\pard\\plain\\f0\\fs{SMALL}\\sa120 {}\\par\n", head.join("\\line ")));
    }
    for block in &sermon.blocks {
        let (left, hang) = inset(&block.kind);
        let before = above(block);
        match &block.kind {
            Kind::Rule => out.push_str(&format!("\\pard\\plain\\f0\\fs8\\sb{before}\\brdrb\\brdrs\\brdrw10\\brsp20 \\par\n")),
            Kind::Head(level) => out.push_str(&format!(
                "\\pard\\plain\\keepn\\f0\\b\\fs{}\\sb{before}\\sa60 {}\\par\n",
                head_size(*level),
                rtf_runs(&block.runs, &sermon.notes)
            )),
            Kind::Item { marker, .. } => out.push_str(&format!(
                "\\pard\\plain\\f0\\fs{BODY}\\sb{before}\\li{left}\\fi-{hang}\\tx{left} {}\\tab {}\\par\n",
                rtf_text(marker),
                rtf_runs(&block.runs, &sermon.notes)
            )),
            Kind::Para { quoted, .. } => out.push_str(&format!(
                "\\pard\\plain\\f0\\fs{BODY}\\sb{before}\\li{left}{} {}\\par\n",
                if *quoted { "\\i" } else { "" },
                rtf_runs(&block.runs, &sermon.notes)
            )),
            Kind::Prompt { .. } => out.push_str(&format!(
                "\\pard\\plain\\f0\\fs{BODY}\\sb{before}\\li{left}\\cbpat2\\i {}\\par\n",
                rtf_runs(&block.runs, &sermon.notes)
            )),
        }
    }
    if !sermon.notes.is_empty() {
        out.push_str(&format!("\\pard\\plain\\f0\\fs{}\\sb360\\keepn\\b Notes\\par\n", SMALL + 4));
        for (number, said) in &sermon.notes {
            out.push_str(&format!(
                "\\pard\\plain\\f0\\fs{SMALL}\\sb60\\fi-360\\li360\\tx360 {number}.\\tab {}\\par\n",
                rtf_runs(said, &[])
            ));
        }
    }
    out.push_str("}\n");
    out
}

// ---- docx ----------------------------------------------------------------

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// How a run is set. The parts are in the order Word wants them in.
fn run_props(size: u32, bold: bool, italic: bool, underline: bool, code: bool, raised: bool) -> String {
    let face = if code { "Courier New" } else { FACE };
    format!(
        "<w:rPr><w:rFonts w:ascii=\"{face}\" w:hAnsi=\"{face}\" w:cs=\"{face}\"/>{}{}<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>{}{}</w:rPr>",
        if bold { "<w:b/>" } else { "" },
        if italic { "<w:i/>" } else { "" },
        if underline { "<w:u w:val=\"single\"/>" } else { "" },
        if raised { "<w:vertAlign w:val=\"superscript\"/>" } else { "" },
    )
}

fn words(text: &str, props: &str) -> String {
    format!("<w:r>{props}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml(text))
}

fn docx_runs(runs: &[Run], size: u32, all_bold: bool, all_italic: bool) -> String {
    let mut out = String::new();
    for run in runs {
        match run {
            Run::Text { text, bold, italic, underline, code } => out.push_str(&words(
                text,
                &run_props(size, *bold || all_bold, *italic || all_italic, *underline, *code, false),
            )),
            // The notes are at the end, under their numbers: here, the
            // number alone, raised.
            Run::Call(number) => out.push_str(&words(&number.to_string(), &run_props(size, false, false, false, false, true))),
        }
    }
    out
}

const W: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn document(sermon: &Sermon) -> String {
    let mut body = String::new();
    let mut head: Vec<String> = Vec::new();
    if !sermon.title.is_empty() {
        head.push(words(&sermon.title, &run_props(SMALL, true, false, false, false, false)));
    }
    for line in sermon.about.iter().filter(|l| !l.is_empty()) {
        head.push(words(line, &run_props(SMALL, false, false, false, false, false)));
    }
    if !head.is_empty() {
        body.push_str(&format!(
            "<w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"120\"/></w:pPr>{}</w:p>",
            head.join("<w:r><w:br/></w:r>")
        ));
    }
    for block in &sermon.blocks {
        let (left, hang) = inset(&block.kind);
        let before = above(block);
        match &block.kind {
            Kind::Rule => body.push_str(&format!(
                "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"auto\"/></w:pBdr><w:spacing w:before=\"{before}\" w:after=\"0\"/></w:pPr></w:p>"
            )),
            Kind::Head(level) => body.push_str(&format!(
                "<w:p><w:pPr><w:keepNext/><w:spacing w:before=\"{before}\" w:after=\"60\"/></w:pPr>{}</w:p>",
                docx_runs(&block.runs, head_size(*level), true, false)
            )),
            Kind::Item { marker, .. } => body.push_str(&format!(
                "<w:p><w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"{left}\"/></w:tabs><w:spacing w:before=\"{before}\" w:after=\"0\"/><w:ind w:left=\"{left}\" w:hanging=\"{hang}\"/></w:pPr>{}<w:r>{}<w:tab/></w:r>{}</w:p>",
                words(marker, &run_props(BODY, false, false, false, false, false)),
                run_props(BODY, false, false, false, false, false),
                docx_runs(&block.runs, BODY, false, false)
            )),
            Kind::Para { quoted, .. } => body.push_str(&format!(
                "<w:p><w:pPr><w:spacing w:before=\"{before}\" w:after=\"0\"/><w:ind w:left=\"{left}\"/></w:pPr>{}</w:p>",
                docx_runs(&block.runs, BODY, false, *quoted)
            )),
            Kind::Prompt { .. } => body.push_str(&format!(
                "<w:p><w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"E8E8E8\"/><w:spacing w:before=\"{before}\" w:after=\"0\"/><w:ind w:left=\"{left}\"/></w:pPr>{}</w:p>",
                docx_runs(&block.runs, BODY, false, true)
            )),
        }
    }
    if !sermon.notes.is_empty() {
        body.push_str(&format!(
            "<w:p><w:pPr><w:keepNext/><w:spacing w:before=\"360\" w:after=\"0\"/></w:pPr>{}</w:p>",
            words("Notes", &run_props(SMALL + 4, true, false, false, false, false))
        ));
        for (number, said) in &sermon.notes {
            body.push_str(&format!(
                "<w:p><w:pPr><w:tabs><w:tab w:val=\"left\" w:pos=\"360\"/></w:tabs><w:spacing w:before=\"60\" w:after=\"0\"/><w:ind w:left=\"360\" w:hanging=\"360\"/></w:pPr>{}<w:r>{}<w:tab/></w:r>{}</w:p>",
                words(&format!("{number}."), &run_props(SMALL, false, false, false, false, false)),
                run_props(SMALL, false, false, false, false, false),
                docx_runs(said, SMALL, false, false)
            ));
        }
    }
    format!(
        "{XML}<w:document {W}><w:body>{body}<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rId2\"/><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"{MARGIN}\" w:right=\"{MARGIN}\" w:bottom=\"{MARGIN}\" w:left=\"{MARGIN}\" w:header=\"0\" w:footer=\"360\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    )
}

fn footnotes(sermon: &Sermon) -> String {
    let mut out = format!(
        "{XML}<w:footnotes {W}><w:footnote w:type=\"separator\" w:id=\"-1\"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type=\"continuationSeparator\" w:id=\"0\"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"
    );
    // The notes themselves are set at the end of the sermon, as end notes,
    // and so there are none here.
    for (number, said) in sermon.notes.iter().take(0) {
        out.push_str(&format!(
            "<w:footnote w:id=\"{number}\"><w:p><w:pPr><w:spacing w:before=\"0\" w:after=\"0\"/></w:pPr><w:r>{}<w:footnoteRef/></w:r>{}{}</w:p></w:footnote>",
            run_props(SMALL, false, false, false, false, true),
            words(" ", &run_props(SMALL, false, false, false, false, false)),
            docx_runs(said, SMALL, false, false)
        ));
    }
    out.push_str("</w:footnotes>");
    out
}

fn footer() -> String {
    let props = run_props(18, false, false, false, false, false);
    format!(
        "{XML}<w:ftr {W}><w:p><w:pPr><w:jc w:val=\"right\"/></w:pPr><w:r>{props}<w:fldChar w:fldCharType=\"begin\"/></w:r><w:r>{props}<w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r><w:r>{props}<w:fldChar w:fldCharType=\"end\"/></w:r></w:p></w:ftr>"
    )
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Put files in a zip as they are, not packed down: a sermon is small, and
/// this way nothing is needed to do it.
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut index: Vec<u8> = Vec::new();
    let short = |n: usize| (n as u16).to_le_bytes();
    let long = |n: usize| (n as u32).to_le_bytes();
    for (name, bytes) in files {
        let at = out.len();
        let crc = crc32(bytes).to_le_bytes();
        // What both the file's own heading and the index say of it: made
        // for version 2.0, not packed, dated the first of January 1980.
        let mut said: Vec<u8> = Vec::new();
        said.extend(short(20));
        said.extend(short(0));
        said.extend(short(0));
        said.extend(short(0));
        said.extend(short(33));
        said.extend(crc);
        said.extend(long(bytes.len()));
        said.extend(long(bytes.len()));
        said.extend(short(name.len()));
        said.extend(short(0));
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&said);
        out.extend(name.as_bytes());
        out.extend(bytes);
        index.extend(0x0201_4b50u32.to_le_bytes());
        index.extend(short(20));
        index.extend(&said);
        index.extend(short(0));
        index.extend(short(0));
        index.extend(short(0));
        index.extend(long(0));
        index.extend(long(at));
        index.extend(name.as_bytes());
    }
    let begins = out.len();
    out.extend(&index);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend(short(0));
    out.extend(short(0));
    out.extend(short(files.len()));
    out.extend(short(files.len()));
    out.extend(long(index.len()));
    out.extend(long(begins));
    out.extend(short(0));
    out
}

pub fn docx(sermon: &Sermon) -> Vec<u8> {
    let types = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/footnotes.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml\"/><Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/></Types>"
    );
    let rels = format!(
        "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    let parts = format!(
        "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes\" Target=\"footnotes.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/></Relationships>"
    );
    zip(&[
        ("[Content_Types].xml", types.into_bytes()),
        ("_rels/.rels", rels.into_bytes()),
        ("word/document.xml", document(sermon).into_bytes()),
        ("word/_rels/document.xml.rels", parts.into_bytes()),
        ("word/footnotes.xml", footnotes(sermon).into_bytes()),
        ("word/footer1.xml", footer().into_bytes()),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---\ntitle: T\n---\n\n# One\n\n1. First ==point==[^n], and **bold**\n    a. Under it\n        i. Deeper — “so”\n\nWords at the margin.\n\n> Said.\n\n[^n]: A note.\n";

    fn plain(runs: &[Run]) -> String {
        runs.iter()
            .map(|run| match run {
                Run::Text { text, .. } => text.clone(),
                Run::Call(n) => format!("[{n}]"),
            })
            .collect()
    }

    #[test]
    fn a_sermon_is_read_into_its_parts() {
        let sermon = read(SAMPLE, "T", &[]);
        let kinds: Vec<&Kind> = sermon.blocks.iter().map(|b| &b.kind).collect();
        assert_eq!(kinds[0], &Kind::Head(1));
        assert_eq!(kinds[1], &Kind::Item { depth: 0, marker: "1.".to_string() });
        assert_eq!(kinds[2], &Kind::Item { depth: 1, marker: "a.".to_string() });
        assert_eq!(kinds[3], &Kind::Item { depth: 2, marker: "i.".to_string() });
        assert_eq!(kinds[4], &Kind::Para { depth: 0, quoted: false });
        assert_eq!(kinds[5], &Kind::Para { depth: 0, quoted: true });
        // A prompt is told apart from a quotation, and loses its label.
        let prompted = read("> [!prompt] Pause here.\n> And breathe.\n", "", &[]);
        assert_eq!(prompted.blocks[0].kind, Kind::Prompt { depth: 0 });
        assert_eq!(prompted.blocks[1].kind, Kind::Prompt { depth: 0 });
        assert_eq!(plain(&prompted.blocks[0].runs), "Pause here.");
        assert_eq!(plain(&sermon.blocks[1].runs), "First point[1], and bold");
        assert_eq!(sermon.notes.len(), 1);
        assert_eq!(plain(&sermon.notes[0].1), "A note.");
        assert!(sermon.blocks[4].gap && !sermon.blocks[2].gap);
    }

    #[test]
    fn rtf_says_what_is_not_plain_by_its_number() {
        assert_eq!(rtf_text("a{b}\\ — “"), "a\\{b\\}\\\\ \\u8212? \\u8220?");
        let out = rtf(&read(SAMPLE, "T", &["Genesis 21:1-8".to_string()]));
        assert!(out.starts_with("{\\rtf1") && out.trim_end().ends_with('}'));
        assert!(out.contains("Notes\\par") && !out.contains("\\footnote") && out.contains("\\chpgn") && out.contains("Times New Roman"));
    }

    #[test]
    fn a_docx_is_a_zip_of_its_parts() {
        // The check every zip is read by.
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let bytes = docx(&read(SAMPLE, "T", &[]));
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert_eq!(&bytes[30..49], b"[Content_Types].xml");
        // Six files, said at the end.
        assert_eq!(bytes[bytes.len() - 12], 6);
    }

    /// Write a sermon out both ways, to be opened and looked at.
    /// `OMAVERSE_SERMON` names the sermon, and `OMAVERSE_OUT` a folder.
    #[test]
    #[ignore]
    fn both_to_a_folder() {
        let (Ok(from), Ok(to)) = (std::env::var("OMAVERSE_SERMON"), std::env::var("OMAVERSE_OUT")) else { return };
        let text = std::fs::read_to_string(from).unwrap();
        let sermon = read(&format!("{text}\n\nA note is called here[^n].\n\n[^n]: Hebrews 11:11.\n"), "The Title", &["Genesis 21:1-8".to_string()]);
        std::fs::write(std::path::Path::new(&to).join("sermon.rtf"), rtf(&sermon)).unwrap();
        std::fs::write(std::path::Path::new(&to).join("sermon.docx"), docx(&sermon)).unwrap();
    }
}
