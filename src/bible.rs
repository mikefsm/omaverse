//! The Bible in English: the texts, where a passage is, and what is kept of
//! the reading of it.
//!
//! Three translations are read, all in the public domain: the Berean Standard
//! Bible, the King James Version and the American Standard Version. Each is
//! fetched once from eBible.org as USFM, the markup translators work in, which
//! says where a paragraph begins, which lines are poetry and what the headings
//! are. That is turned into one plain file a translation, a block to a line,
//! and the file is what is read from then on.
//!
//! Cross references are those gathered at OpenBible.info, which draw on the
//! Treasury of Scripture Knowledge, each with how many readers found it apt.
//!
//! Nothing here is a widget.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The books: as USFM names them, as OSIS does, and in full.
pub const BOOKS: [(&str, &str, &str); 66] = [
    ("GEN", "Gen", "Genesis"),
    ("EXO", "Exod", "Exodus"),
    ("LEV", "Lev", "Leviticus"),
    ("NUM", "Num", "Numbers"),
    ("DEU", "Deut", "Deuteronomy"),
    ("JOS", "Josh", "Joshua"),
    ("JDG", "Judg", "Judges"),
    ("RUT", "Ruth", "Ruth"),
    ("1SA", "1Sam", "1 Samuel"),
    ("2SA", "2Sam", "2 Samuel"),
    ("1KI", "1Kgs", "1 Kings"),
    ("2KI", "2Kgs", "2 Kings"),
    ("1CH", "1Chr", "1 Chronicles"),
    ("2CH", "2Chr", "2 Chronicles"),
    ("EZR", "Ezra", "Ezra"),
    ("NEH", "Neh", "Nehemiah"),
    ("EST", "Esth", "Esther"),
    ("JOB", "Job", "Job"),
    ("PSA", "Ps", "Psalms"),
    ("PRO", "Prov", "Proverbs"),
    ("ECC", "Eccl", "Ecclesiastes"),
    ("SNG", "Song", "Song of Songs"),
    ("ISA", "Isa", "Isaiah"),
    ("JER", "Jer", "Jeremiah"),
    ("LAM", "Lam", "Lamentations"),
    ("EZK", "Ezek", "Ezekiel"),
    ("DAN", "Dan", "Daniel"),
    ("HOS", "Hos", "Hosea"),
    ("JOL", "Joel", "Joel"),
    ("AMO", "Amos", "Amos"),
    ("OBA", "Obad", "Obadiah"),
    ("JON", "Jonah", "Jonah"),
    ("MIC", "Mic", "Micah"),
    ("NAM", "Nah", "Nahum"),
    ("HAB", "Hab", "Habakkuk"),
    ("ZEP", "Zeph", "Zephaniah"),
    ("HAG", "Hag", "Haggai"),
    ("ZEC", "Zech", "Zechariah"),
    ("MAL", "Mal", "Malachi"),
    ("MAT", "Matt", "Matthew"),
    ("MRK", "Mark", "Mark"),
    ("LUK", "Luke", "Luke"),
    ("JHN", "John", "John"),
    ("ACT", "Acts", "Acts"),
    ("ROM", "Rom", "Romans"),
    ("1CO", "1Cor", "1 Corinthians"),
    ("2CO", "2Cor", "2 Corinthians"),
    ("GAL", "Gal", "Galatians"),
    ("EPH", "Eph", "Ephesians"),
    ("PHP", "Phil", "Philippians"),
    ("COL", "Col", "Colossians"),
    ("1TH", "1Thess", "1 Thessalonians"),
    ("2TH", "2Thess", "2 Thessalonians"),
    ("1TI", "1Tim", "1 Timothy"),
    ("2TI", "2Tim", "2 Timothy"),
    ("TIT", "Titus", "Titus"),
    ("PHM", "Phlm", "Philemon"),
    ("HEB", "Heb", "Hebrews"),
    ("JAS", "Jas", "James"),
    ("1PE", "1Pet", "1 Peter"),
    ("2PE", "2Pet", "2 Peter"),
    ("1JN", "1John", "1 John"),
    ("2JN", "2John", "2 John"),
    ("3JN", "3John", "3 John"),
    ("JUD", "Jude", "Jude"),
    ("REV", "Rev", "Revelation"),
];

/// The first book of the New Testament, counting from none.
pub const MATTHEW: usize = 39;
pub const PSALMS: usize = 18;
pub const PROVERBS: usize = 19;

/// Other things a book is called.
const ALSO: [(&str, usize); 12] = [
    ("psalm", 18),
    ("songofsolomon", 21),
    ("canticles", 21),
    ("sos", 21),
    ("qoheleth", 20),
    ("jn", 42),
    ("mk", 40),
    ("mt", 39),
    ("lk", 41),
    ("phil", 49),
    ("jud", 64),
    ("revelations", 65),
];

/// How many verses each chapter of each book has, as the three translations
/// here number them.
pub fn verses() -> &'static Vec<Vec<u16>> {
    static TABLE: OnceLock<Vec<Vec<u16>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("bible-verses.txt")
            .lines()
            .map(|line| line.split(' ').skip(1).filter_map(|n| n.parse().ok()).collect())
            .collect()
    })
}

pub fn chapters_in(book: usize) -> u16 {
    verses().get(book).map_or(0, |c| c.len() as u16)
}

pub fn verses_in(book: usize, chapter: u16) -> u16 {
    verses()
        .get(book)
        .and_then(|c| c.get(chapter.checked_sub(1)? as usize))
        .copied()
        .unwrap_or(0)
}

fn squeezed(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// The book a name means: its full name, either short form, another name it
/// goes by, or the start of its name where that could be no other.
pub fn book_named(text: &str) -> Option<usize> {
    let want = squeezed(text);
    if want.is_empty() {
        return None;
    }
    let exact = BOOKS
        .iter()
        .position(|(usfm, osis, name)| squeezed(name) == want || squeezed(osis) == want || squeezed(usfm) == want);
    if exact.is_some() {
        return exact;
    }
    if let Some((_, book)) = ALSO.iter().find(|(name, _)| *name == want) {
        return Some(*book);
    }
    if want.len() < 2 {
        return None;
    }
    BOOKS.iter().position(|(_, _, name)| squeezed(name).starts_with(&want))
}

/// A run of verses in one book, from a chapter and verse to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Passage {
    pub book: usize,
    pub from: (u16, u16),
    pub to: (u16, u16),
}

impl Passage {
    pub fn chapter(book: usize, chapter: u16) -> Passage {
        Passage { book, from: (chapter, 1), to: (chapter, verses_in(book, chapter).max(1)) }
    }

    pub fn chapters(book: usize, first: u16, last: u16) -> Passage {
        Passage { book, from: (first, 1), to: (last, verses_in(book, last).max(1)) }
    }

    pub fn verse(book: usize, chapter: u16, verse: u16) -> Passage {
        Passage { book, from: (chapter, verse), to: (chapter, verse) }
    }

    /// Whether it begins at the head of a chapter and ends at the foot of one.
    pub fn whole_chapters(&self) -> bool {
        self.from.1 == 1 && self.to.1 >= verses_in(self.book, self.to.0)
    }

    pub fn holds(&self, chapter: u16, verse: u16) -> bool {
        (chapter, verse) >= self.from && (chapter, verse) <= self.to
    }

    #[cfg(test)]
    pub fn count(&self) -> u32 {
        (self.from.0..=self.to.0)
            .map(|c| {
                let first = if c == self.from.0 { self.from.1 } else { 1 };
                let last = if c == self.to.0 { self.to.1 } else { verses_in(self.book, c) };
                u32::from(last.saturating_sub(first)) + 1
            })
            .sum()
    }

    /// As it is written down: `Genesis 1`, `Genesis 1-3`, `Psalm 119:1-88`,
    /// `Genesis 1:1-2:3`. What this writes, `parse_passage` reads.
    pub fn label(&self) -> String {
        let (from, to) = (self.from, self.to);
        let one = chapters_in(self.book) == 1;
        let name = match (self.book == PSALMS, from.0 == to.0) {
            (true, true) => "Psalm",
            _ => BOOKS[self.book].2,
        };
        if self.whole_chapters() {
            if one {
                return name.to_string();
            }
            return match from.0 == to.0 {
                true => format!("{name} {}", from.0),
                false => format!("{name} {}-{}", from.0, to.0),
            };
        }
        if from == to {
            format!("{name} {}:{}", from.0, from.1)
        } else if from.0 == to.0 {
            format!("{name} {}:{}-{}", from.0, from.1, to.1)
        } else {
            format!("{name} {}:{}-{}:{}", from.0, from.1, to.0, to.1)
        }
    }
}

fn point(text: &str) -> Option<(u16, Option<u16>)> {
    match text.split_once([':', '.']) {
        Some((c, v)) => Some((c.trim().parse().ok()?, Some(v.trim().parse().ok()?))),
        None => Some((text.trim().parse().ok()?, None)),
    }
}

/// Read one passage: a book, and after it a chapter, chapters, a verse or
/// verses. A book alone is the whole of it.
pub fn parse_passage(text: &str) -> Option<Passage> {
    let text = text.trim().replace(['–', '—'], "-");
    let (book, rest) = match book_named(&text) {
        Some(book) => (book, ""),
        None => {
            let cut = text.rfind(char::is_whitespace)?;
            (book_named(&text[..cut])?, text[cut..].trim())
        }
    };
    let last = chapters_in(book);
    if rest.is_empty() {
        return Some(Passage::chapters(book, 1, last));
    }
    let (first, second) = match rest.split_once('-') {
        Some((a, b)) => (point(a)?, Some(point(b)?)),
        None => (point(rest)?, None),
    };
    let passage = match (first, second) {
        // A book of one chapter is cited by verse alone.
        ((n, None), None) if last == 1 && n > 1 => Passage::verse(book, 1, n),
        ((a, None), Some((b, None))) if last == 1 => Passage { book, from: (1, a), to: (1, b) },
        ((c, None), None) => Passage::chapter(book, c),
        ((c, None), Some((d, None))) => Passage::chapters(book, c, d),
        ((c, Some(v)), None) => Passage::verse(book, c, v),
        // `3:16-18` is verses of one chapter; `1:1-2:3` runs into the next.
        ((c, Some(v)), Some((w, None))) => Passage { book, from: (c, v), to: (c, w) },
        ((c, Some(v)), Some((d, Some(w)))) => Passage { book, from: (c, v), to: (d, w) },
        ((c, None), Some((d, Some(w)))) => Passage { book, from: (c, 1), to: (d, w) },
    };
    let sound = passage.from <= passage.to
        && passage.from.0 >= 1
        && passage.to.0 <= last
        && passage.from.1 >= 1
        && passage.from.1 <= verses_in(book, passage.from.0)
        && passage.to.1 <= verses_in(book, passage.to.0);
    sound.then_some(passage)
}

/// Several passages, set apart by semicolons.
pub fn parse_passages(text: &str) -> Option<Vec<Passage>> {
    let all: Option<Vec<Passage>> =
        text.split(';').map(str::trim).filter(|p| !p.is_empty()).map(parse_passage).collect();
    all.filter(|a| !a.is_empty())
}

pub fn labels(passages: &[Passage]) -> String {
    passages.iter().map(Passage::label).collect::<Vec<_>>().join("; ")
}

// ---- the translations ----------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Version {
    Bsb,
    Kjv,
    Asv,
}

impl Version {
    pub fn all() -> [Version; 3] {
        [Version::Bsb, Version::Kjv, Version::Asv]
    }

    pub fn label(self) -> &'static str {
        match self {
            Version::Bsb => "Berean Standard Bible",
            Version::Kjv => "King James Version",
            Version::Asv => "American Standard Version",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Version::Bsb => "BSB",
            Version::Kjv => "KJV",
            Version::Asv => "ASV",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Version::Bsb => "bsb",
            Version::Kjv => "kjv",
            Version::Asv => "asv",
        }
    }

    pub fn from_key(key: &str) -> Option<Version> {
        Version::all().into_iter().find(|v| v.key() == key)
    }

    /// Where it is fetched from, as a zip of USFM, a file to a book.
    pub fn url(self) -> &'static str {
        match self {
            Version::Bsb => "https://ebible.org/Scriptures/engbsb_usfm.zip",
            Version::Kjv => "https://ebible.org/Scriptures/eng-kjv2006_usfm.zip",
            Version::Asv => "https://ebible.org/Scriptures/eng-asv_usfm.zip",
        }
    }

    /// What is owed to those who made it and those who pass it on.
    pub fn credit(self) -> &'static str {
        match self {
            Version::Bsb => "Berean Standard Bible, in the public domain — berean.bible, by way of eBible.org",
            Version::Kjv => {
                "King James Version, in the public domain outside the United Kingdom — \
                 courtesy of the Crosswire Bible Society and eBible.org"
            }
            Version::Asv => "American Standard Version (1901), in the public domain — courtesy of eBible.org",
        }
    }

    /// The zip as it arrives, which is not kept.
    pub fn fetched(self) -> PathBuf {
        crate::source::texts_dir().join(format!("bible-{}.zip", self.key()))
    }

    /// The file it is read from.
    pub fn local(self) -> PathBuf {
        crate::source::texts_dir().join(format!("bible-{}.txt", self.key()))
    }

    /// Make the file that is read out of the zip that was fetched.
    pub fn assemble(self) -> std::io::Result<()> {
        let made = convert(&self.fetched(), &self.local());
        let _ = std::fs::remove_file(self.fetched());
        made
    }
}

fn other(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

/// Read every book out of a zip of USFM and write them as one file.
pub fn convert(zip: &Path, out: &Path) -> std::io::Result<()> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(zip)?).map_err(other)?;
    let names: Vec<String> = archive.file_names().map(str::to_string).collect();
    let mut whole = String::new();
    for (code, _, name) in BOOKS {
        // A book's file is its place in the order, a hyphen and its code.
        let file = names
            .iter()
            .find(|n| n.len() > 6 && &n[2..3] == "-" && &n[3..6] == code && n.ends_with(".usfm"))
            .ok_or_else(|| other(format!("{name} is not in what was fetched")))?;
        let mut usfm = String::new();
        archive.by_name(file).map_err(other)?.read_to_string(&mut usfm)?;
        whole.push_str(&format!("@\t{code}\n"));
        whole.push_str(&from_usfm(&usfm));
    }
    let part = out.with_extension("part");
    std::fs::write(&part, whole)?;
    std::fs::rename(part, out)
}

// What is written inside a line of the file, about the words that follow.
const VERSE: char = '\u{1}';
const VERSE_END: char = '\u{2}';
const NOTE: char = '\u{3}';
const NOTE_END: char = '\u{4}';
const ITALIC: char = '\u{5}';
const ITALIC_END: char = '\u{6}';
const JESUS: char = '\u{e}';
const JESUS_END: char = '\u{f}';
const LORD: char = '\u{10}';
const LORD_END: char = '\u{11}';

/// The markers that begin a block that is kept, and what it is kept as.
fn kept(marker: &str) -> Option<&'static str> {
    Some(match marker {
        "p" | "pi" | "pi1" | "pm" => "p",
        "m" | "nb" | "pmo" | "mi" => "m",
        "q" | "q1" => "q1",
        "q2" => "q2",
        "q3" | "q4" => "q3",
        "qr" => "qr",
        "qc" | "pc" => "qc",
        "li" | "li1" => "l1",
        "li2" | "li3" => "l2",
        "b" => "b",
        "ms" | "ms1" => "s0",
        "s" | "s1" => "s1",
        "s2" | "s3" | "qa" => "s2",
        "r" | "mr" | "sr" => "r",
        "d" => "d",
        _ => return None,
    })
}

/// The markers that sit among the words and close with a star.
fn inline(marker: &str) -> bool {
    matches!(
        marker,
        "w" | "add" | "nd" | "wj" | "it" | "bd" | "bdit" | "sc" | "tl" | "qs" | "em" | "no" | "sup" | "k" | "pn"
            | "ord" | "qt" | "sls" | "sig" | "fr" | "ft" | "fq" | "fqa" | "fk" | "fl" | "fv" | "fp" | "xo" | "xt"
    )
}

/// Turn a book of USFM into lines: `c`, a tab and a number where a chapter
/// begins, and otherwise what a block is, a tab, and its words.
pub fn from_usfm(usfm: &str) -> String {
    let mut out = String::new();
    // The block being gathered, and whether it is one that is thrown away.
    let mut block: Option<(&'static str, String)> = None;
    let mut skipping = true;
    let mut note: Option<String> = None;
    // Inside a footnote, its own reference is passed over; inside a word,
    // what is said about the word after the bar.
    let mut passing = false;
    let mut in_word = false;
    let mut after_bar = false;

    fn flush(out: &mut String, block: &mut Option<(&'static str, String)>) {
        if let Some((kind, text)) = block.take() {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if !text.is_empty() || kind == "b" {
                out.push_str(kind);
                out.push('\t');
                out.push_str(&text);
                out.push('\n');
            }
        }
    }

    let chars: Vec<char> = usfm.chars().collect();
    let mut i = 0;
    let number = |i: &mut usize| -> String {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1;
        }
        let start = *i;
        while *i < chars.len() && chars[*i].is_ascii_digit() {
            *i += 1;
        }
        chars[start..*i].iter().collect()
    };
    while i < chars.len() {
        let c = chars[i];
        if c != '\\' {
            i += 1;
            // The King James marks its paragraphs with a pilcrow as well.
            let c = if c == '\n' || c == '\r' || c == '¶' { ' ' } else { c };
            if in_word && c == '|' {
                after_bar = true;
            } else if after_bar {
                // What is said about a word, not the word.
            } else if let Some(n) = note.as_mut() {
                if !passing {
                    n.push(c);
                }
            } else if !skipping {
                if let Some((_, text)) = block.as_mut() {
                    text.push(c);
                }
            }
            continue;
        }
        i += 1;
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '+') {
            i += 1;
        }
        let name: String = chars[start..i].iter().filter(|c| **c != '+').collect();
        let closing = i < chars.len() && chars[i] == '*';
        // The star that closes it, or the space that ends its name.
        if closing || (i < chars.len() && chars[i] == ' ') {
            i += 1;
        }
        let name = name.as_str();
        // A footnote, and a note of cross references, which is left out.
        if name == "f" || name == "fe" || name == "x" {
            if closing {
                if let (Some(n), Some((_, text))) = (note.take(), block.as_mut()) {
                    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
                    if name != "x" && !skipping && !n.is_empty() {
                        text.push(NOTE);
                        text.push_str(&n);
                        text.push(NOTE_END);
                    }
                }
                note = None;
                passing = false;
            } else {
                note = Some(String::new());
                // The caller that follows, a plus sign as a rule.
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '\\' {
                    i += 1;
                }
            }
            continue;
        }
        if note.is_some() {
            // Its reference and where it came from are not part of the note.
            if !closing {
                passing = matches!(name, "fr" | "xo");
            } else if matches!(name, "fr" | "xo") {
                passing = false;
            }
            if name == "w" {
                in_word = !closing;
                after_bar = false;
            }
            continue;
        }
        if name == "w" {
            in_word = !closing;
            after_bar = false;
            continue;
        }
        if name == "c" {
            flush(&mut out, &mut block);
            out.push_str(&format!("c\t{}\n", number(&mut i)));
            skipping = true;
            continue;
        }
        if name == "v" {
            let n = number(&mut i);
            if skipping || block.is_none() {
                flush(&mut out, &mut block);
                block = Some(("p", String::new()));
                skipping = false;
            }
            if let Some((_, text)) = block.as_mut() {
                text.push(' ');
                text.push(VERSE);
                text.push_str(&n);
                text.push(VERSE_END);
            }
            continue;
        }
        if inline(name) {
            let mark = match (name, closing) {
                ("add" | "it" | "tl" | "qs" | "em" | "bdit", false) => Some(ITALIC),
                ("add" | "it" | "tl" | "qs" | "em" | "bdit", true) => Some(ITALIC_END),
                ("wj", false) => Some(JESUS),
                ("wj", true) => Some(JESUS_END),
                ("nd" | "sc", false) => Some(LORD),
                ("nd" | "sc", true) => Some(LORD_END),
                _ => None,
            };
            if let (Some(mark), false, Some((_, text))) = (mark, skipping, block.as_mut()) {
                text.push(mark);
            }
            continue;
        }
        // Anything else begins a block: one that is kept, or one that is not.
        flush(&mut out, &mut block);
        match kept(name) {
            Some(kind) => {
                block = Some((kind, String::new()));
                skipping = false;
            }
            None => skipping = true,
        }
    }
    flush(&mut out, &mut block);
    out
}

// ---- a translation, read ---------------------------------------------------

/// What a block of the text is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A heading: 0 for a division of the book, 1 for a section, 2 below it.
    Heading(u8),
    /// The passages a section runs beside, under its heading.
    Parallel,
    /// What stands at the head of a psalm.
    Title,
    /// A paragraph that begins with an indent, and one that does not.
    Para,
    Flush,
    /// A line of poetry, by how far in it is set, and of a list.
    Poetry(u8),
    List(u8),
    Right,
    Centre,
    Blank,
}

impl Kind {
    fn read(code: &str) -> Option<Kind> {
        Some(match code {
            "s0" => Kind::Heading(0),
            "s1" => Kind::Heading(1),
            "s2" => Kind::Heading(2),
            "r" => Kind::Parallel,
            "d" => Kind::Title,
            "p" => Kind::Para,
            "m" => Kind::Flush,
            "q1" => Kind::Poetry(1),
            "q2" => Kind::Poetry(2),
            "q3" => Kind::Poetry(3),
            "l1" => Kind::List(1),
            "l2" => Kind::List(2),
            "qr" => Kind::Right,
            "qc" => Kind::Centre,
            "b" => Kind::Blank,
            _ => return None,
        })
    }

    /// Whether verses are in it, and not something said about them.
    pub fn is_text(self) -> bool {
        !matches!(self, Kind::Heading(_) | Kind::Parallel | Kind::Blank)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Style {
    /// Words the translators supplied, a word left in its own tongue, Selah.
    pub italic: bool,
    pub jesus: bool,
    /// The divine name, set in small capitals.
    pub lord: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Span {
    /// Where a verse begins.
    Verse(u16),
    Text(String, Style),
    Note(String),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Block {
    pub kind: Kind,
    pub spans: Vec<Span>,
}

fn spans(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut style = Style::default();
    let mut run = String::new();
    let mut chars = text.chars();
    fn close(out: &mut Vec<Span>, run: &mut String, style: Style) {
        if !run.is_empty() {
            out.push(Span::Text(std::mem::take(run), style));
        }
    }
    while let Some(c) = chars.next() {
        match c {
            VERSE | NOTE => {
                close(&mut out, &mut run, style);
                let end = if c == VERSE { VERSE_END } else { NOTE_END };
                let inner: String = chars.by_ref().take_while(|x| *x != end).collect();
                match c {
                    VERSE => out.push(Span::Verse(inner.parse().unwrap_or(0))),
                    _ => out.push(Span::Note(inner)),
                }
            }
            ITALIC | ITALIC_END | JESUS | JESUS_END | LORD | LORD_END => {
                close(&mut out, &mut run, style);
                match c {
                    ITALIC => style.italic = true,
                    ITALIC_END => style.italic = false,
                    JESUS => style.jesus = true,
                    JESUS_END => style.jesus = false,
                    LORD => style.lord = true,
                    _ => style.lord = false,
                }
            }
            c => run.push(c),
        }
    }
    close(&mut out, &mut run, style);
    out
}

/// A translation in memory: its books, their chapters, and each chapter's
/// blocks in order.
pub struct Bible {
    pub version: Version,
    books: Vec<Vec<Vec<Block>>>,
    /// Every verse as its words alone, made the first time it is searched.
    index: OnceLock<Vec<(usize, u16, u16, String)>>,
}

impl Bible {
    pub fn load(version: Version) -> Option<Bible> {
        let text = std::fs::read_to_string(version.local()).ok()?;
        let bible = Bible::read(version, &text);
        (bible.books.len() == BOOKS.len()).then_some(bible)
    }

    pub fn read(version: Version, text: &str) -> Bible {
        let mut books: Vec<Vec<Vec<Block>>> = Vec::new();
        for line in text.lines() {
            let Some((code, rest)) = line.split_once('\t') else { continue };
            match code {
                "@" => books.push(Vec::new()),
                "c" => {
                    if let Some(book) = books.last_mut() {
                        book.push(Vec::new());
                    }
                }
                code => {
                    let (Some(kind), Some(chapter)) =
                        (Kind::read(code), books.last_mut().and_then(|b| b.last_mut()))
                    else {
                        continue;
                    };
                    chapter.push(Block { kind, spans: spans(rest) });
                }
            }
        }
        Bible { version, books, index: OnceLock::new() }
    }

    pub fn chapter(&self, book: usize, chapter: u16) -> &[Block] {
        self.books
            .get(book)
            .and_then(|b| b.get(chapter.checked_sub(1)? as usize))
            .map_or(&[], Vec::as_slice)
    }

    /// The words of one verse, with nothing but the words.
    pub fn verse(&self, book: usize, chapter: u16, verse: u16) -> String {
        let mut out = String::new();
        let mut within = false;
        for block in self.chapter(book, chapter).iter().filter(|b| b.kind.is_text()) {
            for span in &block.spans {
                match span {
                    Span::Verse(n) => within = *n == verse,
                    Span::Text(text, _) if within => out.push_str(text),
                    _ => {}
                }
            }
            if within {
                out.push(' ');
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The notes the translators left on a verse.
    pub fn notes(&self, book: usize, chapter: u16, verse: u16) -> Vec<String> {
        let mut out = Vec::new();
        let mut within = false;
        for block in self.chapter(book, chapter) {
            for span in &block.spans {
                match span {
                    Span::Verse(n) => within = *n == verse,
                    Span::Note(note) if within => out.push(note.clone()),
                    _ => {}
                }
            }
        }
        out
    }
}

// ---- searching -------------------------------------------------------------

/// The words of a text as they are searched: lower case, with nothing that is
/// not a letter or a figure, and where each stood in the text.
fn words_of(text: &str) -> Vec<(usize, usize, String)> {
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    let mut open = false;
    for (at, c) in text.char_indices() {
        if !c.is_alphanumeric() {
            open = false;
            continue;
        }
        if !open {
            out.push((at, at, String::new()));
            open = true;
        }
        if let Some((_, end, word)) = out.last_mut() {
            *end = at + c.len_utf8();
            match c {
                // The King James spells Judæa so; it is typed Judaea.
                'æ' | 'Æ' => word.push_str("ae"),
                c => word.extend(c.to_lowercase()),
            }
        }
    }
    out
}

/// What is looked for: one or more terms, all of which a verse must have.
/// A term is a word, or words in a row; its last word may be only the start
/// of one.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Query {
    terms: Vec<(Vec<String>, bool)>,
}

impl Query {
    /// Read what was typed. Words set apart by spaces are each looked for,
    /// anywhere in the verse; words inside quotation marks are looked for
    /// together and in that order; a star after a word finds every word that
    /// begins with it.
    pub fn parse(text: &str) -> Option<Query> {
        let mut terms = Vec::new();
        let mut quoted = false;
        let mut piece = String::new();
        let close = |piece: &mut String, whole: bool, terms: &mut Vec<(Vec<String>, bool)>| {
            let pieces: Vec<String> = match whole {
                true => vec![std::mem::take(piece)],
                false => std::mem::take(piece).split_whitespace().map(str::to_string).collect(),
            };
            for piece in pieces {
                let starts = piece.trim_end().ends_with('*');
                let words: Vec<String> = words_of(&piece).into_iter().map(|w| w.2).collect();
                if !words.is_empty() {
                    terms.push((words, starts));
                }
            }
        };
        for c in text.chars() {
            if matches!(c, '"' | '“' | '”') {
                close(&mut piece, quoted, &mut terms);
                quoted = !quoted;
            } else {
                piece.push(c);
            }
        }
        close(&mut piece, quoted, &mut terms);
        (!terms.is_empty()).then_some(Query { terms })
    }

    /// Whether a verse has every term. The verse is its words with a space
    /// between each and one at either end.
    fn found_in(&self, spaced: &str) -> bool {
        self.terms.iter().all(|(words, starts)| {
            let mut needle = format!(" {}", words.join(" "));
            if !starts {
                needle.push(' ');
            }
            spaced.contains(&needle)
        })
    }

    /// Where in a verse the words looked for stand, as stretches of it.
    pub fn marks(&self, text: &str) -> Vec<(usize, usize)> {
        let words = words_of(text);
        let mut out = Vec::new();
        for (term, starts) in &self.terms {
            for at in 0..words.len().saturating_sub(term.len() - 1) {
                let fits = term.iter().enumerate().all(|(i, wanted)| {
                    let word = &words[at + i].2;
                    match *starts && i + 1 == term.len() {
                        true => word.starts_with(wanted.as_str()),
                        false => word == wanted,
                    }
                });
                if fits {
                    out.extend(words[at..at + term.len()].iter().map(|w| (w.0, w.1)));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }
}

impl Bible {
    fn index(&self) -> &Vec<(usize, u16, u16, String)> {
        self.index.get_or_init(|| {
            let mut out = Vec::new();
            for (book, chapters) in self.books.iter().enumerate() {
                for (c, blocks) in chapters.iter().enumerate() {
                    let mut verse = 0u16;
                    let mut text = String::new();
                    let close = |verse: u16, text: &mut String, out: &mut Vec<(usize, u16, u16, String)>| {
                        if verse > 0 {
                            let words: Vec<String> = words_of(text).into_iter().map(|w| w.2).collect();
                            out.push((book, c as u16 + 1, verse, format!(" {} ", words.join(" "))));
                        }
                        text.clear();
                    };
                    for block in blocks.iter().filter(|b| b.kind.is_text()) {
                        for span in &block.spans {
                            match span {
                                Span::Verse(n) => {
                                    close(verse, &mut text, &mut out);
                                    verse = *n;
                                }
                                Span::Text(t, _) => text.push_str(t),
                                Span::Note(_) => {}
                            }
                        }
                        text.push(' ');
                    }
                    close(verse, &mut text, &mut out);
                }
            }
            out
        })
    }

    /// Every verse in a run of books that has what is looked for, in order.
    pub fn search(&self, query: &Query, books: std::ops::Range<usize>) -> Vec<(usize, u16, u16)> {
        self.index()
            .iter()
            .filter(|(book, _, _, words)| books.contains(book) && query.found_in(words))
            .map(|(book, chapter, verse, _)| (*book, *chapter, *verse))
            .collect()
    }
}

// ---- cross references ------------------------------------------------------

pub const CROSS_URL: &str = "https://a.openbible.info/data/cross-references.zip";
pub const CROSS_CREDIT: &str = "Cross references from OpenBible.info, CC BY — openbible.info/labs/cross-references";

pub fn cross_fetched() -> PathBuf {
    crate::source::texts_dir().join("cross-references.zip")
}

pub fn cross_local() -> PathBuf {
    crate::source::texts_dir().join("cross-references.txt")
}

/// Take the one list out of the zip it comes in.
pub fn cross_assemble() -> std::io::Result<()> {
    let made = (|| {
        let mut archive = zip::ZipArchive::new(std::fs::File::open(cross_fetched())?).map_err(other)?;
        let mut text = String::new();
        archive.by_index(0).map_err(other)?.read_to_string(&mut text)?;
        let part = cross_local().with_extension("part");
        std::fs::write(&part, text)?;
        std::fs::rename(part, cross_local())
    })();
    let _ = std::fs::remove_file(cross_fetched());
    made
}

fn key(book: usize, chapter: u16, verse: u16) -> u32 {
    (book as u32) << 20 | u32::from(chapter) << 10 | u32::from(verse)
}

/// For each verse, where else to look, the most agreed on first.
#[derive(Default)]
pub struct CrossRefs {
    by_verse: HashMap<u32, Vec<(Passage, i32)>>,
}

fn osis_point(text: &str, books: &HashMap<&str, usize>) -> Option<(usize, u16, u16)> {
    let mut parts = text.split('.');
    let book = *books.get(parts.next()?)?;
    Some((book, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

impl CrossRefs {
    pub fn load() -> Option<CrossRefs> {
        Some(CrossRefs::read(&std::fs::read_to_string(cross_local()).ok()?))
    }

    /// A line is a verse, a tab, the verse or verses it points to, a tab, and
    /// its votes, as in `Gen.1.1`, `Prov.8.22-Prov.8.30`, `79`.
    pub fn read(text: &str) -> CrossRefs {
        let books: HashMap<&str, usize> = BOOKS.iter().enumerate().map(|(i, b)| (b.1, i)).collect();
        let mut by_verse: HashMap<u32, Vec<(Passage, i32)>> = HashMap::new();
        for line in text.lines() {
            let mut cells = line.split('\t');
            let (Some(from), Some(to), Some(votes)) = (cells.next(), cells.next(), cells.next()) else {
                continue;
            };
            let Some((book, chapter, verse)) = osis_point(from, &books) else { continue };
            let (first, last) = to.split_once('-').unwrap_or((to, to));
            let (Some(a), Some(b)) = (osis_point(first, &books), osis_point(last, &books)) else { continue };
            if a.0 != b.0 {
                continue;
            }
            let passage = Passage { book: a.0, from: (a.1, a.2), to: (b.1, b.2) };
            by_verse.entry(key(book, chapter, verse)).or_default().push((passage, votes.trim().parse().unwrap_or(0)));
        }
        for list in by_verse.values_mut() {
            list.sort_by_key(|(_, votes)| -votes);
        }
        CrossRefs { by_verse }
    }

    pub fn of(&self, book: usize, chapter: u16, verse: u16) -> &[(Passage, i32)] {
        self.by_verse.get(&key(book, chapter, verse)).map_or(&[], Vec::as_slice)
    }
}

// ---- what the reader leaves on the text ------------------------------------

/// A place among the words: chapter, verse, and the word's number in the
/// verse, from none.
pub type At = [u16; 3];

/// A stretch of words given a colour. It is made on one translation's words
/// and belongs to them; in another it colours the verses it touches whole.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Highlight {
    pub version: String,
    pub book: String,
    pub from: At,
    pub to: At,
    pub colour: String,
}

/// Something written against a verse or verses, or against words of them.
/// A note on verses is on them whatever the translation. A note on words is
/// on the words of the translation it was written in; in another it is a note
/// on the verses those words are in.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Note {
    pub at: String,
    pub text: String,
    #[serde(default)]
    pub written: String,
    /// For a note on words: the translation, the words as they read, and the
    /// first and the last of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<At>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<At>,
}

impl Note {
    /// The words it is on in a translation, where it is on words of that one.
    pub fn stretch(&self, version: &str) -> Option<(At, At)> {
        match (&self.version, self.from, self.to) {
            (Some(v), Some(from), Some(to)) if v == version => Some((from, to)),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Marks {
    #[serde(default)]
    pub highlight: Vec<Highlight>,
    #[serde(default)]
    pub note: Vec<Note>,
}

impl Marks {
    pub fn file(library: &Path) -> PathBuf {
        crate::reading::folder(library).join("bible-marks.toml")
    }

    pub fn load(library: &Path) -> Marks {
        std::fs::read_to_string(Marks::file(library))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, library: &Path) -> std::io::Result<()> {
        let text = toml::to_string(self).map_err(other)?;
        std::fs::create_dir_all(crate::reading::folder(library))?;
        crate::atomic_write(&Marks::file(library), text.as_bytes())
    }

    /// The notes that take in a verse, by their place in the list.
    pub fn notes_on(&self, book: usize, chapter: u16, verse: u16) -> Vec<usize> {
        self.note
            .iter()
            .enumerate()
            .filter(|(_, n)| parse_passage(&n.at).is_some_and(|p| p.book == book && p.holds(chapter, verse)))
            .map(|(i, _)| i)
            .collect()
    }

    /// Whether a verse has a note that is on the verse and not on words of
    /// it, as this translation sees it: such a verse is marked at its number.
    pub fn noted_whole(&self, book: usize, chapter: u16, verse: u16, version: &str) -> bool {
        self.notes_on(book, chapter, verse).into_iter().any(|i| self.note[i].stretch(version).is_none())
    }

    /// The notes on a word of a translation, by their place in the list.
    pub fn notes_at(&self, book: usize, at: At, version: &str) -> Vec<usize> {
        self.note
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                n.stretch(version).is_some_and(|(from, to)| at >= from && at <= to)
                    && parse_passage(&n.at).is_some_and(|p| p.book == book)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Take a stretch of words out of every highlight of a translation. What
    /// is left of one that ran past either end is kept, and for that the word
    /// before the stretch and the word after it are needed, where there are
    /// such words.
    pub fn clear(&mut self, version: &str, book: &str, from: At, to: At, before: Option<At>, after: Option<At>) {
        let mut kept = Vec::new();
        for h in self.highlight.drain(..) {
            if h.version != version || h.book != book || h.to < from || h.from > to {
                kept.push(h);
                continue;
            }
            if let Some(before) = before.filter(|_| h.from < from) {
                kept.push(Highlight { to: before, ..h.clone() });
            }
            if let Some(after) = after.filter(|_| h.to > to) {
                kept.push(Highlight { from: after, ..h.clone() });
            }
        }
        self.highlight = kept;
    }

    /// Give a stretch of words a colour, in place of any it had.
    #[allow(clippy::too_many_arguments)]
    pub fn colour(
        &mut self,
        version: &str,
        book: &str,
        from: At,
        to: At,
        before: Option<At>,
        after: Option<At>,
        colour: &str,
    ) {
        self.clear(version, book, from, to, before, after);
        self.highlight.push(Highlight {
            version: version.to_string(),
            book: book.to_string(),
            from,
            to,
            colour: colour.to_string(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_verses_is_the_whole_bible() {
        assert_eq!(verses().len(), 66);
        assert_eq!(verses().iter().map(Vec::len).sum::<usize>(), 1189);
        assert_eq!(verses().iter().flatten().map(|v| u32::from(*v)).sum::<u32>(), 31102);
        assert_eq!(verses_in(PSALMS, 119), 176);
        assert_eq!(BOOKS[MATTHEW].2, "Matthew");
        assert_eq!(BOOKS[PROVERBS].2, "Proverbs");
    }

    #[test]
    fn a_book_is_known_by_its_names() {
        assert_eq!(book_named("Genesis"), Some(0));
        assert_eq!(book_named("1 cor"), Some(45));
        assert_eq!(book_named("1Cor"), Some(45));
        assert_eq!(book_named("Psalm"), Some(PSALMS));
        assert_eq!(book_named("Phil"), Some(49));
        assert_eq!(book_named("Phlm"), Some(56));
        assert_eq!(book_named("Jude"), Some(64));
        assert_eq!(book_named("Judg"), Some(6));
        assert_eq!(book_named("Song of Solomon"), Some(21));
        assert_eq!(book_named("Rev"), Some(65));
        assert_eq!(book_named("nothing"), None);
    }

    #[test]
    fn a_passage_is_read_as_it_is_written() {
        for text in [
            "Genesis 1",
            "Genesis 1-3",
            "Psalm 119:1-88",
            "Psalms 1-2",
            "Genesis 1:1-2:3",
            "John 3:16",
            "Jude",
            "Jude 1:5-7",
            "1 John 2",
            "Song of Songs 4",
        ] {
            let passage = parse_passage(text).unwrap_or_else(|| panic!("{text} was not read"));
            assert_eq!(passage.label(), text);
        }
        assert_eq!(parse_passage("Jude 5"), Some(Passage::verse(64, 1, 5)));
        assert_eq!(parse_passage("Jn 3:16–18").map(|p| p.label()), Some("John 3:16-18".to_string()));
        assert_eq!(parse_passage("Genesis").map(|p| p.label()), Some("Genesis 1-50".to_string()));
        assert_eq!(parse_passage("Genesis 51"), None);
        assert_eq!(parse_passage("John 3:99"), None);
        assert_eq!(parse_passage("Genesis 1:1-2:3").map(|p| p.count()), Some(34));
        let two = parse_passages("Genesis 1; Matthew 1").expect("two passages");
        assert_eq!(labels(&two), "Genesis 1; Matthew 1");
    }

    const SAMPLE: &str = r#"\id GEN - Sample
\h Genesis
\mt1 Genesis
\c 1
\s1 The Creation
\r (John 1:1–5)
\m
\v 1 \w In|strong="H8064"\w* \w the|strong="H1254"\w* beginning.
\b
\q1
\v 2 And God said, “\w Let|strong="H1961"\w* there be light,” \f + \fr 1:3 \ft Cited in \w 2|strong="H1"\w* Corinthians 4:6\f* and there \add was\add* light.
\q2 \wj Follow \+w me|strong="G1"\+w*\wj*, said the \nd Lord\nd*.
\c 2
\p
\v 1 Thus the heavens.
"#;

    #[test]
    fn usfm_becomes_blocks() {
        let lines = from_usfm(SAMPLE);
        let bible = Bible::read(Version::Bsb, &format!("@\tGEN\n{lines}"));
        let one = bible.chapter(0, 1);
        let kinds: Vec<Kind> = one.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            [Kind::Heading(1), Kind::Parallel, Kind::Flush, Kind::Blank, Kind::Poetry(1), Kind::Poetry(2)]
        );
        assert_eq!(one[0].spans, [Span::Text("The Creation".into(), Style::default())]);
        assert_eq!(bible.verse(0, 1, 1), "In the beginning.");
        assert_eq!(bible.verse(0, 1, 2), "And God said, “Let there be light,” and there was light. Follow me, said the Lord.");
        assert_eq!(bible.notes(0, 1, 2), ["Cited in 2 Corinthians 4:6"]);
        let italic = Style { italic: true, ..Style::default() };
        assert!(one[4].spans.contains(&Span::Text("was".into(), italic)));
        let jesus = Style { jesus: true, ..Style::default() };
        assert!(one[5].spans.contains(&Span::Text("Follow me".into(), jesus)));
        let lord = Style { lord: true, ..Style::default() };
        assert!(one[5].spans.contains(&Span::Text("Lord".into(), lord)));
        assert_eq!(bible.verse(0, 2, 1), "Thus the heavens.");
    }

    #[test]
    fn cross_references_are_read_with_the_most_agreed_first() {
        let refs = CrossRefs::read(
            "From Verse\tTo Verse\tVotes\t#note\nGen.1.1\tJer.51.15\t92\nGen.1.1\tJohn.1.1-John.1.3\t390\nGen.1.1\tNope.1.1\t5\n",
        );
        let found = refs.of(0, 1, 1);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].0.label(), "John 1:1-3");
        assert_eq!(found[1].0.label(), "Jeremiah 51:15");
        assert!(refs.of(0, 1, 2).is_empty());
    }

    #[test]
    fn a_colour_laid_over_another_leaves_what_it_does_not_cover() {
        let mut marks = Marks::default();
        marks.colour("bsb", "GEN", [1, 1, 0], [1, 3, 5], None, Some([1, 3, 6]), "yellow");
        // Green over the middle of it: the end of verse 1 to the start of 3.
        marks.colour("bsb", "GEN", [1, 1, 8], [1, 3, 1], Some([1, 1, 7]), Some([1, 3, 2]), "green");
        let mut got: Vec<(At, At, &str)> = marks.highlight.iter().map(|h| (h.from, h.to, h.colour.as_str())).collect();
        got.sort();
        assert_eq!(
            got,
            [
                ([1, 1, 0], [1, 1, 7], "yellow"),
                ([1, 1, 8], [1, 3, 1], "green"),
                ([1, 3, 2], [1, 3, 5], "yellow"),
            ]
        );
        // Another translation's colours are not touched, and clearing all
        // of it leaves nothing.
        marks.colour("kjv", "GEN", [1, 1, 0], [1, 1, 3], None, None, "blue");
        marks.clear("bsb", "GEN", [1, 1, 0], [1, 9, 0], None, None);
        assert_eq!(marks.highlight.len(), 1);
        assert_eq!(marks.highlight[0].version, "kjv");
    }

    #[test]
    fn a_note_is_found_on_each_verse_it_takes_in() {
        let marks = Marks {
            note: vec![
                Note { at: "Genesis 1:3-5".into(), text: "light".into(), ..Note::default() },
                Note { at: "Genesis 1".into(), text: "the week".into(), ..Note::default() },
            ],
            ..Marks::default()
        };
        assert_eq!(marks.notes_on(0, 1, 4), [0, 1]);
        assert_eq!(marks.notes_on(0, 1, 9), [1]);
        assert!(marks.notes_on(1, 1, 4).is_empty());
        let text = toml::to_string(&marks).expect("written");
        assert_eq!(toml::from_str::<Marks>(&text).expect("read"), marks);
    }

    #[test]
    fn a_note_on_words_is_on_them_in_its_own_translation_and_on_the_verse_in_another() {
        let mut marks = Marks::default();
        marks.note.push(Note {
            at: "John 1:1".into(),
            text: "pros".into(),
            version: Some("bsb".into()),
            words: "with God".into(),
            from: Some([1, 1, 10]),
            to: Some([1, 1, 11]),
            ..Note::default()
        });
        assert_eq!(marks.notes_at(42, [1, 1, 10], "bsb"), [0]);
        assert!(marks.notes_at(42, [1, 1, 9], "bsb").is_empty());
        assert!(marks.notes_at(42, [1, 1, 10], "kjv").is_empty());
        assert!(marks.notes_at(0, [1, 1, 10], "bsb").is_empty());
        // The verse is not marked at its number where the words themselves are.
        assert!(!marks.noted_whole(42, 1, 1, "bsb"));
        assert!(marks.noted_whole(42, 1, 1, "kjv"));
        assert_eq!(marks.notes_on(42, 1, 1), [0]);
        let text = toml::to_string(&marks).expect("written");
        assert_eq!(toml::from_str::<Marks>(&text).expect("read"), marks);
        // A note written before there were notes on words is still read.
        let old: Marks = toml::from_str("[[note]]\nat = \"John 1:1\"\ntext = \"x\"\nwritten = \"2026-12-22\"\n").expect("read");
        assert!(old.noted_whole(42, 1, 1, "bsb"));
    }

    #[test]
    fn a_search_finds_words_phrases_and_beginnings_of_words() {
        let lines = from_usfm(SAMPLE);
        let bible = Bible::read(Version::Bsb, &format!("@\tGEN\n{lines}"));
        let find = |text: &str| bible.search(&Query::parse(text).expect("a query"), 0..66);
        assert_eq!(find("beginning"), [(0, 1, 1)]);
        assert_eq!(find("LIGHT god"), [(0, 1, 2)]);
        assert_eq!(find("\"there be light\""), [(0, 1, 2)]);
        assert!(find("\"light there\"").is_empty());
        // Whole words only, unless a star says otherwise.
        assert!(find("heaven").is_empty());
        assert_eq!(find("heaven*"), [(0, 2, 1)]);
        assert_eq!(find("the"), [(0, 1, 1), (0, 1, 2), (0, 2, 1)]);
        assert!(bible.search(&Query::parse("the").expect("a query"), 1..66).is_empty());
        assert_eq!(Query::parse("  \"\" * "), None);
        // A note is not the verse, and is not searched.
        assert!(find("Corinthians").is_empty());

        let text = "And God said, “Let there be light,” and there was light.";
        let marked: Vec<&str> =
            Query::parse("light god").expect("a query").marks(text).iter().map(|(a, b)| &text[*a..*b]).collect();
        assert_eq!(marked, ["God", "light", "light"]);
        let marked: Vec<&str> =
            Query::parse("\"there w*\"").expect("a query").marks(text).iter().map(|(a, b)| &text[*a..*b]).collect();
        assert_eq!(marked, ["there", "was"]);
        assert_eq!(words_of("Judæa’s").iter().map(|w| w.2.as_str()).collect::<Vec<_>>(), ["judaea", "s"]);
    }

    /// Run by hand against what was fetched: `OMAVERSE_USFM_ZIP=… cargo test
    /// -- --ignored the_fetched`.
    #[test]
    #[ignore]
    fn the_fetched_zip_is_a_whole_bible() {
        let zip = std::env::var("OMAVERSE_USFM_ZIP").expect("OMAVERSE_USFM_ZIP");
        let out = std::env::temp_dir().join("omaverse-bible-test.txt");
        convert(Path::new(&zip), &out).expect("converted");
        let bible = Bible::read(Version::Bsb, &std::fs::read_to_string(&out).expect("read"));
        for (book, chapters) in verses().iter().enumerate() {
            for (c, last) in chapters.iter().enumerate() {
                let chapter = c as u16 + 1;
                for verse in [1, *last] {
                    assert!(
                        !bible.verse(book, chapter, verse).is_empty(),
                        "{} {chapter}:{verse} is empty",
                        BOOKS[book].2
                    );
                }
            }
        }
    }
}
