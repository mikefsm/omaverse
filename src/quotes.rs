//! Reading notes: what was marked in the commentaries while a passage was
//! being read, brought in from a spreadsheet and kept with the passage.
//!
//! They are kept in the passage's folder, in a file of their own, and are
//! shown beside the sermon as a list of cards: the words, and under them
//! whose they are. A card is dragged onto the page, and there it becomes a
//! quotation with its footnote -- which is not how it looks in the list, and
//! is not meant to be: the list is for finding, and the page is for saying.
//!
//! Bringing in the same notes twice adds nothing: a note is known by its
//! words and where they are from.

use gtk4 as gtk;
use gtk4::gdk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The file in a passage's folder that its reading notes are kept in. It is
/// neither Markdown nor TOML by its name, so that it is not taken for a
/// document of the passage.
pub const FILE: &str = "reading-notes.json";

/// One thing marked in a book.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    /// What a footnote to it is called in a sermon: `luther8`.
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub book: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub authors: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub page: String,
    /// Where it is from, written out as a footnote would have it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub citation: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub footnotes: String,
    /// What the reader wrote of it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub relevance: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scripture: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub added: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default)]
    notes: Vec<Quote>,
}

/// Where a passage's notes are kept.
pub fn file_in(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(path: &Path) -> Vec<Quote> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Kept>(&text).ok())
        .map(|kept| kept.notes)
        .unwrap_or_default()
}

pub fn save(path: &Path, notes: &[Quote]) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(&Kept { notes: notes.to_vec() }).map_err(std::io::Error::other)?;
    crate::atomic_write(path, text.as_bytes())
}

// ---- reading a spreadsheet --------------------------------------------------

/// A spreadsheet saved as comma-separated values, a row at a time. A value
/// in quotation marks may hold commas and line ends, and a doubled mark
/// stands for one.
pub fn rows(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                c => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows.retain(|row| row.iter().any(|value| !value.trim().is_empty()));
    rows
}

/// The notes in a spreadsheet, its first row saying which column is which.
/// The columns may come in any order, and those not known are passed over;
/// without one for the words themselves there is nothing to read.
pub fn read_csv(text: &str) -> Result<Vec<Quote>, String> {
    let rows = rows(text);
    let Some(head) = rows.first() else { return Err("The file is empty".to_string()) };
    let column = |names: &[&str]| {
        head.iter().position(|title| {
            let title = title.trim().to_lowercase();
            names.iter().any(|name| title == *name)
        })
    };
    let Some(words) = column(&["quote text", "quote", "text", "highlight"]) else {
        return Err("The file has no “Quote Text” column".to_string());
    };
    let columns = [
        column(&["book title", "book", "title"]),
        column(&["author(s)", "authors", "author"]),
        column(&["page number", "page"]),
        column(&["citation"]),
        column(&["footnotes"]),
        column(&["note text", "note", "notes"]),
        column(&["ministry relevance", "relevance"]),
        column(&["tags"]),
        column(&["scripture references", "scripture", "references"]),
        column(&["date added", "date"]),
    ];
    let mut notes = Vec::new();
    for row in &rows[1..] {
        let at = |n: Option<usize>| n.and_then(|n| row.get(n)).map(|v| v.trim().to_string()).unwrap_or_default();
        let text = at(Some(words));
        if text.is_empty() {
            continue;
        }
        notes.push(Quote {
            id: String::new(),
            text,
            book: at(columns[0]),
            authors: at(columns[1]),
            page: at(columns[2]),
            citation: at(columns[3]),
            footnotes: at(columns[4]),
            note: at(columns[5]),
            relevance: at(columns[6]),
            tags: at(columns[7]).split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect(),
            scripture: at(columns[8]),
            added: at(columns[9]),
        });
    }
    Ok(notes)
}

/// What a note is known by: its words and where they are from, with the
/// spacing and the capitals let go, so that the same note saved twice is
/// one note.
fn key(quote: &Quote) -> String {
    let plain = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    format!("{}\u{1f}{}", plain(&quote.text), plain(&quote.citation))
}

/// Add to the notes kept those of `new` that are not among them already,
/// and give each a name for its footnote. Says how many were added.
pub fn merge(kept: &mut Vec<Quote>, new: Vec<Quote>) -> usize {
    let mut known: HashSet<String> = kept.iter().map(key).collect();
    let mut added = 0;
    for mut quote in new {
        if !known.insert(key(&quote)) {
            continue;
        }
        let stem = format!("{}{}", surname(&quote), quote.page.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>());
        let stem = if stem.is_empty() { "note".to_string() } else { stem };
        // A second from the same page is told from the first by a letter.
        quote.id = std::iter::once(stem.clone())
            .chain(('b'..='z').map(|c| format!("{stem}{c}")))
            .chain((2..).map(|n| format!("{stem}-{n}")))
            .find(|id| kept.iter().all(|k| k.id != *id))
            .unwrap_or(stem);
        kept.push(quote);
        added += 1;
    }
    added
}

impl Quote {
    /// Whose words they are, as they would be named under a quotation: the
    /// first of those the citation opens with, or failing that the authors.
    pub fn by(&self) -> String {
        let first = self.citation.split(',').next().unwrap_or("").trim();
        let first = first.split(" and ").next().unwrap_or("").trim();
        if !first.is_empty() && first.split_whitespace().count() <= 5 && self.citation.contains(',') {
            return first.to_string();
        }
        // `Luther, Martin, Pelikan, Jaroslav` is surnames and forenames by turns.
        let mut parts = self.authors.split(',').map(str::trim);
        match (parts.next(), parts.next()) {
            (Some(last), Some(fore)) if !last.is_empty() && !fore.is_empty() => format!("{fore} {last}"),
            (Some(only), _) => only.to_string(),
            _ => String::new(),
        }
    }

    /// The quotation as it is set in a sermon: its words quoted, a line under
    /// them saying whose, and that line calling the footnote.
    pub fn quotation(&self) -> String {
        let mut out = String::new();
        for line in self.text.lines() {
            out.push_str(if line.trim().is_empty() { ">" } else { "> " });
            out.push_str(line.trim_end());
            out.push('\n');
        }
        let by = self.by();
        let call = if self.citation.is_empty() { String::new() } else { format!("[^{}]", self.id) };
        match (by.is_empty(), call.is_empty()) {
            (true, true) => {
                out.pop();
            }
            (true, false) => {
                out.pop();
                out.push_str(&call);
            }
            (false, _) => out.push_str(&format!(">\n> — {by}{call}")),
        }
        out
    }

    /// The footnote that goes at the foot of the sermon, if there is
    /// anything to cite.
    pub fn footnote(&self) -> Option<String> {
        (!self.citation.is_empty()).then(|| format!("[^{}]: {}", self.id, self.citation.split_whitespace().collect::<Vec<_>>().join(" ")))
    }

    /// Whether a sermon has this note in it. Its footnote says so where it
    /// has one, and otherwise its opening words do.
    pub fn used_in(&self, sermon: &str) -> bool {
        if !self.citation.is_empty() {
            return sermon.contains(&format!("[^{}]", self.id));
        }
        self.text.lines().next().is_some_and(|first| !first.trim().is_empty() && sermon.contains(first.trim()))
    }

    /// Everything of it that a search might be for.
    fn searched(&self) -> String {
        format!("{} {} {} {} {} {}", self.text, self.book, self.authors, self.tags.join(" "), self.scripture, self.note)
            .to_lowercase()
    }
}

/// The author's surname, plain and small, to name a footnote by.
fn surname(quote: &Quote) -> String {
    let by = quote.by();
    let last = by.split_whitespace().last().unwrap_or("");
    last.chars().filter(|c| c.is_ascii_alphabetic()).collect::<String>().to_lowercase()
}

/// Put a note into a sermon after the line that `at` falls in, counted in
/// characters: the quotation there, standing clear of what is round it, and
/// its footnote at the foot unless it is there already. Gives the sermon as
/// changed and where the quotation ends.
pub fn set_in(sermon: &str, at: usize, quote: &Quote) -> (String, usize) {
    let chars: Vec<char> = sermon.chars().collect();
    let at = at.min(chars.len());
    let end = (at..chars.len()).find(|n| chars[*n] == '\n').unwrap_or(chars.len());
    let start = (0..at).rev().find(|n| chars[*n] == '\n').map_or(0, |n| n + 1);
    let before: String = chars[..end].iter().collect();
    let after: String = chars[end..].iter().collect();
    let empty_line = chars[start..end].iter().all(|c| c.is_whitespace());

    let mut out = before;
    if !empty_line {
        out.push_str("\n\n");
    } else if !out.is_empty() && !out.ends_with("\n\n") && start > 0 {
        out.push('\n');
    }
    out.push_str(&quote.quotation());
    let caret = out.chars().count();
    // One empty line after it, and no more than was there.
    let breaks = after.chars().take_while(|c| *c == '\n').count();
    out.push_str(match (after.is_empty(), breaks) {
        (true, _) | (false, 1) => "\n",
        (false, 0) => "\n\n",
        _ => "",
    });
    out.push_str(&after);
    if let Some(note) = quote.footnote() {
        let there = sermon.lines().any(|line| line.trim_start().starts_with(&format!("[^{}]:", quote.id)));
        if !there {
            if !out.ends_with('\n') {
                out.push('\n');
            }
            if !out.ends_with("\n\n") {
                out.push('\n');
            }
            out.push_str(&note);
            out.push('\n');
        }
    }
    (out, caret)
}

// ---- the list beside the sermon ---------------------------------------------

/// What is dragged from the list: the name of a note. It is a kind of its
/// own, so that the page takes it as a note and not as words to be typed.
#[derive(Debug, Clone, glib::Boxed)]
#[boxed_type(name = "OmaverseQuote")]
pub struct Dragged(pub String);

pub const CSS: &str = "
.oma-quotes row { padding: 0; }
.oma-quote { padding: 10px 12px 11px 12px; border-bottom: 1px solid alpha(currentColor, 0.1); }
.oma-quote-words { font-family: 'Source Serif 4','SBL BibLit','Noto Serif',serif; }
.oma-quote-by { font-size: 0.82em; font-weight: 700; }
.oma-quote-from { font-size: 0.78em; opacity: 0.62; }
.oma-quote-tag { font-size: 0.7em; padding: 1px 7px; border-radius: 9px; background: alpha(currentColor, 0.1); }
.oma-quote-own { font-size: 0.85em; font-style: italic; border-left: 2px solid alpha(currentColor, 0.3); padding-left: 8px; }
.oma-quote-used .oma-quote-words, .oma-quote-used .oma-quote-from, .oma-quote-used .oma-quote-by { opacity: 0.45; }
.oma-quote-tick { font-size: 0.78em; font-weight: 700; color: #3a9a5c; }
";

struct Inner {
    list: gtk::ListBox,
    search: gtk::SearchEntry,
    count: gtk::Label,
    notes: RefCell<Vec<Quote>>,
    /// Which of them were in the sermon when last it was looked at.
    used: RefCell<Vec<bool>>,
    #[allow(clippy::type_complexity)]
    on_pick: RefCell<Option<Box<dyn Fn(String)>>>,
}

/// The notes of a passage as a list of cards, to be searched and dragged
/// from.
pub struct Panel {
    pub root: gtk::Box,
    inner: Rc<Inner>,
}

impl Panel {
    pub fn new() -> Panel {
        let search = gtk::SearchEntry::builder().placeholder_text("Search the notes").hexpand(true).build();
        search.set_margin_start(8);
        search.set_margin_end(8);
        search.set_margin_bottom(4);
        let count = gtk::Label::builder().xalign(0.0).build();
        count.add_css_class("dim-label");
        count.add_css_class("caption");
        count.set_margin_start(12);
        count.set_margin_bottom(4);
        let list = gtk::ListBox::new();
        list.set_selection_mode(gtk::SelectionMode::None);
        list.add_css_class("oma-quotes");
        // One click is the start of a drag, and must not be taken for a choice.
        list.set_activate_on_single_click(false);
        list.add_css_class("background");
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&search);
        root.append(&count);
        root.append(&scroll);

        let inner = Rc::new(Inner { list, search, count, notes: RefCell::new(Vec::new()), used: RefCell::new(Vec::new()), on_pick: RefCell::new(None) });
        {
            let i = inner.clone();
            inner.list.set_filter_func(move |row| {
                let wanted = i.search.text().to_lowercase();
                let wanted: Vec<&str> = wanted.split_whitespace().collect();
                let notes = i.notes.borrow();
                let Some(note) = notes.get(row.index() as usize) else { return true };
                let all = note.searched();
                wanted.iter().all(|word| all.contains(word))
            });
        }
        {
            let i = inner.clone();
            inner.search.connect_search_changed(move |_| i.list.invalidate_filter());
        }
        {
            // Enter or a double click puts the note where the caret is.
            let i = inner.clone();
            inner.list.connect_row_activated(move |_, row| {
                let id = i.notes.borrow().get(row.index() as usize).map(|n| n.id.clone());
                if let (Some(id), Some(pick)) = (id, i.on_pick.borrow().as_ref()) {
                    pick(id);
                }
            });
        }
        Panel { root, inner }
    }

    /// What to do when a note is chosen without being dragged.
    pub fn connect_pick(&self, f: impl Fn(String) + 'static) {
        *self.inner.on_pick.borrow_mut() = Some(Box::new(f));
    }

    /// Show these notes, those the sermon has already in it marked as used.
    pub fn show(&self, notes: Vec<Quote>, sermon: &str) {
        let list = &self.inner.list;
        while let Some(row) = list.row_at_index(0) {
            list.remove(&row);
        }
        let used = notes.iter().filter(|n| n.used_in(sermon)).count();
        self.inner.count.set_text(&match (notes.len(), used) {
            (0, _) => "No notes yet".to_string(),
            (n, 0) => format!("{n} notes · drag one onto the page"),
            (n, used) => format!("{n} notes · {used} in the sermon"),
        });
        for note in &notes {
            list.append(&card(note, note.used_in(sermon)));
        }
        *self.inner.used.borrow_mut() = notes.iter().map(|n| n.used_in(sermon)).collect();
        *self.inner.notes.borrow_mut() = notes;
        list.invalidate_filter();
    }

    /// Look again at which notes the sermon has in it, as it is written.
    /// Only a card whose mark has changed is made again, so that the list
    /// stays where it was scrolled to.
    pub fn mark(&self, sermon: &str) {
        let notes = self.inner.notes.borrow();
        let now: Vec<bool> = notes.iter().map(|n| n.used_in(sermon)).collect();
        if *self.inner.used.borrow() == now {
            return;
        }
        let list = &self.inner.list;
        for (n, (note, used)) in notes.iter().zip(&now).enumerate() {
            if self.inner.used.borrow().get(n) == Some(used) {
                continue;
            }
            if let Some(old) = list.row_at_index(n as i32) {
                list.remove(&old);
            }
            list.insert(&card(note, *used), n as i32);
        }
        let in_it = now.iter().filter(|u| **u).count();
        self.inner.count.set_text(&match (notes.len(), in_it) {
            (0, _) => "No notes yet".to_string(),
            (n, 0) => format!("{n} notes · drag one onto the page"),
            (n, used) => format!("{n} notes · {used} in the sermon"),
        });
        *self.inner.used.borrow_mut() = now;
        list.invalidate_filter();
    }
}

/// One note as it is shown in the list.
fn card(note: &Quote, used: bool) -> gtk::ListBoxRow {
    let column = gtk::Box::new(gtk::Orientation::Vertical, 5);
    column.add_css_class("oma-quote");
    if used {
        column.add_css_class("oma-quote-used");
    }
    let words = gtk::Label::builder()
        .label(&note.text)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .xalign(0.0)
        .build();
    words.add_css_class("oma-quote-words");
    column.append(&words);

    if !note.note.is_empty() {
        let own = gtk::Label::builder().label(&note.note).wrap(true).xalign(0.0).build();
        own.add_css_class("oma-quote-own");
        column.append(&own);
    }

    let by = note.by();
    let whose = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    if !by.is_empty() {
        let l = gtk::Label::builder().label(&by).xalign(0.0).build();
        l.add_css_class("oma-quote-by");
        whose.append(&l);
    }
    if used {
        let tick = gtk::Label::new(Some("✓ In the sermon"));
        tick.add_css_class("oma-quote-tick");
        whose.append(&tick);
    }
    if whose.first_child().is_some() {
        column.append(&whose);
    }
    let mut from: Vec<String> = Vec::new();
    if !note.book.is_empty() {
        from.push(note.book.clone());
    }
    if !note.page.is_empty() {
        from.push(format!("p. {}", note.page));
    }
    if !note.scripture.is_empty() {
        from.push(note.scripture.clone());
    }
    if !from.is_empty() {
        let l = gtk::Label::builder()
            .label(from.join(" · "))
            .wrap(true)
            .wrap_mode(pango::WrapMode::WordChar)
            .xalign(0.0)
            .build();
        l.add_css_class("oma-quote-from");
        column.append(&l);
    }
    if !note.tags.is_empty() {
        let tags = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        for tag in note.tags.iter().take(6) {
            let l = gtk::Label::new(Some(tag));
            l.add_css_class("oma-quote-tag");
            tags.append(&l);
        }
        column.append(&tags);
    }

    let row = gtk::ListBoxRow::builder().child(&column).build();
    row.set_tooltip_text(Some("Drag onto the sermon, or double-click to put it where the caret is"));
    row.set_cursor_from_name(Some("grab"));
    let drag = gtk::DragSource::builder().actions(gdk::DragAction::COPY).build();
    let id = note.id.clone();
    drag.connect_prepare(move |_, _, _| Some(gdk::ContentProvider::for_value(&Dragged(id.clone()).to_value())));
    // What is carried under the pointer is the card itself.
    let shown = row.clone();
    drag.connect_drag_begin(move |source, _| {
        source.set_icon(Some(&gtk::WidgetPaintable::new(Some(&shown))), 12, 12);
    });
    row.add_controller(drag);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHEET: &str = "\u{feff}Book Title,Author(s),Page Number,Quote Text,Citation,Footnotes,Note Text,Ministry Relevance,Tags,Scripture References,Date Added\r\n\
\"Luther’s Works, Volume 4\",\"Luther, Martin, Pelikan, Jaroslav Jan\",8,\"Just as Abraham does, \"\"so we\"\" should.\n\n2 A note under it.\",\"Martin Luther, Luther’s Works, Vol. 4 (Saint Louis: Concordia, 1964), 8.\",\"\",\"\",\"\",\"luther, genesis\",\"Genesis 21:1\",2026-12-18 16:31\r\n\
Commentary,\"Calvin, John\",537,Short and plain.,\"John Calvin and John King, Commentary on Genesis (Bellingham: Logos, 2010), 537.\",,,,calvin,,2026-12-18\r\n";

    #[test]
    fn a_sheet_is_read_with_its_commas_and_line_ends() {
        let notes = read_csv(SHEET).unwrap();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].text, "Just as Abraham does, \"so we\" should.\n\n2 A note under it.");
        assert_eq!(notes[0].book, "Luther’s Works, Volume 4");
        assert_eq!(notes[0].tags, ["luther", "genesis"]);
        assert_eq!(notes[0].scripture, "Genesis 21:1");
        assert_eq!(notes[1].page, "537");
        assert_eq!(notes[0].by(), "Martin Luther");
        assert_eq!(notes[1].by(), "John Calvin");
        assert!(read_csv("Title,Author\nx,y\n").is_err());
    }

    #[test]
    fn the_same_notes_brought_in_again_add_nothing() {
        let mut kept = Vec::new();
        assert_eq!(merge(&mut kept, read_csv(SHEET).unwrap()), 2);
        assert_eq!(kept[0].id, "luther8");
        assert_eq!(kept[1].id, "calvin537");
        // Again, and with the spacing changed, and one that is new.
        let mut again = read_csv(SHEET).unwrap();
        again[1].text = "  short   and PLAIN. ".to_string();
        let mut other = again[0].clone();
        other.text = "Another from the same page.".to_string();
        again.push(other);
        assert_eq!(merge(&mut kept, again), 1);
        assert_eq!(kept.len(), 3);
        assert_eq!(kept[2].id, "luther8b", "told from the first by a letter");
    }

    #[test]
    fn a_note_is_set_in_a_sermon_as_a_quotation_with_its_footnote() {
        let mut kept = Vec::new();
        merge(&mut kept, read_csv(SHEET).unwrap());
        let calvin = &kept[1];
        assert_eq!(calvin.quotation(), "> Short and plain.\n>\n> — John Calvin[^calvin537]");
        let sermon = "# Title\n\nOne paragraph.\n\nAnother.\n";
        let (out, caret) = set_in(sermon, 12, calvin);
        assert_eq!(
            out,
            "# Title\n\nOne paragraph.\n\n> Short and plain.\n>\n> — John Calvin[^calvin537]\n\nAnother.\n\n\
             [^calvin537]: John Calvin and John King, Commentary on Genesis (Bellingham: Logos, 2010), 537.\n"
        );
        assert_eq!(out.chars().nth(caret - 1), Some(']'));
        assert!(calvin.used_in(&out) && !calvin.used_in(sermon));
        // A second time, the footnote is not written twice.
        let (twice, _) = set_in(&out, 0, calvin);
        assert_eq!(twice.matches("[^calvin537]:").count(), 1);
        // Several paragraphs are all quoted.
        assert!(kept[0].quotation().starts_with("> Just as Abraham does, \"so we\" should.\n>\n> 2 A note under it.\n>\n> — Martin Luther"));
    }

    #[test]
    fn notes_are_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("omaverse-quotes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut kept = Vec::new();
        merge(&mut kept, read_csv(SHEET).unwrap());
        save(&file_in(&dir), &kept).unwrap();
        assert_eq!(load(&file_in(&dir)), kept);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Read a real sheet, to see that it is read: `OMAVERSE_NOTES` names it.
    #[test]
    #[ignore]
    fn a_real_sheet_is_read() {
        let Ok(path) = std::env::var("OMAVERSE_NOTES") else { return };
        let notes = read_csv(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut kept = Vec::new();
        let added = merge(&mut kept, notes.clone());
        println!("{} rows, {added} kept", notes.len());
        for note in &kept {
            println!("{:14} {:18} {}", note.id, note.by(), note.text.chars().take(50).collect::<String>().replace('\n', " "));
        }
        assert_eq!(merge(&mut kept, notes), 0);
    }
}
