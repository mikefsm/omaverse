//! Grammar, checked on the machine itself by Harper.
//!
//! Spelling is not asked of it: that is the system dictionary's work, which
//! already knows the names that have been taught to it. What is asked is the
//! rest -- an article that does not agree, a word said twice, a comma left
//! out -- and it is asked a line at a time, since a line of a sermon is a
//! paragraph, and only the line being typed in has changed since last time.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;

use harper_core::linting::{LintGroup, Linter, Suggestion};
use harper_core::spell::FstDictionary;
use harper_core::{Dialect, Document};

use crate::writer::{self, Look};

/// Rules left off. Spelling has its own checker here; the others are for
/// prose that is read, and a sermon is written to be said.
///
/// A verse range is written with a hyphen and three full stops are typed as
/// three, here as everywhere; and a quotation that runs over several
/// paragraphs is closed only in its last, which a line at a time cannot see.
const UNASKED: &[&str] = &[
    "SpellCheck",
    "LongSentences",
    "SentenceCapitalization",
    "NumericRangeEnDash",
    "UseEllipsisCharacter",
    "UnclosedQuotes",
];

/// Lines remembered before the memory is emptied and begun again.
const REMEMBERED: usize = 6000;

/// One way of putting a thing right, in characters of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub label: String,
    pub from: usize,
    pub to: usize,
    pub text: String,
}

/// Something found in a line, in characters from the line's start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub from: usize,
    pub to: usize,
    pub message: String,
    pub fixes: Vec<Fix>,
    /// What it is known by once it has been dismissed.
    key: String,
}

pub struct Checker {
    /// None until the rules are made ready, which takes most of a second and
    /// so is done out of the way of the window.
    linter: RefCell<Option<LintGroup>>,
    coming: RefCell<Option<mpsc::Receiver<LintGroup>>>,
    seen: RefCell<HashMap<String, Rc<Vec<Finding>>>>,
    /// Findings dismissed for good, kept from one sitting to the next.
    ignored: RefCell<BTreeSet<String>>,
    kept_in: PathBuf,
}

impl Checker {
    pub fn new() -> Checker {
        Checker::kept_in(crate::state::state_dir().join("grammar-ignored.json"))
    }

    fn kept_in(path: PathBuf) -> Checker {
        let (send, coming) = mpsc::channel();
        std::thread::spawn(move || {
            let mut linter = LintGroup::new_curated(FstDictionary::curated(), Dialect::American);
            for rule in UNASKED {
                linter.config.set_rule_enabled(rule, false);
            }
            let _ = send.send(linter);
        });
        let ignored = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Checker {
            linter: RefCell::new(None),
            coming: RefCell::new(Some(coming)),
            seen: RefCell::new(HashMap::new()),
            ignored: RefCell::new(ignored),
            kept_in: path,
        }
    }

    /// Whether the rules have been made ready yet.
    pub fn ready(&self) -> bool {
        if self.linter.borrow().is_some() {
            return true;
        }
        let Some(coming) = self.coming.borrow_mut().take() else { return false };
        match coming.try_recv() {
            Ok(linter) => {
                *self.linter.borrow_mut() = Some(linter);
                true
            }
            Err(mpsc::TryRecvError::Empty) => {
                *self.coming.borrow_mut() = Some(coming);
                false
            }
            Err(mpsc::TryRecvError::Disconnected) => false,
        }
    }

    /// What was found in a line the last time it was read, if it has been.
    pub fn known(&self, line: &str) -> Option<Rc<Vec<Finding>>> {
        self.seen.borrow().get(line).cloned()
    }

    /// What is amiss in a line of prose. A footnote at the foot of the file
    /// is a citation, and is not read as a sentence.
    pub fn check(&self, line: &str) -> Rc<Vec<Finding>> {
        if let Some(known) = self.known(line) {
            return known;
        }
        if !self.ready() {
            return Rc::new(Vec::new());
        }
        let found = Rc::new(if writer::is_note(line) { Vec::new() } else { self.read(line) });
        let mut seen = self.seen.borrow_mut();
        if seen.len() >= REMEMBERED {
            seen.clear();
        }
        seen.insert(line.to_string(), found.clone());
        found
    }

    fn read(&self, line: &str) -> Vec<Finding> {
        let chars: Vec<char> = line.chars().collect();
        let (said, origin) = plain(line);
        if said.iter().all(|c| !c.is_alphabetic()) {
            return Vec::new();
        }
        let text: String = said.iter().collect();
        let document = Document::new_plain_english_curated(&text);
        let mut linter = self.linter.borrow_mut();
        let Some(linter) = linter.as_mut() else { return Vec::new() };
        let mut lints = linter.lint(&document);
        harper_core::remove_overlaps(&mut lints);

        let ignored = self.ignored.borrow();
        let mut found = Vec::new();
        for lint in lints {
            let (start, end) = (lint.span.start, lint.span.end.min(origin.len()));
            if start >= end {
                continue;
            }
            let (from, to) = (origin[start].0, origin[end - 1].1);
            let marked: String = chars[from..to].iter().collect();
            let message = quoted(lint.message.trim());
            let key = format!("{message}\u{1f}{}", marked.to_lowercase());
            if ignored.contains(&key) {
                continue;
            }
            // The sermon keeps its dashes as two hyphens, and a correction
            // made across one should leave it as it was written.
            let written = |text: &[char]| {
                let text: String = text.iter().collect();
                if marked.contains("--") { text.replace('\u{2014}', "--") } else { text }
            };
            let mut fixes: Vec<Fix> = Vec::new();
            for suggestion in &lint.suggestions {
                let fix = match suggestion {
                    Suggestion::ReplaceWith(with) if with.is_empty() => {
                        Fix { label: "Remove".into(), from, to, text: String::new() }
                    }
                    Suggestion::ReplaceWith(with) => {
                        let text = written(with);
                        Fix { label: text.clone(), from, to, text }
                    }
                    Suggestion::InsertAfter(with) => {
                        let text = written(with);
                        Fix { label: format!("Add \u{201c}{text}\u{201d}"), from: to, to, text }
                    }
                    Suggestion::Remove => Fix { label: "Remove".into(), from, to, text: String::new() },
                };
                if !fixes.contains(&fix) && fixes.len() < 6 {
                    fixes.push(fix);
                }
            }
            found.push(Finding { from, to, message, fixes, key });
        }
        found.sort_by_key(|f| f.from);
        found
    }

    /// Never mention this again, here or anywhere it is written the same.
    pub fn ignore(&self, finding: &Finding) {
        self.ignored.borrow_mut().insert(finding.key.clone());
        self.seen.borrow_mut().clear();
        if let Some(dir) = self.kept_in.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(&*self.ignored.borrow()) {
            let _ = std::fs::write(&self.kept_in, text);
        }
    }
}

/// A message with what it sets in backticks set in quotation marks instead.
fn quoted(message: &str) -> String {
    let mut open = false;
    message
        .chars()
        .map(|c| {
            if c != '`' {
                return c;
            }
            open = !open;
            if open { '\u{201c}' } else { '\u{201d}' }
        })
        .collect()
}

/// A line as it would be said: its markers gone, the marks that call its
/// footnotes gone, its two hyphens made the dash they stand for. Beside each
/// character is where in the line as written it came from.
fn plain(line: &str) -> (Vec<char>, Vec<(usize, usize)>) {
    let chars: Vec<char> = line.chars().collect();
    let mut gone = vec![false; chars.len()];
    for painted in writer::paint(line, None).iter().take(1) {
        for run in &painted.runs {
            if matches!(run.look, Look::Marker | Look::Hidden) {
                for at in run.from..run.to.min(chars.len()) {
                    gone[at] = true;
                }
            }
        }
    }
    let mut at = 0;
    while at + 1 < chars.len() {
        if chars[at] == '[' && chars[at + 1] == '^' {
            let close = chars[at..].iter().position(|c| *c == ']' || c.is_whitespace());
            if let Some(close) = close.filter(|close| chars[at + close] == ']') {
                for i in at..=at + close {
                    gone[i] = true;
                }
                at += close + 1;
                continue;
            }
        }
        if chars[at] == '=' && chars[at + 1] == '=' {
            gone[at] = true;
            gone[at + 1] = true;
            at += 2;
            continue;
        }
        at += 1;
    }

    let hyphen = |at: usize| chars.get(at) == Some(&'-') && !gone[at];
    let mut said = Vec::new();
    let mut origin = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if gone[at] {
            at += 1;
        } else if hyphen(at) && hyphen(at + 1) && !hyphen(at + 2) && (at == 0 || !hyphen(at - 1)) {
            said.push('\u{2014}');
            origin.push((at, at + 2));
            at += 2;
        } else {
            said.push(chars[at]);
            origin.push((at, at + 1));
            at += 1;
        }
    }
    (said, origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> Checker {
        static EACH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = EACH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let checker =
            Checker::kept_in(std::env::temp_dir().join(format!("omaverse-grammar-{}-{n}.json", std::process::id())));
        while !checker.ready() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        checker
    }

    fn marked(line: &str, found: &[Finding]) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        found.iter().map(|f| chars[f.from..f.to].iter().collect()).collect()
    }

    #[test]
    fn a_line_is_read_without_its_markup() {
        let (said, origin) = plain("1. **Sarah** laughed==[^n1] -- and so do we.[^b2]");
        assert_eq!(said.iter().collect::<String>(), "Sarah laughed \u{2014} and so do we.");
        assert_eq!(origin[0], (5, 6));
        let dash = said.iter().position(|c| *c == '\u{2014}').unwrap();
        assert_eq!(origin[dash].1 - origin[dash].0, 2);
    }

    #[test]
    fn a_wrong_article_is_found_where_it_is_written() {
        let line = "- **This** is an test of the thing.";
        let found = checker().check(line);
        assert_eq!(marked(line, &found), ["an"]);
        assert!(found[0].fixes.iter().any(|fix| fix.text == "a"));
    }

    #[test]
    fn spelling_is_left_to_the_dictionary() {
        let line = "Abimelech came to Abraham with Phicol.";
        assert!(checker().check(line).is_empty());
    }

    #[test]
    fn a_footnote_is_not_read_as_a_sentence() {
        assert!(checker().check("[^n1]: Calvin, an commentary, 2:14.").is_empty());
    }

    #[test]
    fn what_is_dismissed_is_not_found_again() {
        let checker = checker();
        let line = "This is an test.";
        let found = checker.check(line);
        assert_eq!(found.len(), 1);
        checker.ignore(&found[0]);
        assert!(checker.check(line).is_empty());
        let _ = std::fs::remove_file(&checker.kept_in);
    }

    /// `OMAVERSE_SERMON=path cargo test --release grammar -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn a_real_sermon_is_read() {
        let Ok(path) = std::env::var("OMAVERSE_SERMON") else { return };
        let text = std::fs::read_to_string(path).unwrap();
        let began = std::time::Instant::now();
        let checker = checker();
        println!("made in {:?}", began.elapsed());
        let began = std::time::Instant::now();
        let mut count = 0;
        for (painted, line) in writer::paint(&text, None).iter().zip(text.lines()) {
            if !painted.prose {
                continue;
            }
            let found = checker.check(line);
            for (finding, word) in found.iter().zip(marked(line, &found)) {
                count += 1;
                let fixes: Vec<&str> = finding.fixes.iter().map(|f| f.label.as_str()).collect();
                println!("[{word}] {} -> {fixes:?}", finding.message);
            }
        }
        println!("{count} found in {:?}", began.elapsed());
    }
}
