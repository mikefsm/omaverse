//! A passage: the verses one sermon works through, and the folder that keeps
//! everything made for them together.
//!
//! A book is outlined whole, then worked passage by passage. Each passage is a
//! folder inside its book, and what makes a folder a passage is a small
//! `passage.toml` saying which verses it holds. Everything else in the folder
//! -- interlinears, diagrams, notes, the sermon -- is an ordinary document that
//! happens to live there, so the grouping is nothing more than where the files
//! are, and survives being moved, copied or synced by anything.

use crate::interlinear::Language;
use crate::reference::Reference;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What teaching is unless it says otherwise.
pub const SERMON: &str = "Sermon";
/// The kinds offered. Any other may be typed.
pub const FORMS: [&str; 2] = [SERMON, "Bible study"];
/// The folder that teaching on no one passage is kept in.
pub const TOPICAL: &str = "Topical";

/// A kind as typed, tidied: nothing for a sermon.
pub fn read_form(typed: &str) -> Option<String> {
    let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if typed.is_empty() || typed.eq_ignore_ascii_case(SERMON) {
        return None;
    }
    Some(FORMS.iter().find(|f| f.eq_ignore_ascii_case(&typed)).map_or(typed, |f| f.to_string()))
}

/// The document in a passage's folder that is the teaching itself, whether
/// or not it has been begun.
pub fn main_file(dir: &Path) -> PathBuf {
    let name = Passage::load(dir).map_or_else(|| format!("{SERMON}.md"), |p| p.main_name());
    dir.join(name)
}

/// Is this document the teaching itself -- the sermon, the study -- of the
/// passage folder it sits in?
pub fn is_main(document: &Path) -> bool {
    folder_of(document).is_some_and(|dir| main_file(&dir) == document)
}

/// What a folder is called for teaching of this kind on these verses. A
/// sermon's is the verses alone; any other kind says what it is, so that it
/// can sit beside the sermon on the same verses.
pub fn folder_for(reference: &Reference, form: Option<&str>) -> String {
    match form {
        Some(form) => format!("{} {}", folder_name(reference), tidy_name(form)),
        None => folder_name(reference),
    }
}

/// A title made fit to be a folder's name anywhere.
pub fn tidy_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|c| if c == ':' { '.' } else { c })
        .filter(|c| !matches!(c, '/' | '\\' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
        .collect();
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.trim_matches('.').trim().to_string();
    if name.is_empty() { "Untitled".to_string() } else { name }
}

/// Change a folder's kind: the manifest says the new one, and the document
/// that is the teaching is renamed to match. Nothing is renamed over a
/// document already there. Returns the old and new paths of that document
/// where it was moved.
pub fn change_form(dir: &Path, passage: &mut Passage, typed: &str) -> std::io::Result<Option<(PathBuf, PathBuf)>> {
    let before = dir.join(passage.main_name());
    passage.set_form(typed);
    let after = dir.join(passage.main_name());
    if before == after || !before.is_file() || after.exists() {
        return Ok(None);
    }
    std::fs::rename(&before, &after)?;
    Ok(Some((before, after)))
}

/// The file whose presence makes a folder a passage.
pub const MANIFEST: &str = "passage.toml";

fn passage_kind() -> String {
    "passage".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// Always "passage", so the file says what it is in its first key, as a
    /// diagram does.
    #[serde(default = "passage_kind")]
    pub kind: String,
    /// The verses, with their book: `Genesis 18:1-33`. Teaching that is on
    /// no one passage may leave it empty, or name several.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reference: String,
    /// What kind of teaching this is -- a Bible study, a class -- where it
    /// is not a sermon. A sermon says nothing, so every folder made before
    /// there were kinds is a sermon still.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// What the passage is called, when it has a name of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The series the sermon on these verses belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
    /// Whatever the sermon should be findable by later.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Each time the sermon was, or is to be, preached. A sermon is preached
    /// more than once and in more than one place, so this is a list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preached: Vec<Preached>,
    /// How many words the sermon is meant to run to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_goal: Option<u32>,
    /// The Scripture read in the service besides the passage preached: one
    /// reading from each Testament, each kept as its reference alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ot_reading: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nt_reading: Option<String>,
}

/// One preaching of a sermon: when, and where.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Preached {
    /// The day, as `2026-12-20`, so that dates sort as they are written.
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
}

/// Read a date as someone would type it, and give it back as `2026-12-20`.
/// `12/20/2026` is taken too, month first. Anything that is not a real day of
/// a real month is refused, since a calendar is going to be built on these.
pub fn read_date(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let numbers: Vec<u32> = typed
        .split(['-', '/', '.'])
        .map(|n| n.trim().parse::<u32>().ok())
        .collect::<Option<Vec<_>>>()?;
    let (year, month, day) = match numbers.as_slice() {
        [y, m, d] if typed.contains('-') && *y >= 1000 => (*y, *m, *d),
        [m, d, y] if *y >= 1000 => (*y, *m, *d),
        _ => return None,
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (day >= 1 && day <= days).then(|| format!("{year:04}-{month:02}-{day:02}"))
}

/// Read a length in words as someone would type it: `3000`, `3,000` or
/// `3000 words`. Nothing, or nought, is no goal at all.
pub fn read_goal(typed: &str) -> Option<u32> {
    let digits: String = typed.chars().filter(|c| !matches!(c, ',' | ' ' | '.')).take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|n| *n > 0)
}

/// A count as it is read: `3,000`.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How far along a sermon is, as it is shown under the page: the words so
/// far against the words meant, when a length was set.
pub fn progress(words: usize, goal: Option<u32>) -> (String, Option<f64>) {
    match goal {
        Some(goal) => (
            // The share is not stopped at the whole: past the length set, it
            // says by how much.
            format!(
                "{} of {} words · {}%",
                thousands(words),
                thousands(goal as usize),
                (words as f64 * 100.0 / (goal.max(1)) as f64).round() as u64
            ),
            Some((words as f64 / goal as f64).min(1.0)),
        ),
        None => (format!("{} {}", thousands(words), if words == 1 { "word" } else { "words" }), None),
    }
}

/// Split `creation, sabbath; rest` into tags, dropping blanks and repeats.
pub fn read_tags(typed: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in typed.split([',', ';']) {
        let tag = tag.trim();
        if !tag.is_empty() && !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
            tags.push(tag.to_string());
        }
    }
    tags
}

impl Passage {
    pub fn new(reference: impl Into<String>, title: Option<String>) -> Passage {
        let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        Passage {
            kind: passage_kind(),
            reference: reference.into(),
            form: None,
            title,
            series: None,
            tags: Vec::new(),
            preached: Vec::new(),
            word_goal: None,
            ot_reading: None,
            nt_reading: None,
        }
    }

    pub fn parse(text: &str) -> Result<Passage, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// What kind of teaching it is, a sermon unless it says otherwise.
    pub fn form(&self) -> &str {
        self.form.as_deref().unwrap_or(SERMON)
    }

    /// The kind as it reads in the middle of a sentence: "the sermon",
    /// "the Bible study".
    pub fn said(&self) -> String {
        match &self.form {
            Some(form) => form.clone(),
            None => SERMON.to_lowercase(),
        }
    }

    pub fn is_sermon(&self) -> bool {
        self.form.is_none()
    }

    /// Set the kind as it was typed. A blank, or "sermon" however written,
    /// is a sermon; a kind already offered is spelled as it is offered.
    pub fn set_form(&mut self, typed: &str) {
        self.form = read_form(typed);
    }

    /// What the document that is the teaching itself is called: `Sermon.md`,
    /// `Bible study.md`. It is named for its kind so that the Library says
    /// what it is.
    pub fn main_name(&self) -> String {
        // Only what every filesystem will take in a name, and never the
        // name of the notes that sit beside it.
        let name: String = self
            .form()
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
            .collect();
        let name = name.trim().trim_matches('.').trim();
        if name.is_empty() || name.eq_ignore_ascii_case("notes") {
            format!("{SERMON}.md")
        } else {
            format!("{name}.md")
        }
    }

    /// What it goes by where one name is wanted: its verses, or failing
    /// those what it is called.
    pub fn name(&self) -> String {
        if !self.reference.trim().is_empty() {
            self.reference.clone()
        } else {
            self.title.clone().unwrap_or_else(|| "Untitled".to_string())
        }
    }

    /// Read the passage a folder holds, if it is one.
    pub fn load(dir: &Path) -> Option<Passage> {
        let text = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
        Passage::parse(&text).ok()
    }

    /// Write the passage back to its folder.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::atomic_write(&dir.join(MANIFEST), self.to_toml().as_bytes())
    }

    /// Set what is known about the sermon, tidied: blanks dropped, and the
    /// preachings put in the order they happened.
    pub fn set_details(&mut self, series: &str, tags: Vec<String>, mut preached: Vec<Preached>) {
        self.series = Some(series.trim().to_string()).filter(|s| !s.is_empty());
        self.tags = tags;
        for p in &mut preached {
            p.place = p.place.take().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        }
        preached.sort_by(|a, b| a.date.cmp(&b.date));
        preached.dedup();
        self.preached = preached;
    }

    /// Take in what was recorded of the same teaching somewhere else: its
    /// day and place are added, and its series, readings and tags fill what
    /// is empty here. Nothing already said here is changed.
    pub fn take_in(&mut self, date: &str, place: &str, series: &str, old: &str, new: &str, tags: &[String]) {
        let said = |typed: &str| Some(typed.trim().to_string()).filter(|s| !s.is_empty());
        if let Some(date) = said(date) {
            let mut preached = std::mem::take(&mut self.preached);
            preached.push(Preached { date, place: said(place) });
            preached.sort_by(|a, b| a.date.cmp(&b.date));
            preached.dedup();
            self.preached = preached;
        }
        self.series = self.series.take().or(said(series));
        self.ot_reading = self.ot_reading.take().or(said(old));
        self.nt_reading = self.nt_reading.take().or(said(new));
        for tag in tags {
            if !self.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                self.tags.push(tag.clone());
            }
        }
    }

    /// Set the readings, a blank being no reading.
    pub fn set_readings(&mut self, old: &str, new: &str) {
        let tidy = |typed: &str| Some(typed.trim().to_string()).filter(|s| !s.is_empty());
        self.ot_reading = tidy(old);
        self.nt_reading = tidy(new);
    }

    /// The sermon's details in a line, for a tooltip or a search result.
    /// Empty when nothing has been recorded.
    pub fn details(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(form) = &self.form {
            parts.push(form.clone());
        }
        if let Some(series) = &self.series {
            parts.push(format!("Series: {series}"));
        }
        if !self.preached.is_empty() {
            let times: Vec<String> = self
                .preached
                .iter()
                .map(|p| match &p.place {
                    Some(place) => format!("{} at {place}", p.date),
                    None => p.date.clone(),
                })
                .collect();
            parts.push(format!("Preached {}", times.join(", ")));
        }
        let readings: Vec<&str> = [&self.ot_reading, &self.nt_reading].into_iter().flatten().map(|r| r.as_str()).collect();
        if !readings.is_empty() {
            parts.push(format!("Readings: {}", readings.join("; ")));
        }
        if !self.tags.is_empty() {
            parts.push(format!("Tags: {}", self.tags.join(", ")));
        }
        parts.join(" · ")
    }

    /// How the passage reads in a list inside its own book: the verses, then
    /// its name. The book is left off because the list is already under it.
    pub fn label(&self) -> String {
        let verses = Reference::parse(&self.reference)
            .map(|r| r.range())
            .unwrap_or_else(|| self.reference.trim().to_string());
        let named = match (&self.title, verses.is_empty()) {
            (Some(title), false) => format!("{verses} — {title}"),
            (Some(title), true) => title.clone(),
            (None, false) => verses,
            (None, true) => "Untitled".to_string(),
        };
        // Two folders on the same verses are told apart by what they are.
        match &self.form {
            Some(form) => format!("{named} · {form}"),
            None => named,
        }
    }
}

/// Is this TOML a passage's manifest rather than a document?
pub fn is_manifest(head: &str) -> bool {
    head.lines().take(10).any(|line| {
        let line = line.trim();
        line.starts_with("kind")
            && line
                .split_once('=')
                .is_some_and(|(_, v)| v.trim().trim_matches('"').trim() == "passage")
    })
}

/// The passage folder a document sits in, if it sits in one.
pub fn folder_of(document: &Path) -> Option<PathBuf> {
    let dir = document.parent()?;
    dir.join(MANIFEST).is_file().then(|| dir.to_path_buf())
}

/// What a passage's folder is called: its verses, written so that every
/// filesystem and every sync service will take them. `18:1-33` becomes
/// `18.1-33`, since a colon is not allowed in a file name everywhere.
pub fn folder_name(reference: &Reference) -> String {
    reference.range().replace(':', ".")
}

/// The pieces a passage is made of. An interlinear and a diagram are named for
/// their language, which is what lets one passage hold a Hebrew pair and a
/// Greek pair without either being mistaken for the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Interlinear(Language),
    Diagram(Language),
    Notes,
    Sermon,
}

impl Piece {
    pub fn file_name(self) -> String {
        match self {
            Piece::Interlinear(l) => format!("{} interlinear.toml", l.name()),
            Piece::Diagram(l) => format!("{} diagram.toml", l.name()),
            Piece::Notes => "Notes.md".to_string(),
            Piece::Sermon => "Sermon.md".to_string(),
        }
    }
}

/// How a document inside a passage reads in the Library: by what it is, which
/// is what its file is called. Its own title is the passage's reference, and
/// under a heading that already says so that would tell four pieces apart by
/// nothing at all.
pub fn piece_label(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Untitled".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(text: &str) -> Reference {
        Reference::parse(text).unwrap()
    }

    #[test]
    fn what_was_recorded_elsewhere_is_taken_in_without_changing_what_is_here() {
        let mut p = Passage::new("Jude 3-4", None);
        p.series = Some("Jude".into());
        p.tags = vec!["Faith".into()];
        p.preached = vec![Preached { date: "2026-12-27".into(), place: None }];
        p.take_in("2026-12-20", " Hope Chapel ", "Another", "Isaiah 9:1-7", "", &["faith".into(), "contend".into()]);
        assert_eq!(p.series.as_deref(), Some("Jude"));
        assert_eq!(p.ot_reading.as_deref(), Some("Isaiah 9:1-7"));
        assert_eq!(p.nt_reading, None);
        assert_eq!(p.tags, ["Faith", "contend"]);
        let days: Vec<_> = p.preached.iter().map(|d| (d.date.as_str(), d.place.as_deref())).collect();
        assert_eq!(days, [("2026-12-20", Some("Hope Chapel")), ("2026-12-27", None)]);
        // The same day again is not a second preaching, and no day is none.
        p.take_in("2026-12-20", "Hope Chapel", "", "", "", &[]);
        p.take_in("", "", "", "", "", &[]);
        assert_eq!(p.preached.len(), 2);
    }

    #[test]
    fn a_folder_is_a_sermon_until_it_says_otherwise() {
        let mut p = Passage::parse("kind = \"passage\"\nreference = \"Jude 3-4\"\n").unwrap();
        assert!(p.is_sermon());
        assert_eq!((p.form(), p.main_name().as_str()), ("Sermon", "Sermon.md"));
        assert!(!p.to_toml().contains("form"), "a sermon is written as it always was");

        p.set_form("  bible   study ");
        assert_eq!((p.form(), p.main_name().as_str()), ("Bible study", "Bible study.md"));
        assert_eq!(p.label(), "1:3-4 · Bible study");
        assert_eq!(Passage::parse(&p.to_toml()).unwrap(), p);
        p.set_form("SERMON");
        assert!(p.is_sermon());

        // A kind of one's own, and one that could not be a file's name.
        p.set_form("Sunday school");
        assert_eq!(p.main_name(), "Sunday school.md");
        p.set_form("Q/A: night?");
        assert_eq!(p.main_name(), "QA night.md");
        p.set_form("notes");
        assert_eq!(p.main_name(), "Sermon.md", "never the notes' own name");
    }

    #[test]
    fn teaching_on_no_one_passage_goes_by_what_it_is_called() {
        let text = "kind = \"passage\"\ntitle = \"Prayer\"\nform = \"Bible study\"\n";
        let p = Passage::parse(text).unwrap();
        assert_eq!(p.reference, "");
        assert_eq!(p.label(), "Prayer · Bible study");
        assert_eq!(p.name(), "Prayer");
        assert!(is_manifest(&p.to_toml()));
        assert_eq!(folder_for(&r("Genesis 1:1-2:3"), None), "1.1-2.3");
        assert_eq!(folder_for(&r("Genesis 1:1-2:3"), Some("Bible study")), "1.1-2.3 Bible study");
        assert_eq!(tidy_name("  What is prayer?  Part 1: asking "), "What is prayer Part 1. asking");
        assert_eq!(tidy_name("?"), "Untitled");
    }

    #[test]
    fn changing_the_kind_renames_the_document_but_never_over_another() {
        let dir = std::env::temp_dir().join(format!("omaverse-form-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut p = Passage::new("Jude 3-4", None);
        p.save(&dir).unwrap();
        std::fs::write(dir.join("Sermon.md"), "words").unwrap();
        assert!(is_main(&dir.join("Sermon.md")));

        let moved = change_form(&dir, &mut p, "Bible study").unwrap();
        p.save(&dir).unwrap();
        assert_eq!(moved, Some((dir.join("Sermon.md"), dir.join("Bible study.md"))));
        assert_eq!(std::fs::read_to_string(dir.join("Bible study.md")).unwrap(), "words");
        assert!(is_main(&dir.join("Bible study.md")) && !is_main(&dir.join("Sermon.md")));
        assert_eq!(main_file(&dir), dir.join("Bible study.md"));

        std::fs::write(dir.join("Sermon.md"), "another").unwrap();
        assert_eq!(change_form(&dir, &mut p, "").unwrap(), None, "one is there already");
        assert_eq!(std::fs::read_to_string(dir.join("Bible study.md")).unwrap(), "words");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_length_is_read_as_typed_and_shown_against_the_count() {
        assert_eq!(read_goal("3000"), Some(3000));
        assert_eq!(read_goal(" 3,000 words"), Some(3000));
        assert_eq!(read_goal(""), None);
        assert_eq!(read_goal("0"), None);
        assert_eq!(read_goal("about"), None);
        assert_eq!(progress(1240, Some(3000)), ("1,240 of 3,000 words · 41%".to_string(), Some(1240.0 / 3000.0)));
        assert_eq!(progress(3200, Some(3000)).1, Some(1.0));
        assert_eq!(progress(3200, Some(3000)).0, "3,200 of 3,000 words · 107%");
        assert_eq!(progress(1, None), ("1 word".to_string(), None));
        assert_eq!(thousands(1234567), "1,234,567");
        let mut p = Passage::new("Genesis 1:1-5", None);
        p.word_goal = Some(2500);
        let again: Passage = toml::from_str(&toml::to_string(&p).unwrap()).unwrap();
        assert_eq!(again.word_goal, Some(2500));
    }

    #[test]
    fn a_folder_is_named_for_its_verses_without_a_colon() {
        assert_eq!(folder_name(&r("Genesis 18:1-33")), "18.1-33");
        assert_eq!(folder_name(&r("Genesis 1:1-2:3")), "1.1-2.3");
        assert_eq!(folder_name(&r("Romans 8:4")), "8.4");
    }

    #[test]
    fn a_manifest_round_trips_and_says_what_it_is() {
        let p = Passage::new("Genesis 18:1-33", Some("  The Third Threat  ".into()));
        let text = p.to_toml();
        assert!(is_manifest(&text), "{text}");
        assert_eq!(Passage::parse(&text).unwrap(), p);
        assert_eq!(p.title.as_deref(), Some("The Third Threat"), "trimmed");
    }

    #[test]
    fn an_empty_title_is_no_title() {
        let p = Passage::new("Jude 3-4", Some("   ".into()));
        assert_eq!(p.title, None);
        assert!(!p.to_toml().contains("title"));
    }

    #[test]
    fn a_sheet_or_a_diagram_is_not_a_manifest() {
        assert!(!is_manifest("reference = \"Jude 4\"\nlanguage = \"greek\"\n"));
        assert!(!is_manifest("kind = \"diagram\"\nreference = \"Jude 4\"\n"));
    }

    #[test]
    fn a_passage_is_listed_by_its_verses_then_its_name() {
        let named = Passage::new("Genesis 18:1-33", Some("The Third Threat".into()));
        assert_eq!(named.label(), "18:1-33 — The Third Threat");
        assert_eq!(Passage::new("Genesis 21:1-8", None).label(), "21:1-8");
        // Something that is not a reference is shown as it was written.
        assert_eq!(Passage::new("The flood", None).label(), "The flood");
    }

    #[test]
    fn each_language_gets_its_own_pair_of_files() {
        let greek = Piece::Interlinear(Language::Greek).file_name();
        let hebrew = Piece::Interlinear(Language::Hebrew).file_name();
        assert_eq!(greek, "Greek interlinear.toml");
        assert_eq!(hebrew, "Hebrew interlinear.toml");
        assert_ne!(
            Piece::Diagram(Language::Greek).file_name(),
            Piece::Diagram(Language::Hebrew).file_name()
        );
        assert_eq!(Piece::Sermon.file_name(), "Sermon.md");
    }

    #[test]
    fn a_document_is_in_a_passage_only_beside_a_manifest() {
        let dir = std::env::temp_dir().join(format!("omaverse-passage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let inside = dir.join("Genesis/18.1-33");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::write(inside.join(MANIFEST), Passage::new("Genesis 18:1-33", None).to_toml())
            .unwrap();
        std::fs::write(inside.join("Notes.md"), "").unwrap();
        std::fs::write(dir.join("Genesis/Genesis.md"), "").unwrap();

        assert_eq!(folder_of(&inside.join("Notes.md")), Some(inside.clone()));
        assert_eq!(folder_of(&dir.join("Genesis/Genesis.md")), None, "the book's own outline");
        assert_eq!(Passage::load(&inside).unwrap().reference, "Genesis 18:1-33");
        assert!(Passage::load(&dir.join("Genesis")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_sermons_details_are_kept_with_its_passage() {
        let mut p = Passage::new("Genesis 1:1-2:3", None);
        assert_eq!(p.details(), "", "nothing recorded says nothing");
        assert!(!p.to_toml().contains("tags"), "and writes nothing");
        p.set_details(
            "  In the Beginning ",
            read_tags("creation, Sabbath; creation, "),
            vec![
                Preached { date: "2027-01-10".into(), place: Some("  ".into()) },
                Preached { date: "2026-12-20".into(), place: Some("Grace Church".into()) },
            ],
        );
        assert_eq!(p.series.as_deref(), Some("In the Beginning"));
        assert_eq!(p.tags, ["creation", "Sabbath"]);
        assert_eq!(p.preached[0].date, "2026-12-20", "in the order they happened");
        assert_eq!(p.preached[1].place, None, "a blank place is no place");
        assert_eq!(
            p.details(),
            "Series: In the Beginning · Preached 2026-12-20 at Grace Church, 2027-01-10 · Tags: creation, Sabbath"
        );
        assert_eq!(Passage::parse(&p.to_toml()).unwrap(), p);
    }

    #[test]
    fn a_passage_written_before_there_were_details_still_reads() {
        let p = Passage::parse("kind = \"passage\"\nreference = \"Jude 3-4\"\n").unwrap();
        assert!(p.preached.is_empty() && p.tags.is_empty() && p.series.is_none());
    }

    #[test]
    fn dates_are_read_as_typed_and_kept_one_way() {
        assert_eq!(read_date("2026-12-20").as_deref(), Some("2026-12-20"));
        assert_eq!(read_date(" 2026-1-4 ").as_deref(), Some("2026-01-04"));
        assert_eq!(read_date("12/20/2026").as_deref(), Some("2026-12-20"));
        assert_eq!(read_date("2/29/2028").as_deref(), Some("2028-02-29"));
        for bad in ["", "soon", "2026-13-01", "2026-02-30", "2/29/2027", "12/20", "20-12-2026"] {
            assert_eq!(read_date(bad), None, "{bad}");
        }
    }

}
