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
    /// The verses, with their book: `Genesis 18:1-33`.
    pub reference: String,
    /// What the passage is called, when it has a name of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Passage {
    pub fn new(reference: impl Into<String>, title: Option<String>) -> Passage {
        let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        Passage { kind: passage_kind(), reference: reference.into(), title }
    }

    pub fn parse(text: &str) -> Result<Passage, toml::de::Error> {
        toml::from_str(text)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// Read the passage a folder holds, if it is one.
    pub fn load(dir: &Path) -> Option<Passage> {
        let text = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
        Passage::parse(&text).ok()
    }

    /// How the passage reads in a list inside its own book: the verses, then
    /// its name. The book is left off because the list is already under it.
    pub fn label(&self) -> String {
        let verses = Reference::parse(&self.reference)
            .map(|r| r.range())
            .unwrap_or_else(|| self.reference.clone());
        match &self.title {
            Some(title) => format!("{verses} — {title}"),
            None => verses,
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
}
