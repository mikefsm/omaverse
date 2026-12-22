//! UI: library sidebar | outline navigation | the whole document.
//!
//! The text buffer holds the file verbatim and is the single source of truth.
//! The outline tree is derived from it: a table of contents you navigate and
//! fold with, not a separate thing to keep in sync. Appearance is all tags, so
//! what is saved is exactly what was typed.

use crate::config::{self, Config};
use crate::docview;
use crate::edit::{self, Cmd};
use crate::canvas::Canvas;
use crate::pdfout;
use crate::reference::Reference;
use crate::diagram::Diagram;
use crate::interlinear::Interlinear;
use crate::library;
use crate::stepper::Stepper;
use crate::wordgrid::WordGrid;
use crate::model::{parse_path_key, path_key, Document, NodePath, Note, NoteKind};
use crate::nodeobj::NodeObject;
use crate::parse;
use crate::passage::{self, Passage, Piece};
use crate::source;
use crate::state::{self, DocState};
use crate::theme;

use gtk4 as gtk;
use gtk4::gdk;
use gtk4::gio;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use libadwaita as adw;
use adw::prelude::*;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

const STYLE_MS: u64 = 200;
const SAVE_DOC_MS: u64 = 800;
const SAVE_STATE_MS: u64 = 2000;
const WATCH_MS: u64 = 1500;
/// The size a sermon is written at, in points, and how wide its column is,
/// in characters: Omawrite's twenty pixels and sixty-five characters.
const WRITE_SIZE: f64 = 15.0;
/// How many characters wide a sermon's column may be set: narrow, wide and
/// extra wide, by the names they are kept under.
const WRITE_COLUMNS: [(&str, &str, i32); 3] = [("narrow", "Narrow", 65), ("wide", "Wide", 90), ("extra", "Extra wide", 120)];

/// What can be set beside a sermon while it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Beside {
    /// A sheet's glosses read as running text: the writer's own English.
    English(PathBuf),
    /// A sheet's words in their own language.
    Text(PathBuf),
    /// Another document of the passage: its notes, say.
    File(PathBuf),
    /// The part of the book's outline that is about the passage.
    Outline(PathBuf, String),
    /// What was marked in the commentaries, as cards to be dragged in.
    Quotes(PathBuf),
    /// What Claude made of the sermon, for the passage in this folder.
    Analysis(PathBuf),
}

/// What reading notes are called where what goes beside a sermon is chosen.
const READING_NOTES: &str = "Reading notes";
/// What Claude's reading of a sermon is called in the list of what goes beside it.
const ANALYSIS: &str = "Claude's analysis";
/// How long one pass of styling may spend reading lines for their grammar.
const GRAMMAR_AT_ONCE: Duration = Duration::from_millis(25);

/// How large what is beside a sermon is set, in points, until it is changed.
const BESIDE_SIZE: f64 = 12.5;
/// How many depths of heading an outline beside a sermon tells apart.
const OUTLINE_LEVELS: usize = 6;

const CSS: &str = "
/* Buttons are made to be found and to be hit: larger all through the
   program than the desktop would have them, and their pictures with them.
   The window's own, and those of a calendar, are left as they come. */
button { min-height: 42px; min-width: 42px; }
button.text-button { padding-left: 16px; padding-right: 16px; font-size: 11.5pt; }
button image, menubutton image { -gtk-icon-size: 22px; }
headerbar { min-height: 58px; }
windowcontrols button { min-height: 24px; min-width: 24px; }
windowcontrols button image { -gtk-icon-size: 16px; }
calendar button { min-height: 24px; min-width: 24px; }
spinbutton button { min-height: 36px; min-width: 36px; }
spinbutton button image, calendar button image, dropdown image, row image, entry image { -gtk-icon-size: 16px; }
.oma-doc { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek','Source Serif 4','Noto Serif',serif; font-size: 12.5pt; }
.oma-outline { font-size: 10.5pt; }
.oma-word { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 19pt; }
.oma-annot { font-size: 9.5pt; color: alpha(@window_fg_color, 0.84); min-height: 15px; }
.oma-annot.gloss { font-style: italic; }
.oma-annot.parse { font-family: 'IBM Plex Mono', monospace; font-size: 8.5pt; color: @oma_cyan; }
/* A row with nothing written in it yet: a dashed line where it will go. */
.oma-annot.oma-blank { min-width: 26px; border-bottom: 1px dashed alpha(@window_fg_color, 0.4); margin: 0 3px 2px 3px; min-height: 12px; }
button.oma-cell { padding: 1px 6px 3px 6px; min-height: 0; min-width: 0; border-radius: 6px; font-weight: normal; }
button.oma-cell:focus { background: alpha(@oma_cyan, 0.12); outline: 2px solid @oma_cyan; outline-offset: -2px; }
.oma-key { font-size: 10.5pt; opacity: 0.75; font-style: italic; }
.oma-verse { font-family: 'IBM Plex Mono', monospace; font-size: 7.5pt; min-height: 13px; }
.oma-verse.oma-badge { background-color: alpha(@oma_cyan, 0.85); color: @window_bg_color; border-radius: 6px; padding: 0 5px; font-weight: 700; }
.oma-step-word { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 48pt; }
.oma-stepper entry { font-size: 13.5pt; min-height: 40px; }
.oma-stepper .oma-group { font-size: 10pt; }
.oma-stepper .oma-key { font-size: 12.5pt; }
.oma-stepper .oma-step-ask { font-size: 9.5pt; }
.oma-stepper .oma-chip-pick { font-size: 11.5pt; }
.oma-step-verdict { color: @warning_color; font-weight: 600; }
button.oma-step-near { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 26pt; font-weight: normal; opacity: 0.35; }
button.oma-step-near:hover { opacity: 0.7; }
.oma-step-ask { font-size: 9pt; color: alpha(@window_fg_color, 0.84); }
button.oma-chip-pick { padding: 5px 14px; min-height: 26px; min-width: 0; font-weight: normal; border: 1px solid alpha(@window_fg_color, 0.16); background-image: none; box-shadow: none; }
button.oma-chip-pick:checked { border-color: @oma_cyan; color: @oma_cyan; font-weight: 700; background-color: alpha(@oma_cyan, 0.12); }
.oma-step-verse { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 15pt; }
.oma-step-summary { font-size: 10.5pt; }
.oma-progress text { font-size: 8.5pt; opacity: 0.7; }
.oma-details { padding: 8px 14px; border-bottom: 1px solid alpha(currentColor, 0.12); }
.oma-write-title { font-size: 13pt; font-weight: 700; }
.oma-details button { min-height: 30px; min-width: 0; padding: 2px 9px; font-size: 9.5pt; }
.oma-wordcount progressbar trough, .oma-wordcount progressbar progress { min-height: 6px; border-radius: 3px; }
/* 11pt and not 10.5: at 10.5 the tops of the figures fall between two rows
   of the screen and are drawn so faint they look cut off. */
.oma-wordcount { font-family: 'IBM Plex Mono', monospace; font-size: 11pt; padding: 3px 10px; border-radius: 8px; background-color: alpha(@window_bg_color, 0.85); color: alpha(@window_fg_color, 0.8); }
.oma-beside { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek','Source Serif 4','Noto Serif',serif; font-size: 12.5pt; }
/* What every screen is made of. The eyebrow, card, pill, meter and the
   primary and secondary buttons are with the home page's, which first had
   them; these are the rest. */
.oma-crumb { font-weight: 400; color: alpha(@window_fg_color, 0.84); }
.oma-crumb-sub { font-size: 9pt; color: alpha(@window_fg_color, 0.84); }
.oma-crumb-sub.oma-error { color: @oma_red; }
.oma-status { padding: 4px 14px; min-height: 34px; border-top: 1px solid alpha(@window_fg_color, 0.14); font-family: 'IBM Plex Mono', monospace; font-size: 9pt; color: alpha(@window_fg_color, 0.84); }
.oma-status button { min-height: 22px; padding-top: 4px; padding-bottom: 4px; font-family: 'Hanken Grotesk','Inter','Cantarell',sans-serif; }
button.oma-ghost { background: none; box-shadow: none; border: none; font-weight: 600; color: @oma_cyan; min-height: 24px; padding: 4px 10px; }
button.oma-ghost:hover { background-color: alpha(@window_fg_color, 0.08); }
button.oma-secondary.purple { background-color: alpha(@oma_purple, 0.08); color: @oma_purple; border-color: @oma_purple; }
button.oma-secondary.purple:hover { background-color: alpha(@oma_purple, 0.18); }
.oma-pill.cyan { background-color: alpha(@oma_cyan, 0.18); color: @oma_cyan; }
.oma-pill.green { background-color: alpha(@oma_green, 0.18); color: @oma_green; }
.oma-pill.purple { background-color: alpha(@oma_purple, 0.18); color: @oma_purple; }
.oma-pill.quiet { background-color: alpha(@window_fg_color, 0.1); color: alpha(@window_fg_color, 0.84); }
.oma-bar { padding: 6px 12px; }
.oma-bar button, .oma-bar dropdown > button, .oma-bar entry, .oma-bar menubutton > button { min-height: 28px; }
.oma-side { border-left: 1px solid alpha(@window_fg_color, 0.14); padding: 16px 18px; }
.oma-side-title { font-weight: 700; }
.oma-rung { padding: 5px 8px; border-radius: 8px; border: 1px solid transparent; min-height: 0; font-weight: 400; }
.oma-rung:checked { border-color: @oma_cyan; background-color: alpha(@oma_cyan, 0.12); font-weight: 700; }
.oma-rung-n { font-family: 'IBM Plex Mono', monospace; font-size: 9.5pt; }
.oma-swab { min-width: 14px; min-height: 14px; border-radius: 4px; border: 1px solid alpha(@window_fg_color, 0.3); }
.oma-swab.g0, .oma-swab.g1 { background-color: @oma_red; color: @oma_red; }
.oma-swab.g2 { background-color: @oma_orange; color: @oma_orange; }
.oma-swab.g3 { background-color: @oma_amber; color: @oma_amber; }
.oma-swab.g4 { background-color: @oma_green; color: @oma_green; }
.oma-small { font-size: 9pt; }
.oma-wheel:focus-visible { outline: 2px solid @oma_cyan; outline-offset: -3px; border-radius: 8px; }
.oma-thisweek { border-left: 3px solid @oma_cyan; padding-left: 6px; color: @oma_cyan; }
.oma-sermons .oma-passage { font-weight: 400; }
.oma-sermons .oma-passage.oma-monthstart, .oma-sermons box > .oma-passage { font-weight: 700; color: @oma_bright; }
.oma-sermons button.oma-ghost { min-height: 0; padding: 0 8px; }
.oma-sermons row:selected label, .oma-sermons row:selected button.oma-ghost { color: @accent_fg_color; }
.oma-bar button.text-button { padding-left: 12px; padding-right: 12px; }
.oma-stat { font-family: 'IBM Plex Mono', monospace; font-size: 14pt; font-weight: 600; color: @oma_bright; }
.oma-stat-tile { padding: 10px 12px; border-radius: 12px; }
button.oma-row { padding: 6px 8px; min-height: 30px; border-radius: 8px; font-weight: normal; }
button.oma-row image { -gtk-icon-size: 16px; }
.oma-group-box { border: 1px solid alpha(@window_fg_color, 0.16); border-radius: 10px; padding: 0 2px; }
button.oma-tab { min-height: 22px; padding: 4px 6px; font-size: 10pt; font-weight: 600; }
button.oma-tab:checked { color: @oma_purple; }
.oma-bible-refname { color: @oma_purple; font-weight: 700; }
.oma-read-heading { font-weight: 700; opacity: 0.7; }
.oma-read-word { font-size: 20pt; font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; }
.oma-read-gloss { font-size: 12pt; }
.oma-bible { font-family: 'Literata','Source Serif 4','Source Serif Pro','Charter','Iowan Old Style','Georgia','DejaVu Serif',serif; }
.oma-bible-pane { border-left: 1px solid alpha(currentColor, 0.15); }
.oma-bible-note { padding: 6px 8px; border-radius: 8px; background: alpha(currentColor, 0.06); margin-top: 4px; }
.oma-bible-ref { padding: 4px 6px; }
.oma-bible-quoted { font-style: italic; opacity: 0.8; margin-bottom: 4px; }
.oma-bible-said { font-size: 0.9em; font-weight: normal; opacity: 0.75; }
.oma-swatch-button { min-width: 0; min-height: 0; padding: 6px 5px; }
.oma-swatch-button image { -gtk-icon-size: 16px; }
button.oma-narrow { min-width: 0; padding-left: 10px; padding-right: 10px; }
.oma-bible-original { font-size: 15pt; font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; }
.oma-swatch { min-width: 16px; min-height: 16px; border-radius: 8px; }
.oma-swatch-yellow { background: #facc15; }
.oma-swatch-green { background: #4ac878; }
.oma-swatch-blue { background: #60a5fa; }
.oma-swatch-pink { background: #f472b6; }
.oma-swatch-orange { background: #fb923c; }
.oma-zoom { background: @window_bg_color; border-radius: 8px; opacity: 0.92; }
.oma-kinds { padding: 2px 6px 10px 6px; }
button.oma-kind { min-height: 0; min-width: 0; padding: 5px 4px 3px 4px; border: 1px solid alpha(@window_fg_color, 0.12); background-image: none; box-shadow: none; }
button.oma-kind:checked { border-color: @oma_cyan; background-color: alpha(@oma_cyan, 0.14); outline: 1px solid @oma_cyan; outline-offset: -2px; }
.oma-kind-name { font-size: 8.5pt; }
.oma-chip.oma-placed { opacity: 0.55; }
.oma-kinds flowboxchild { padding: 0; }
.oma-word-entry { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 14pt; }
.oma-group { font-size: 9pt; font-weight: bold; letter-spacing: 0.04em; }
.oma-passage { font-weight: 600; }
.oma-arrow { opacity: 0.55; }
.oma-piece { font-size: 10pt; opacity: 0.85; }
.oma-passage-add { min-height: 32px; min-width: 32px; padding: 0; opacity: 0.7; }
.oma-error { color: #e01b24; }
.oma-badge { font-size: 8pt; opacity: 0.55; letter-spacing: 0.03em;
             border: 1px solid alpha(currentColor, 0.3); border-radius: 4px; padding: 0 4px; }
.oma-canvas { background: @view_bg_color; }
.oma-bank { background: @headerbar_bg_color; }
.oma-chip { font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; font-size: 15pt;
            padding: 2px 8px; border-radius: 6px; background: alpha(currentColor, 0.09); }
";

pub struct App {
    cfg: RefCell<Config>,
    /// Cache of the parsed buffer, refreshed on a debounce. The buffer, not
    /// this, is authoritative.
    doc: Rc<RefCell<Document>>,
    path: RefCell<Option<PathBuf>>,
    dstate: RefCell<DocState>,
    selected: RefCell<Option<NodePath>>,

    dirty_doc: Cell<bool>,
    dirty_style: Cell<bool>,
    /// The cursor moved; the outline highlight needs catching up on a tick
    /// rather than synchronously, which would run on every keystroke.
    dirty_cursor: Cell<bool>,
    dirty_state: Cell<bool>,
    /// Guards against queueing the post-fold work more than once per pass.
    fold_pending: Cell<bool>,
    /// Expansion changes seen since the last settle, resolved together.
    pending_toggles: RefCell<Vec<(NodePath, bool)>>,
    /// Set while the app drives the widgets, so their change signals are not
    /// mistaken for the user typing.
    loading: Cell<bool>,

    window: adw::ApplicationWindow,
    wtitle: adw::WindowTitle,
    split: adw::OverlaySplitView,
    paned: gtk::Paned,
    stack: gtk::Stack,
    root_store: gio::ListStore,
    tree: gtk::TreeListModel,
    selection: gtk::SingleSelection,
    list: gtk::ListView,
    view: gtk::TextView,
    buffer: gtk::TextBuffer,
    libbox: gtk::ListBox,
    lib_paths: RefCell<Vec<Option<PathBuf>>>,
    /// Which rows of the sidebar are passages, and the folder each stands for.
    lib_passages: RefCell<Vec<(i32, PathBuf)>>,
    /// The rows of the sidebar that open and close what is under them, and
    /// the name each is remembered by.
    lib_heads: RefCell<Vec<(i32, String)>>,
    /// For each row of the sidebar, the headings it sits under.
    lib_under: RefCell<Vec<Vec<String>>>,
    /// The arrow on each heading, to be turned as it opens and closes.
    lib_arrows: RefCell<Vec<(String, gtk::Image)>>,
    /// The headings that are closed.
    lib_closed: RefCell<std::collections::HashSet<String>>,
    recent: RefCell<Vec<PathBuf>>,
    /// Text lifted out of the buffer by folding, with a mark where it belongs.
    folds: RefCell<Vec<Fold>>,
    /// Size and modification time of the file as omaverse last left it, so a
    /// change made by anything else can be told apart from its own writes.
    disk_stamp: RefCell<Option<(u64, u64)>>,
    /// True while a conflict is unresolved. Autosave stops, so the file on disk
    /// is never overwritten while the question is still open.
    conflict: Cell<bool>,
    /// Whether the question has already been put to the user.
    conflict_asked: Cell<bool>,
    /// True while a note popover is open. The document's key handler runs in
    /// capture phase, so without this it intercepts Tab and Escape on their way
    /// down and the popover never sees them.
    note_open: Cell<bool>,
    /// The disclosure triangles, painted over the text beside each title.
    gutter: RefCell<Option<gtk::DrawingArea>>,
    /// The words said under each heading of a sermon, by the heading's line.
    section_words: RefCell<Vec<(usize, usize)>>,
    doc_overlay: gtk::Overlay,
    /// Shown only while an interlinear is open.
    to_diagram: gtk::Button,
    /// Shown whenever a document is open.
    related_btn: gtk::Button,
    /// What is recorded about the sermon that is open, above its text.
    details_bar: gtk::Box,
    details_pills: gtk::Box,
    write_eyebrow: gtk::Label,
    write_title: gtk::Label,
    write_tools: gtk::Box,
    write_serif: Cell<bool>,
    beside_tabs: gtk::Box,
    word_pct: gtk::Label,
    /// Shown only for a diagram that remembers its sheet.
    to_sheet: gtk::Button,
    /// Shown only while an interlinear is open.
    rows_btn: gtk::Button,
    /// Turns the sheet into one word at a time, and back.
    step_btn: gtk::ToggleButton,
    /// Over an interlinear, whichever way it is being worked: the choice
    /// between the two ways, the rows shown, and how much of it is done.
    work_bar: gtk::Box,
    sheet_btn: gtk::ToggleButton,
    row_toggles: Vec<(&'static str, gtk::ToggleButton)>,
    sheet_done: gtk::Label,
    sheet_meter: gtk::ProgressBar,
    /// The paper chosen last time, so the choice does not have to be made twice
    /// in a row.
    last_paper: Cell<usize>,
    /// The sidebar row a context menu was opened on.
    menu_target: RefCell<Option<PathBuf>>,
    toasts: adw::ToastOverlay,
    /// The undo offer for the last removed word. Only the most recent removal
    /// can be taken back: an older offer would put its word back at an index
    /// that has since moved.
    last_removal: RefCell<Option<adw::Toast>>,
    /// The interlinear surface, shown instead of the outline for a sheet.
    grid: WordGrid,
    stepper: Stepper,
    /// Set while a sermon is open: it is written as a page of plain
    /// Markdown, with none of an outline's apparatus. See `writer`.
    writing: Cell<bool>,
    /// An outline's history, for undo and redo. See `history`.
    history: RefCell<Option<crate::history::History>>,
    history_dirty: Cell<bool>,
    /// Set while the column is waiting to be put in the middle.
    fitting: Rc<Cell<bool>>,
    write_size: Cell<f64>,
    /// How many characters wide the sermon's column is.
    write_column: Cell<i32>,
    write_css: gtk::CssProvider,
    word_count: gtk::Label,
    word_bar: gtk::ProgressBar,
    word_box: gtk::Box,
    /// How many words the open sermon is meant to run to.
    word_goal: Cell<Option<u32>>,
    doc_scroll: gtk::ScrolledWindow,
    /// The outline, or what is set beside a sermon, at the page's left.
    side_stack: gtk::Stack,
    beside_btn: gtk::ToggleButton,
    /// Shown only while an outline is open.
    fold_btn: gtk::Button,
    beside_dd: gtk::DropDown,
    beside_view: gtk::TextView,
    beside_sources: RefCell<Vec<(String, Beside)>>,
    beside_choice: RefCell<String>,
    beside_setting: Cell<bool>,
    /// How large what is beside a sermon is set, in points.
    beside_size: Rc<Cell<f64>>,
    /// The text beside a sermon, or the cards of its reading notes.
    beside_inner: gtk::Stack,
    quotes: crate::quotes::Panel,
    /// What Claude made of the sermon, with the changes it offers.
    analysis: crate::analysis::Panel,
    /// The passage whose sermon is with Claude now, and the way to call it
    /// off.
    #[allow(clippy::type_complexity)]
    analysing: RefCell<Option<(PathBuf, std::sync::Arc<std::sync::atomic::AtomicBool>)>>,
    /// Whether there is an API key, once that has been looked into.
    keyed: Cell<Option<bool>>,
    /// The conversation with Claude an answer is awaited in: whose passage,
    /// about what, and the way to give it up.
    #[allow(clippy::type_complexity)]
    talking: RefCell<Option<(PathBuf, crate::analysis::Item, std::sync::Arc<std::sync::atomic::AtomicBool>)>>,
    /// The passage whose analysis the pane last showed.
    analysis_of: RefCell<Option<PathBuf>>,
    home: crate::home::Home,
    /// Set while a text is being fetched for reading, so it is asked for once.
    fetching: Cell<bool>,
    fetch_queue: RefCell<Vec<source::Corpus>>,
    /// Set while what is being fetched was not asked for, so that failing
    /// says nothing.
    fetch_quiet: Cell<bool>,
    bible_fetching: Cell<bool>,
    reader: crate::reader::Reader,
    planner: crate::planner::Planner,
    bible: crate::bibleview::BibleView,
    /// Every sermon and its day, a year at a time. See `sermons`.
    sermons: crate::sermons::Sermons,
    sheet: RefCell<Option<Interlinear>>,
    /// The sheet as it was, for undo. A diagram and an outline keep their own.
    sheet_history: RefCell<crate::interlinear::History>,
    /// The diagramming surface. It owns the open diagram; `App` only asks for
    /// it when saving.
    canvas: Canvas,
    /// None when no dictionary is installed; spelling is simply not marked then.
    speller: Option<crate::spell::Speller>,
    /// Grammar, for a sermon, and whether it is asked for.
    grammar: crate::grammar::Checker,
    grammar_on: Cell<bool>,
    /// A section lifted by Cut, waiting to be pasted. Kept here rather than on
    /// the system clipboard so cutting a section never clobbers what you copied.
    clipboard: RefCell<Option<crate::model::Node>>,
}

/// What a toggle edit did to the headings, so the closed toggles after it can
/// be carried across to where they have moved.
enum Change {
    /// A heading now stands on this buffer line where there was none.
    Added { line: usize },
    /// The heading at this position in the document walk was cut in two.
    Split { at: usize },
    /// The heading at this position in the document walk is gone.
    Removed { at: usize },
}

/// A folded-away section. GtkTextView has no real folding -- an `invisible` tag
/// hides the glyphs but keeps the line boxes, leaving a blank hole as tall as
/// what it hid -- so the text is removed from the buffer and parked here. The
/// mark moves with surrounding edits, so it still points at the right place
/// when the section is restored.
struct Fold {
    mark: gtk::TextMark,
    text: String,
}

pub fn build(gapp: &adw::Application, cli: Option<PathBuf>) -> Rc<App> {
    load_css();
    let themed = install_theme();
    // Where no theme publishes a palette, as on a Mac, and nothing has been
    // chosen yet, begin as the desktop is: light on a light one.
    let unthemed = theme::Palette::load().is_none();
    LIGHT.store(
        state::load_window_state().light.unwrap_or_else(|| unthemed && !adw::StyleManager::default().is_dark()),
        std::sync::atomic::Ordering::Relaxed,
    );
    apply_theme(&themed);
    // Switching omarchy theme rewrites the palette; notice it and restyle.
    {
        let provider = themed.clone();
        let mut seen = theme::current_name();
        glib::timeout_add_local(Duration::from_secs(4), move || {
            let now = theme::current_name();
            if now != seen {
                seen = now;
                apply_theme(&provider);
            }
            glib::ControlFlow::Continue
        });
    }
    let cfg = config::load();
    let wstate = state::load_window_state();
    let doc: Rc<RefCell<Document>> = Rc::new(RefCell::new(Document::default()));

    // ---- outline navigation ------------------------------------------------
    let root_store = gio::ListStore::new::<NodeObject>();
    let tree = gtk::TreeListModel::new(root_store.clone(), false, false, {
        let doc = doc.clone();
        move |item| {
            let obj = item.downcast_ref::<NodeObject>()?;
            let p = obj.path();
            let d = doc.borrow();
            let node = d.get(&p)?;
            if node.children.is_empty() {
                return None;
            }
            let store = gio::ListStore::new::<NodeObject>();
            for (i, c) in node.children.iter().enumerate() {
                let mut cp = p.clone();
                cp.push(i);
                store.append(&NodeObject::new(cp, &c.title, !c.children.is_empty()));
            }
            Some(store.upcast())
        }
    });
    let selection = gtk::SingleSelection::new(Some(tree.clone()));
    selection.set_autoselect(false);
    selection.set_can_unselect(true);

    let factory = gtk::SignalListItemFactory::new();
    factory.connect_unbind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        unsafe {
            if let Some(b) = item.steal_data::<glib::Binding>("oma-title-binding") {
                b.unbind();
            }
        }
    });

    let list = gtk::ListView::new(Some(selection.clone()), Some(factory.clone()));
    list.add_css_class("oma-outline");
    let outline_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&list)
        .build();

    // ---- the document ------------------------------------------------------
    let view = gtk::TextView::builder()
        .wrap_mode(gtk::WrapMode::Word)
        .left_margin(12)
        .right_margin(36)
        .top_margin(16)
        .bottom_margin(240) // room to scroll the last section up the page
        .build();
    view.add_css_class("oma-doc");
    let buffer = view.buffer();
    buffer.set_enable_undo(true);
    docview::install_tags(&buffer);

    let doc_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&view)
        .build();

    // The disclosure triangles are painted over the text rather than into it,
    // so they can sit right beside each title without being part of the file.
    let doc_overlay = gtk::Overlay::new();
    doc_overlay.set_child(Some(&doc_scroll));
    doc_overlay.set_vexpand(true);
    // Above a sermon, what is recorded about it: its series, when and where
    // it was preached, its tags. They are kept with the passage, not in the
    // manuscript, so this is where they are seen while writing; clicking
    // changes them.
    let details_bar = gtk::Box::new(gtk::Orientation::Vertical, 6);
    details_bar.add_css_class("oma-details");
    let write_eyebrow = gtk::Label::new(None);
    write_eyebrow.add_css_class("oma-eyebrow");
    write_eyebrow.set_xalign(0.0);
    write_eyebrow.set_ellipsize(pango::EllipsizeMode::End);
    let write_title = gtk::Label::new(None);
    write_title.add_css_class("oma-write-title");
    write_title.set_xalign(0.0);
    write_title.set_ellipsize(pango::EllipsizeMode::End);
    let named = gtk::Box::new(gtk::Orientation::Vertical, 2);
    named.set_hexpand(true);
    named.append(&write_eyebrow);
    named.append(&write_title);
    // At the right: how wide the column is, how large the type, and whether
    // anything is set beside.
    let write_tools = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    write_tools.set_valign(gtk::Align::Center);
    let widths = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    widths.add_css_class("linked");
    for (name, label, _) in WRITE_COLUMNS {
        let b = gtk::ToggleButton::with_label(label.split(' ').next().unwrap_or(label));
        b.set_action_name(Some("win.write-width"));
        b.set_action_target_value(Some(&name.to_variant()));
        b.set_tooltip_text(Some(&format!("{label}: how wide the sermon's column is")));
        widths.append(&b);
    }
    write_tools.append(&widths);
    let sizes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    sizes.add_css_class("linked");
    for (label, action, tip) in [
        ("A−", "win.write-smaller", "Smaller type (Ctrl+−)"),
        ("A+", "win.write-larger", "Larger type (Ctrl++)"),
    ] {
        let b = gtk::Button::with_label(label);
        b.set_action_name(Some(action));
        b.set_tooltip_text(Some(tip));
        sizes.append(&b);
    }
    write_tools.append(&sizes);
    write_tools.set_visible(false);
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    top.append(&named);
    top.append(&write_tools);
    details_bar.append(&top);
    let details_pills = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let details_edit = gtk::Button::with_label("Edit details");
    details_edit.add_css_class("oma-ghost");
    details_edit.set_tooltip_text(Some("Its series, when and where it is preached, its readings and tags"));
    let under = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    under.append(&details_pills);
    under.append(&details_edit);
    details_bar.append(&under);
    details_bar.set_visible(false);
    // How long the sermon is, in the corner, as a writing page says it.
    let word_count = gtk::Label::new(None);
    // And how far along it is, when the sermon was given a length.
    let word_bar = gtk::ProgressBar::new();
    word_bar.set_size_request(150, -1);
    word_bar.set_valign(gtk::Align::Center);
    word_bar.set_visible(false);
    word_bar.add_css_class("oma-meter");
    word_bar.add_css_class("cyan");
    let word_pct = gtk::Label::new(None);
    let word_box = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    word_box.append(&word_count);
    word_box.append(&word_bar);
    word_box.append(&word_pct);
    word_box.add_css_class("oma-status");
    word_box.set_visible(false);

    // What is set beside a sermon: the passage in the writer's own English,
    // or in its own language, or the notes on it.
    let beside_dd = gtk::DropDown::from_strings(&[]);
    beside_dd.set_margin_top(8);
    beside_dd.set_margin_bottom(4);
    beside_dd.set_margin_start(8);
    beside_dd.set_margin_end(8);
    let beside_view = gtk::TextView::builder()
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::Word)
        .left_margin(16)
        .right_margin(14)
        .top_margin(8)
        .bottom_margin(60)
        .pixels_below_lines(8)
        .build();
    beside_view.add_css_class("oma-beside");
    beside_view.buffer().create_tag(
        Some("verse"),
        &[("scale", &0.7), ("weight", &700), ("foreground", &"rgba(140,143,150,1)")],
    );
    beside_view.buffer().create_tag(Some("strong"), &[("weight", &700)]);
    beside_view.buffer().create_tag(Some("em"), &[("style", &pango::Style::Italic)]);
    beside_view.buffer().create_tag(Some("underline"), &[("underline", &pango::Underline::Single)]);
    beside_view.buffer().create_tag(Some("code"), &[("family", &"monospace")]);
    // An outline beside a sermon: each heading smaller and further in than
    // the one it is under, and what is written under a heading set flush
    // beneath it.
    for level in 0..OUTLINE_LEVELS {
        let inset = 16 + 12 * level.saturating_sub(1) as i32;
        let head = gtk::TextTag::builder().name(format!("outline-h{level}")).left_margin(inset).weight(700);
        let head = match level {
            0 => head.scale(1.35).pixels_below_lines(10),
            1 => head.scale(1.12).pixels_above_lines(12).pixels_below_lines(6),
            2 => head.scale(0.98).pixels_above_lines(20).pixels_below_lines(5),
            // The smallest are set as labels: small capitals, spaced out.
            _ => head
                .scale(0.78)
                .letter_spacing(1100)
                .text_transform(pango::TextTransform::Uppercase)
                .foreground("rgba(140,143,150,1)")
                .pixels_above_lines(18)
                .pixels_below_lines(4),
        };
        beside_view.buffer().tag_table().add(&head.build());
        let body = gtk::TextTag::builder()
            .name(format!("outline-b{level}"))
            .left_margin(inset)
            .scale(0.94)
            .pixels_inside_wrap(2)
            .pixels_below_lines(7)
            .build();
        beside_view.buffer().tag_table().add(&body);
    }
    // A hairline across the pane, over each of a section's main headings: a
    // line of no words, as low as a line can be, with a ground of its own.
    beside_view.buffer().create_tag(
        Some("outline-rule"),
        &[
            ("size-points", &1.0),
            ("paragraph-background", &"rgba(140,143,150,0.4)"),
            ("pixels-above-lines", &22),
            ("pixels-below-lines", &0),
        ],
    );
    // Made last, so that they are the ones that count where they fall.
    beside_view.buffer().create_tag(
        Some("outline-ref"),
        &[("scale", &0.8), ("weight", &400), ("foreground", &"rgba(140,143,150,1)")],
    );
    beside_view.buffer().create_tag(
        Some("outline-verse"),
        &[("scale", &0.68), ("weight", &700), ("foreground", &"rgba(140,143,150,1)")],
    );
    let beside_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&beside_view)
        .build();
    // What is beside a sermon is read at a glance from the page, and how
    // large that wants to be is the reader's to say.
    let beside_size = Rc::new(Cell::new(wstate.beside_size.unwrap_or(BESIDE_SIZE).clamp(BESIDE_SIZE * 0.6, BESIDE_SIZE * 2.6)));
    let beside_css = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("a display"),
        &beside_css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
    );
    let beside_sized = {
        let (size, css) = (beside_size.clone(), beside_css.clone());
        move |by: f64| {
            let to = match by {
                0.0 => BESIDE_SIZE,
                by => (size.get() + by).clamp(BESIDE_SIZE * 0.6, BESIDE_SIZE * 2.6),
            };
            size.set(to);
            css.load_from_string(&format!("textview.oma-beside, .oma-quotes, .oma-analysis {{ font-size: {to:.1}pt; }}"));
        }
    };
    beside_sized(f64::MIN_POSITIVE);
    let beside_bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    beside_bar.set_margin_top(8);
    beside_bar.set_margin_bottom(4);
    beside_bar.set_margin_start(8);
    beside_bar.set_margin_end(8);
    beside_dd.set_margin_top(0);
    beside_dd.set_margin_bottom(0);
    beside_dd.set_margin_start(0);
    beside_dd.set_margin_end(0);
    beside_dd.set_hexpand(true);
    // With few things to set beside, each is a tab; with many, a list.
    let beside_tabs = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    beside_tabs.add_css_class("linked");
    beside_tabs.set_hexpand(true);
    beside_tabs.set_homogeneous(true);
    beside_tabs.set_visible(false);
    beside_bar.append(&beside_tabs);
    beside_bar.append(&beside_dd);
    for (icon, tip, by) in [
        ("zoom-out-symbolic", "Smaller text", -1.0),
        ("zoom-original-symbolic", "The usual size", 0.0),
        ("zoom-in-symbolic", "Larger text", 1.0),
    ] {
        let b = gtk::Button::from_icon_name(icon);
        b.set_tooltip_text(Some(tip));
        b.add_css_class("flat");
        let sized = beside_sized.clone();
        b.connect_clicked(move |_| sized(by));
        beside_bar.append(&b);
    }
    // Reading notes are a list of cards and not a page of text, and take
    // the text's place when they are what is chosen.
    let quotes = crate::quotes::Panel::new();
    let beside_inner = gtk::Stack::new();
    beside_inner.set_vexpand(true);
    beside_inner.add_named(&beside_scroll, Some("text"));
    beside_inner.add_named(&quotes.root, Some("quotes"));
    let analysis = crate::analysis::Panel::new();
    beside_inner.add_named(&analysis.root, Some("analysis"));
    let beside = gtk::Box::new(gtk::Orientation::Vertical, 0);
    beside.append(&beside_bar);
    beside.append(&beside_inner);
    let side_stack = gtk::Stack::new();
    side_stack.add_named(&outline_scroll, Some("outline"));
    side_stack.add_named(&beside, Some("beside"));

    let doc_side = gtk::Box::new(gtk::Orientation::Vertical, 0);
    doc_side.append(&details_bar);
    doc_side.append(&doc_overlay);
    doc_side.append(&word_box);

    let paned = gtk::Paned::builder()
        .orientation(gtk::Orientation::Horizontal)
        .start_child(&side_stack)
        .end_child(&doc_side)
        .resize_start_child(false)
        .shrink_start_child(false)
        .shrink_end_child(false)
        .position(wstate.paned.unwrap_or(300))
        .build();

    // What new documents are started from, here and on the home page.
    let new_menu = gio::Menu::new();
    new_menu.append(Some("New book"), Some("win.new-book"));
    new_menu.append(Some("New outline"), Some("win.new-outline"));
    new_menu.append(Some("New interlinear"), Some("win.new-interlinear"));
    new_menu.append(Some("New sermon or study…"), Some("win.new-teaching"));
    new_menu.append(Some("Diagram this interlinear"), Some("win.make-diagram"));
    let home = crate::home::Home::new(&new_menu);

    let grid = WordGrid::new();
    let stepper = Stepper::new();
    let reader = crate::reader::Reader::new();
    let planner = crate::planner::Planner::new();
    let bible = crate::bibleview::BibleView::new();
    let sermons = crate::sermons::Sermons::new();
    let canvas = Canvas::new();

    let stack = gtk::Stack::new();
    // Each page asks for the width it needs itself, and not for that of
    // the widest page there is: the Sermons page's bar is wider than the
    // window opens at, and the home page is not to be cut off for it.
    stack.set_hhomogeneous(false);
    // The page shown when nothing is open is the home page.
    stack.add_named(&home.root, Some("empty"));
    stack.add_named(&paned, Some("doc"));
    stack.add_named(&grid.root, Some("interlinear"));
    stack.add_named(&stepper.root, Some("stepper"));
    stack.add_named(&canvas.root, Some("diagram"));
    stack.add_named(&reader.root, Some("reader"));
    stack.add_named(&planner.root, Some("plan"));
    stack.add_named(&bible.root, Some("bible"));
    stack.add_named(&sermons.root, Some("sermons"));
    stack.set_visible_child_name("empty");

    // ---- library sidebar ---------------------------------------------------
    let libbox = gtk::ListBox::new();
    libbox.set_selection_mode(gtk::SelectionMode::Single);
    libbox.add_css_class("navigation-sidebar");
    let lib_scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&libbox)
        .build();
    let new_btn = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("New document")
        .menu_model(&new_menu)
        .build();
    let find_btn = gtk::Button::from_icon_name("edit-find-symbolic");
    find_btn.set_tooltip_text(Some("Search every document (Ctrl+F)"));

    let open_btn = gtk::Button::from_icon_name("document-open-symbolic");
    open_btn.set_tooltip_text(Some("Open a document (Ctrl+O)"));
    let sb_header = adw::HeaderBar::new();
    sb_header.set_title_widget(Some(&adw::WindowTitle::new("Library", "")));
    sb_header.set_show_end_title_buttons(false);
    sb_header.pack_end(&new_btn);
    sb_header.pack_start(&open_btn);
    sb_header.pack_start(&find_btn);
    let sidebar = adw::ToolbarView::new();
    sidebar.add_top_bar(&sb_header);
    // The pages that are not documents, above the documents: one to a row,
    // and the one that is showing marked.
    let nav = gtk::Box::new(gtk::Orientation::Vertical, 2);
    nav.set_margin_start(8);
    nav.set_margin_end(8);
    nav.set_margin_top(4);
    nav.set_margin_bottom(8);
    let nav_button = |icon: &str, name: &str, tip: &str| {
        let inside = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        inside.append(&gtk::Image::from_icon_name(icon));
        inside.append(&gtk::Label::new(Some(name)));
        let button = gtk::Button::builder().child(&inside).tooltip_text(tip).build();
        button.add_css_class("flat");
        button.add_css_class("oma-nav");
        nav.append(&button);
        button
    };
    let home_btn = nav_button("go-home-symbolic", "Home", "Home: what there is to do today");
    let plan_btn = nav_button("x-office-calendar-symbolic", "Reading plan", "Today's reading from the plan");
    let read_btn = nav_button("accessories-dictionary-symbolic", "Read", "Read a text where you left off");
    let bible_btn =
        nav_button("user-bookmarks-symbolic", "Bible", "Read the Bible in English where you left off");
    let sermons_btn = nav_button(
        "audio-input-microphone-symbolic",
        "Sermons",
        "Every sermon and study and its day: the year as a table, and as a wheel",
    );
    {
        // Which of them is showing is which page of the stack is.
        let pages = [
            ("empty", home_btn.clone()),
            ("plan", plan_btn.clone()),
            ("reader", read_btn.clone()),
            ("bible", bible_btn.clone()),
            ("sermons", sermons_btn.clone()),
        ];
        let mark = move |stack: &gtk::Stack| {
            let showing = stack.visible_child_name();
            for (page, button) in &pages {
                if showing.as_deref() == Some(*page) {
                    button.add_css_class("on");
                } else {
                    button.remove_css_class("on");
                }
            }
        };
        mark(&stack);
        stack.connect_visible_child_name_notify(mark);
    }
    lib_scroll.set_vexpand(true);
    let side_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    side_box.append(&nav);
    side_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    side_box.append(&lib_scroll);
    sidebar.set_content(Some(&side_box));

    let split = adw::OverlaySplitView::builder()
        .sidebar(&sidebar)
        .min_sidebar_width(180.0)
        .max_sidebar_width(300.0)
        .show_sidebar(wstate.sidebar_open.unwrap_or(true))
        .build();

    // ---- window ------------------------------------------------------------
    let wtitle = adw::WindowTitle::new("Omaverse", "");
    let header = adw::HeaderBar::new();
    // Where you are, said as a trail with its last part bold, in place of a
    // title over a file's path. The title is still kept in `wtitle`, which
    // everything sets, and the trail is made from it.
    let crumb = gtk::Label::new(Some("Omaverse"));
    crumb.add_css_class("oma-crumb");
    crumb.set_ellipsize(gtk::pango::EllipsizeMode::Start);
    let crumb_sub = gtk::Label::new(None);
    crumb_sub.add_css_class("oma-crumb-sub");
    crumb_sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    crumb_sub.set_visible(false);
    let crumbs = gtk::Box::new(gtk::Orientation::Vertical, 0);
    crumbs.set_valign(gtk::Align::Center);
    crumbs.append(&crumb);
    crumbs.append(&crumb_sub);
    header.set_title_widget(Some(&crumbs));
    let mut undo_buttons = Vec::new();
    let sb_toggle = gtk::ToggleButton::builder()
        .icon_name("sidebar-show-symbolic")
        .tooltip_text("Toggle outline library (Ctrl+\\)")
        .active(split.shows_sidebar())
        .build();
    header.pack_start(&sb_toggle);
    // Undo and redo where they can be seen: the keys are easy to forget,
    // and are not the same keys on every machine.
    for (icon, action, tip) in [
        ("edit-undo-symbolic", "win.undo", "Undo (Ctrl+Z)"),
        ("edit-redo-symbolic", "win.redo", "Redo (Ctrl+Shift+Z)"),
    ] {
        let button = gtk::Button::from_icon_name(icon);
        button.set_action_name(Some(action));
        button.set_tooltip_text(Some(tip));
        button.set_focus_on_click(false);
        header.pack_start(&button);
        undo_buttons.push(button);
    }
    // Making a diagram is about the sheet you are looking at, so it belongs
    // here rather than only in the sidebar's "new document" menu.
    let to_diagram = gtk::Button::with_label("Diagram this");
    to_diagram.add_css_class("oma-secondary");
    to_diagram.set_tooltip_text(Some("Start a diagram from this interlinear"));
    to_diagram.set_visible(false);
    header.pack_end(&to_diagram);

    // Under the header while an interlinear is open: the sheet or a word at
    // a time, the rows under each word, and how much of it is done.
    let rows_btn = gtk::Button::with_label("Add a row…");
    rows_btn.add_css_class("oma-plain");
    rows_btn.set_tooltip_text(Some("Choose what is written under each word, and name rows of your own"));
    let sheet_btn = gtk::ToggleButton::with_label("Sheet");
    sheet_btn.set_tooltip_text(Some("The whole passage, every word with what is written under it"));
    sheet_btn.set_active(true);
    let mut row_toggles: Vec<(&'static str, gtk::ToggleButton)> = Vec::new();
    let rows_group = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    rows_group.add_css_class("linked");
    for (name, label) in [("gloss", "Gloss"), ("parse", "Parsing"), ("lemma", "Dictionary form"), ("note", "Note")] {
        let toggle = gtk::ToggleButton::with_label(label);
        toggle.set_tooltip_text(Some(&format!("Show or hide the {} under each word", label.to_lowercase())));
        rows_group.append(&toggle);
        row_toggles.push((name, toggle));
    }
    let sheet_done = gtk::Label::new(None);
    sheet_done.add_css_class("oma-figures");
    sheet_done.add_css_class("oma-sub");
    sheet_done.set_tooltip_text(Some("A word is done when it has a gloss and a parsing"));
    let sheet_meter = gtk::ProgressBar::new();
    sheet_meter.add_css_class("oma-meter");
    sheet_meter.add_css_class("cyan");
    sheet_meter.set_valign(gtk::Align::Center);
    sheet_meter.set_size_request(44, -1);

    let step_btn = gtk::ToggleButton::with_label("Word by word");
    step_btn.set_tooltip_text(Some(
        "Work through the passage one word at a time, choosing each parsing",
    ));
    step_btn.set_visible(false);
    let ways = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    ways.add_css_class("linked");
    ways.append(&sheet_btn);
    ways.append(&step_btn);
    let work_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    work_bar.add_css_class("oma-bar");
    work_bar.append(&ways);
    work_bar.append(&rows_group);
    work_bar.append(&rows_btn);
    // The count over its bar, so the two take the room of one.
    let done_box = gtk::Box::new(gtk::Orientation::Vertical, 3);
    done_box.set_valign(gtk::Align::Center);
    done_box.set_hexpand(true);
    done_box.set_halign(gtk::Align::End);
    done_box.append(&sheet_done);
    done_box.append(&sheet_meter);
    work_bar.append(&done_box);
    work_bar.set_visible(false);
    let work_scroll = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).child(&work_bar).build();
    work_bar.bind_property("visible", &work_scroll, "visible").sync_create().build();

    let to_sheet = gtk::Button::with_label("Sheet");
    to_sheet.set_tooltip_text(Some("Open the interlinear this diagram came from"));
    to_sheet.set_visible(false);
    header.pack_end(&to_sheet);

    let beside_btn = gtk::ToggleButton::with_label("Beside");
    beside_btn.set_tooltip_text(Some("Show the passage beside the sermon"));
    beside_btn.set_active(wstate.beside_open.unwrap_or(true));
    beside_btn.set_visible(false);
    write_tools.append(&beside_btn);

    // Light, for a bright room or a projector, whatever the desktop wears.
    let light_btn = gtk::ToggleButton::new();
    light_btn.set_icon_name("weather-clear-symbolic");
    light_btn.set_tooltip_text(Some("Light"));
    light_btn.set_active(LIGHT.load(std::sync::atomic::Ordering::Relaxed));

    // An outline's sections, all closed at once or all opened.
    let fold_btn = gtk::Button::with_label("Collapse all");
    fold_btn.add_css_class("oma-secondary");
    fold_btn.set_tooltip_text(Some("Collapse every section, or open them all (Ctrl+Alt+T)"));
    fold_btn.set_visible(false);
    header.pack_end(&fold_btn);

    let related_btn = gtk::Button::with_label("Related");
    related_btn.set_tooltip_text(Some("What else covers this passage (Ctrl+R)"));
    related_btn.set_visible(false);
    header.pack_end(&related_btn);

    let doc_menu = gio::Menu::new();
    doc_menu.append(Some("Work on this passage…"), Some("win.work-on-passage"));
    doc_menu.append(Some("Library folder…"), Some("win.choose-library"));
    doc_menu.append(Some("Print…"), Some("win.print"));
    doc_menu.append(Some("Export as PDF…"), Some("win.export-pdf"));
    doc_menu.append(Some("Export as Word (.docx)…"), Some("win.export-docx"));
    doc_menu.append(Some("Export as RTF…"), Some("win.export-rtf"));
    doc_menu.append(Some("Import reading notes (CSV)…"), Some("win.import-notes"));
    doc_menu.append(Some("Analyse the sermon with Claude"), Some("win.analyse"));
    doc_menu.append(Some("Claude settings…"), Some("win.claude-settings"));
    doc_menu.append(Some("Rename…"), Some("win.rename-open"));
    // How wide a sermon is written.
    let width_menu = gio::Menu::new();
    for (name, label, _) in WRITE_COLUMNS {
        width_menu.append(Some(label), Some(&format!("win.write-width::{name}")));
    }
    doc_menu.append_submenu(Some("Sermon width"), &width_menu);
    let face_menu = gio::Menu::new();
    face_menu.append(Some("Serif"), Some("win.write-face::serif"));
    face_menu.append(Some("Mono"), Some("win.write-face::mono"));
    doc_menu.append_submenu(Some("Sermon typeface"), &face_menu);
    doc_menu.append(Some("Check grammar"), Some("win.grammar"));
    doc_menu.append(Some("Move to Trash…"), Some("win.trash-open"));
    let doc_btn = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("This document")
        .menu_model(&doc_menu)
        .build();
    header.pack_end(&doc_btn);
    header.pack_end(&light_btn);

    let shell = adw::ToolbarView::new();
    shell.add_top_bar(&header);
    shell.add_top_bar(&work_scroll);
    shell.set_content(Some(&stack));
    split.set_content(Some(&shell));

    // Removing a word takes its annotations with it, so the removal is
    // announced with a way back.
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&split));

    let window = adw::ApplicationWindow::builder()
        .application(gapp)
        .title("Omaverse")
        .default_width(wstate.width.unwrap_or(1180))
        .default_height(wstate.height.unwrap_or(760))
        .content(&toasts)
        .build();

    let app = Rc::new(App {
        cfg: RefCell::new(cfg),
        doc,
        path: RefCell::new(None),
        dstate: RefCell::new(DocState::default()),
        selected: RefCell::new(None),
        dirty_doc: Cell::new(false),
        dirty_style: Cell::new(false),
        dirty_cursor: Cell::new(false),
        dirty_state: Cell::new(false),
        fold_pending: Cell::new(false),
        pending_toggles: RefCell::new(Vec::new()),
        loading: Cell::new(false),
        window: window.clone(),
        wtitle,
        split: split.clone(),
        paned,
        stack,
        root_store,
        tree,
        selection: selection.clone(),
        list: list.clone(),
        view: view.clone(),
        buffer: buffer.clone(),
        libbox: libbox.clone(),
        toasts: toasts.clone(),
        to_diagram: to_diagram.clone(),
        related_btn: related_btn.clone(),
        details_bar: details_bar.clone(),
        details_pills,
        write_eyebrow,
        write_title,
        write_tools: write_tools.clone(),
        write_serif: Cell::new(wstate.write_face.as_deref() != Some("mono")),
        beside_tabs,
        word_pct,
        to_sheet: to_sheet.clone(),
        rows_btn: rows_btn.clone(),
        step_btn: step_btn.clone(),
        work_bar: work_bar.clone(),
        sheet_btn: sheet_btn.clone(),
        row_toggles: row_toggles.clone(),
        sheet_done,
        sheet_meter,
        last_paper: Cell::new(0),
        menu_target: RefCell::new(None),
        last_removal: RefCell::new(None),
        lib_paths: RefCell::new(Vec::new()),
        lib_passages: RefCell::new(Vec::new()),
        lib_heads: RefCell::new(Vec::new()),
        lib_under: RefCell::new(Vec::new()),
        lib_arrows: RefCell::new(Vec::new()),
        lib_closed: RefCell::new(wstate.library_closed.iter().cloned().collect()),
        recent: RefCell::new(wstate.recent.clone()),
        folds: RefCell::new(Vec::new()),
        clipboard: RefCell::new(None),
        disk_stamp: RefCell::new(None),
        conflict: Cell::new(false),
        conflict_asked: Cell::new(false),
        note_open: Cell::new(false),
        gutter: RefCell::new(None),
        section_words: RefCell::new(Vec::new()),
        doc_overlay: doc_overlay.clone(),
        grid,
        stepper,
        writing: Cell::new(false),
        history: RefCell::new(None),
        history_dirty: Cell::new(false),
        fitting: Rc::new(Cell::new(false)),
        write_size: Cell::new(wstate.write_size.unwrap_or(WRITE_SIZE)),
        write_column: Cell::new(
            WRITE_COLUMNS
                .iter()
                .find(|(name, _, _)| wstate.write_width.as_deref() == Some(*name))
                .map_or(WRITE_COLUMNS[0].2, |(_, _, wide)| *wide),
        ),
        write_css: gtk::CssProvider::new(),
        word_count: word_count.clone(),
        word_bar: word_bar.clone(),
        word_box: word_box.clone(),
        word_goal: Cell::new(None),
        doc_scroll: doc_scroll.clone(),
        side_stack: side_stack.clone(),
        beside_btn: beside_btn.clone(),
        fold_btn: fold_btn.clone(),
        beside_dd: beside_dd.clone(),
        beside_view: beside_view.clone(),
        beside_sources: RefCell::new(Vec::new()),
        beside_choice: RefCell::new(wstate.beside_choice.clone().unwrap_or_default()),
        beside_setting: Cell::new(false),
        beside_size: beside_size.clone(),
        beside_inner: beside_inner.clone(),
        quotes,
        analysis,
        analysing: RefCell::new(None),
        keyed: Cell::new(None),
        talking: RefCell::new(None),
        analysis_of: RefCell::new(None),
        home,
        fetching: Cell::new(false),
        fetch_queue: RefCell::new(Vec::new()),
        fetch_quiet: Cell::new(false),
        bible_fetching: Cell::new(false),
        reader,
        planner,
        bible,
        sermons,
        sheet: RefCell::new(None),
        sheet_history: RefCell::new(Default::default()),
        canvas,
        speller: crate::spell::Speller::new(),
        grammar: crate::grammar::Checker::new(),
        grammar_on: Cell::new(wstate.grammar.unwrap_or(true)),
    });

    // These closures hold a strong Rc to App, which owns the widgets. The cycle
    // is never collected, but App lives for the whole process.
    {
        let a = app.clone();
        factory.connect_setup(move |_, item| a.setup_row(item));
    }
    {
        let a = app.clone();
        factory.connect_bind(move |_, item| a.bind_row(item));
    }
    {
        let a = app.clone();
        selection.connect_selected_notify(move |_| a.on_outline_selected());
    }
    {
        let a = app.clone();
        app.grid.connect_activated(move |id| a.edit_word(&id));
    }
    {
        let a = app.clone();
        app.grid.connect_delete(move |id| a.remove_word(&id));
    }
    {
        // What is typed or chosen a word at a time goes straight into the
        // sheet, so it is saved with everything else and nothing waits on a
        // button.
        let a = app.clone();
        app.stepper.connect_changed(move |id, field, value| {
            a.sheet_checkpoint(Some(&format!("{id} {field}")));
            if let Some(word) = a.sheet.borrow_mut().as_mut().and_then(|s| s.word_mut(id)) {
                word.set_field(field, value);
            }
            a.dirty_doc.set(true);
        });
    }
    {
        let a = app.clone();
        step_btn.connect_toggled(move |b| {
            a.sheet_btn.set_active(!b.is_active());
            let Some(sheet) = a.sheet.borrow().clone() else { return };
            if b.is_active() {
                // Begin at the word the keyboard was on, or failing that
                // where the work left off.
                let at = a
                    .grid
                    .focused()
                    .or_else(|| crate::stepper::first_unfinished(&sheet.words, 0))
                    .unwrap_or(0);
                a.stepper.show(&sheet, at);
                a.stack.set_visible_child_name("stepper");
            } else {
                a.grid.show(&sheet);
                a.stack.set_visible_child_name("interlinear");
                let at = a.stepper.current();
                let a = a.clone();
                glib::idle_add_local_once(move || a.grid.focus_word(at));
            }
        });
    }
    {
        // "Sheet" is the other of the two, and stays down while it is.
        let a = app.clone();
        sheet_btn.connect_clicked(move |b| {
            if a.step_btn.is_active() {
                a.step_btn.set_active(false);
            } else {
                b.set_active(true);
            }
        });
        for (name, toggle) in &row_toggles {
            let (a, name) = (app.clone(), *name);
            toggle.connect_toggled(move |toggle| a.show_row(name, toggle.is_active()));
        }
    }
    {
        let a = app.clone();
        app.canvas.connect_changed(move || a.dirty_doc.set(true));
    }
    {
        let a = app.clone();
        app.canvas.connect_resync(move |name| a.resync_diagram(&name));
    }
    {
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(&app.window),
            &app.write_css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        app.set_write_size(app.write_size.get());
        // The column is kept in the middle of whatever room there is.
        let a = app.clone();
        app.doc_scroll.hadjustment().connect_page_size_notify(move |_| a.fit_column());
        let a = app.clone();
        let themed = themed.clone();
        light_btn.connect_toggled(move |button| {
            LIGHT.store(button.is_active(), std::sync::atomic::Ordering::Relaxed);
            apply_theme(&themed);
            a.save_window_state();
            a.queue_gutter();
        });
        let a = app.clone();
        app.beside_btn.connect_toggled(move |_| {
            a.show_beside();
            a.save_window_state();
        });
        let a = app.clone();
        app.beside_dd.connect_selected_notify(move |dd| {
            if a.beside_setting.get() {
                return;
            }
            let chosen = a.beside_sources.borrow().get(dd.selected() as usize).map(|(label, _)| label.clone());
            if let Some(chosen) = chosen {
                *a.beside_choice.borrow_mut() = chosen;
                a.show_beside();
                a.save_window_state();
            }
        });
    }
    {
        let a = app.clone();
        buffer.connect_changed(move |_| {
            // Any change at all, the program's own included: the history
            // looks at what the document has become, not at who changed it.
            a.history_dirty.set(true);
            if !a.loading.get() {
                a.dirty_doc.set(true);
                a.dirty_style.set(true);
            }
        });
    }
    {
        // Keep the outline highlight on whatever section the cursor is in.
        let a = app.clone();
        buffer.connect_cursor_position_notify(move |_| {
            if !a.loading.get() {
                a.dirty_cursor.set(true);
                a.dirty_style.set(true);
            }
        });
    }
    {
        let a = app.clone();
        doc_scroll.vadjustment().connect_value_changed(move |_| {
            a.dirty_style.set(true);
            a.queue_gutter();
        });
    }
    {
        // The page growing or shrinking moves every title below the change.
        let a = app.clone();
        doc_scroll.vadjustment().connect_changed(move |_| {
            if let Some(area) = a.gutter.borrow().as_ref() {
                area.queue_draw();
            }
        });
    }
    {
        let library = app.cfg.borrow().outline_dir.clone();
        app.reader.set_library(&library);
        app.planner.set_library(&library);
        app.bible.set_library(&library);
        app.sermons.set_library(&library);
        let a = app.clone();
        sermons_btn.connect_clicked(move |_| a.show_sermons());
        let a = app.clone();
        app.sermons.connect_ask(move |ask| match ask {
            crate::sermons::Ask::Details(dir) => a.sermon_details(&dir),
            crate::sermons::Ask::Open(dir) => a.create_piece(&dir, Piece::Sermon),
            crate::sermons::Ask::New => a.new_teaching(),
            crate::sermons::Ask::Adopt(entry) => a.adopt(&entry),
        });
        let a = app.clone();
        home_btn.connect_clicked(move |_| a.show_home());
        // However the window comes to have nothing open, the home page is
        // set out afresh -- once it is clear that it is staying there.
        let a = app.clone();
        app.stack.connect_visible_child_name_notify(move |stack| {
            if stack.visible_child_name().as_deref() != Some("empty") {
                return;
            }
            let a = a.clone();
            glib::idle_add_local_once(move || {
                if a.stack.visible_child_name().as_deref() == Some("empty") {
                    a.fill_home();
                }
            });
        });
        // The trail in the header, and undo and redo only where there is a
        // document to undo in.
        let a = app.clone();
        let trail = Rc::new(move || {
            let page = a.stack.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
            let document = !matches!(page.as_str(), "empty" | "reader" | "plan" | "sermons" | "bible");
            for button in &undo_buttons {
                button.set_visible(document);
            }
            a.sync_work_bar();
            let parts = a.trail(&page);
            let escape = |s: &str| glib::markup_escape_text(s).to_string();
            let (last, before) = parts.split_last().map(|(l, b)| (l.clone(), b.to_vec())).unwrap_or_default();
            let mut markup: String = before.iter().map(|p| format!("{}  ›  ", escape(p))).collect();
            markup.push_str(&format!("<b>{}</b>", escape(&last)));
            crumb.set_markup(&markup);
            crumb.set_tooltip_text(Some(&parts.join(" › ")));
            // A file's path is not said, and nor is the page's name twice.
            let sub = a.wtitle.subtitle().to_string();
            let path = a.path.borrow().as_ref().map(|p| a.pretty(p)).unwrap_or_default();
            let said = !sub.is_empty() && sub != path && sub != "Reading" && sub != "Bible";
            crumb_sub.set_text(&sub);
            crumb_sub.set_visible(said);
            if a.wtitle.has_css_class("oma-error") {
                crumb_sub.add_css_class("oma-error");
            } else {
                crumb_sub.remove_css_class("oma-error");
            }
        });
        {
            let trail = trail.clone();
            app.wtitle.connect_title_notify(move |_| trail());
        }
        {
            let trail = trail.clone();
            app.wtitle.connect_subtitle_notify(move |_| trail());
        }
        {
            let trail = trail.clone();
            app.wtitle.connect_css_classes_notify(move |_| trail());
        }
        {
            let trail = trail.clone();
            app.window.connect_title_notify(move |_| trail());
        }
        {
            let trail = trail.clone();
            app.stack.connect_visible_child_name_notify(move |_| trail());
        }
        trail();
        let a = app.clone();
        app.home.connect_ask(move |ask| {
            use crate::home::Ask;
            match ask {
                Ask::Open(path) => a.open(&path),
                Ask::Reading(passage) => {
                    if let Some(corpus) = a.planner.corpus() {
                        a.reader.open_passage(corpus, &passage);
                        a.tell_reader_its_place(&passage);
                        a.show_reading(false);
                    }
                }
                Ask::Plan => a.show_reading(true),
                Ask::English(track) => {
                    a.show_bible();
                    a.bible.open_track(track);
                    let title = a.bible.title();
                    a.wtitle.set_title(&title);
                }
                Ask::Bible => a.show_bible(),
                Ask::EnglishPlan => {
                    a.show_bible();
                    a.bible.choose_plan();
                }
                Ask::Sermons => a.show_sermons(),
                Ask::Search => a.show_search(),
            }
        });
        let a = app.clone();
        plan_btn.connect_clicked(move |_| a.show_reading(true));
        let a = app.clone();
        read_btn.connect_clicked(move |_| {
            a.reader.resume();
            a.show_reading(false);
        });
        let a = app.clone();
        app.reader.connect_moved(move || {
            if a.stack.visible_child_name().as_deref() == Some("reader") {
                let title = a.reader.title();
                a.wtitle.set_title(&title);
                a.window.set_title(Some(&format!("{title} — Omaverse")));
            }
        });
        let a = app.clone();
        app.reader.connect_done(move |passage| {
            a.planner.mark_read(&passage);
            a.show_reading(true);
        });
        let a = app.clone();
        app.reader.connect_back(move || a.show_reading(true));
        let a = app.clone();
        app.planner.connect_open(move |corpus, passage| {
            a.reader.open_passage(corpus, &passage);
            a.tell_reader_its_place(&passage);
            a.show_reading(false);
        });
        let a = app.clone();
        app.reader.connect_fetch(move |corpus| a.fetch_corpus(corpus));
        let a = app.clone();
        app.planner.connect_fetch(move |corpus| a.fetch_corpus(corpus));
        let a = app.clone();
        bible_btn.connect_clicked(move |_| a.show_bible());
        let a = app.clone();
        app.bible.connect_moved(move || {
            if a.stack.visible_child_name().as_deref() == Some("bible") {
                let title = a.bible.title();
                a.wtitle.set_title(&title);
                a.window.set_title(Some(&format!("{title} — Omaverse")));
            }
        });
        let a = app.clone();
        app.bible.connect_fetch(move |what| a.fetch_bible(what));
    }
    {
        let a = app.clone();
        libbox.connect_row_activated(move |_, row| a.on_library_activated(row));
    }
    {
        // A menu on the entry itself, so a document can be dealt with without
        // opening it first.
        let a = app.clone();
        let menu = gio::Menu::new();
        menu.append(Some("Rename…"), Some("win.rename-listed"));
        menu.append(Some("Move to Trash…"), Some("win.trash-listed"));
        let popover = gtk::PopoverMenu::from_model(Some(&menu));
        popover.set_parent(&libbox);
        popover.set_has_arrow(false);
        popover.set_halign(gtk::Align::Start);

        // A passage has a menu of its own: it is a folder of documents, not
        // a document, and what can be done to it is not the same.
        let passage_menu = gio::Menu::new();
        passage_menu.append(Some("Details…"), Some("win.details-passage"));
        passage_menu.append(Some("Move to Trash…"), Some("win.trash-passage"));
        let passage_popover = gtk::PopoverMenu::from_model(Some(&passage_menu));
        passage_popover.set_parent(&libbox);
        passage_popover.set_has_arrow(false);
        passage_popover.set_halign(gtk::Align::Start);

        let right_click = gtk::GestureClick::new();
        right_click.set_button(gdk::BUTTON_SECONDARY);
        let box_for_menu = libbox.clone();
        right_click.connect_pressed(move |_, _, x, y| {
            let Some(row) = box_for_menu.row_at_y(y as i32) else { return };
            let at = gdk::Rectangle::new(x as i32, y as i32, 1, 1);
            let passage = a
                .lib_passages
                .borrow()
                .iter()
                .find(|(index, _)| *index == row.index())
                .map(|(_, dir)| dir.clone());
            if let Some(dir) = passage {
                *a.menu_target.borrow_mut() = Some(dir);
                passage_popover.set_pointing_to(Some(&at));
                passage_popover.popup();
                return;
            }
            let Some(path) = a.path_for_row(&row) else { return };
            *a.menu_target.borrow_mut() = Some(path);
            popover.set_pointing_to(Some(&at));
            popover.popup();
        });
        libbox.add_controller(right_click);
    }
    {
        let a = app.clone();
        open_btn.connect_clicked(move |_| a.open_dialog());
    }
    {
        let s = split.clone();
        sb_toggle.connect_toggled(move |b| s.set_show_sidebar(b.is_active()));
    }
    {
        let b = sb_toggle.clone();
        split.connect_show_sidebar_notify(move |s| b.set_active(s.shows_sidebar()));
    }

    // ---- keys in the outline pane -----------------------------------------
    {
        let a = app.clone();
        let kc = gtk::EventControllerKey::new();
        kc.connect_key_pressed(move |_, key, _, state| {
            // Command stands for Ctrl on a Mac.
            let ctrl = state
                .intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK);
            let alt = state.contains(gdk::ModifierType::ALT_MASK);
            let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
            let enter = key == gdk::Key::Return || key == gdk::Key::KP_Enter;

            let cmd = if enter && !ctrl {
                Cmd::NewSiblingBelow
            } else if enter || key == gdk::Key::F2 {
                a.focus_document();
                return glib::Propagation::Stop;
            } else if key == gdk::Key::ISO_Left_Tab || (key == gdk::Key::Tab && shift) {
                Cmd::Outdent
            } else if key == gdk::Key::Tab {
                Cmd::Indent
            } else if key == gdk::Key::Up && alt {
                Cmd::MoveUp
            } else if key == gdk::Key::Down && alt {
                Cmd::MoveDown
            } else if key == gdk::Key::Left {
                a.collapse_or_parent();
                return glib::Propagation::Stop;
            } else if key == gdk::Key::Right {
                a.expand_or_child();
                return glib::Propagation::Stop;
            } else if key == gdk::Key::Delete {
                Cmd::Delete
            } else if ctrl && (key == gdk::Key::z || key == gdk::Key::Z) {
                if shift {
                    a.redo();
                } else {
                    a.undo();
                }
                return glib::Propagation::Stop;
            } else if ctrl && (key == gdk::Key::m || key == gdk::Key::M) {
                Cmd::MergeIntoPrevious
            } else if ctrl && (key == gdk::Key::x || key == gdk::Key::X) {
                Cmd::Cut
            } else if ctrl && (key == gdk::Key::v || key == gdk::Key::V) {
                match a.clipboard.borrow_mut().take() {
                    Some(n) => Cmd::Paste(n),
                    None => return glib::Propagation::Stop,
                }
            } else {
                return glib::Propagation::Proceed;
            };
            a.apply_cmd(cmd);
            glib::Propagation::Stop
        });
        kc.set_propagation_phase(gtk::PropagationPhase::Capture);
        outline_scroll.add_controller(kc);
    }
    {
        let a = app.clone();
        let v = view.clone();
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, x, y| {
            let (bx, by) =
                v.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
            let Some(iter) = v.iter_at_location(bx, by) else { return };
            if let Some(id) = a.note_at(&iter) {
                a.open_note(&id);
            }
        });
        view.add_controller(click);
    }
    {
        // Right-click offers corrections for the word under the pointer.
        let a = app.clone();
        let v = view.clone();
        let menu = gtk::GestureClick::new();
        menu.set_button(gdk::BUTTON_SECONDARY);
        // Before the text view has the click, which it would answer with its
        // own menu of cut and paste and so leave this one unseen. A word
        // marked as misspelled is answered here, with what it might have
        // been meant for; anywhere else the view's own menu comes up as ever.
        menu.set_propagation_phase(gtk::PropagationPhase::Capture);
        menu.connect_pressed(move |gesture, _, x, y| {
            let (bx, by) =
                v.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
            let Some(iter) = v.iter_at_location(bx, by) else { return };
            let marked = |name: &str| a.buffer.tag_table().lookup(name).is_some_and(|tag| iter.has_tag(&tag));
            if !marked("misspelled") && !marked("grammar") {
                return;
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            a.buffer.place_cursor(&iter);
            a.show_remark();
        });
        view.add_controller(menu);
    }
    // Ctrl+Enter and Escape move between the document and the outline.
    {
        let a = app.clone();
        let kc = gtk::EventControllerKey::new();
        kc.connect_key_pressed(move |_, key, _, state| {
            // A note popover is a child of the text view, so these capture-phase
            // handlers would otherwise swallow its keys before it sees them.
            if a.note_open.get() {
                return glib::Propagation::Proceed;
            }
            // A sermon has its own keys, and none of an outline's.
            if a.writing.get() {
                return a.writer_key(key, state);
            }
            let enter = key == gdk::Key::Return || key == gdk::Key::KP_Enter;
            // Command stands for Ctrl on a Mac.
            let ctrl = state
                .intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK);
            let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
            let alt = state.contains(gdk::ModifierType::ALT_MASK);
            // The keys a Notion toggle list answers to. Ctrl+Enter opens and
            // closes the toggle the cursor is in; splitting a section at the
            // cursor, which used to live there, moves to Ctrl+Shift+Enter.
            // Alt+Enter is not available: omarchy binds it.
            if enter && ctrl && shift {
                a.split_at_cursor();
                return glib::Propagation::Stop;
            }
            if enter && ctrl {
                a.toggle_at_cursor();
                return glib::Propagation::Stop;
            }
            if ctrl && alt && (key == gdk::Key::t || key == gdk::Key::T) {
                a.toggle_all();
                return glib::Propagation::Stop;
            }
            // Ctrl+Shift+7 turns the line into a toggle, as it does in Notion.
            // With Shift held the key arrives as whatever sits above the 7.
            if ctrl && shift && (key == gdk::Key::_7 || key == gdk::Key::ampersand) {
                a.line_to_toggle(false);
                return glib::Propagation::Stop;
            }
            let plain = !ctrl && !alt && !shift;
            if plain && enter && a.enter_in_toggle() {
                return glib::Propagation::Stop;
            }
            if plain && key == gdk::Key::BackSpace && a.backspace_in_toggle() {
                return glib::Propagation::Stop;
            }
            // `> ` at the start of a line starts a toggle.
            if plain && key == gdk::Key::space && a.line_to_toggle(true) {
                return glib::Propagation::Stop;
            }
            if key == gdk::Key::Escape {
                a.focus_outline();
                return glib::Propagation::Stop;
            }
            // Undo and redo are handled here rather than left to accelerators:
            // <Primary><Shift>z never matched, while the same two-modifier
            // combination reaches this controller reliably.
            if ctrl && (key == gdk::Key::z || key == gdk::Key::Z) {
                if shift {
                    a.redo();
                } else {
                    a.undo();
                }
                return glib::Propagation::Stop;
            }
            if key == gdk::Key::F7 {
                a.show_spelling();
                return glib::Propagation::Stop;
            }
            // Annotate the selection, or reopen the note the cursor sits in.
            if ctrl && shift && (key == gdk::Key::a || key == gdk::Key::A) {
                a.annotate_selection();
                return glib::Propagation::Stop;
            }
            // Restructuring works here too. Requiring a trip to the outline pane
            // for it meant these keys silently did nothing in the place the work
            // actually happens.
            let cmd = if key == gdk::Key::ISO_Left_Tab || (key == gdk::Key::Tab && shift) {
                Cmd::Outdent
            } else if key == gdk::Key::Tab {
                Cmd::Indent
            } else if key == gdk::Key::Up && alt {
                Cmd::MoveUp
            } else if key == gdk::Key::Down && alt {
                Cmd::MoveDown
            } else {
                return glib::Propagation::Proceed;
            };
            a.apply_cmd_in_document(cmd);
            glib::Propagation::Stop
        });
        kc.set_propagation_phase(gtk::PropagationPhase::Capture);
        doc_scroll.add_controller(kc);
    }

    // Caught here rather than left to an accelerator. Accelerators for this
    // have not proved reliable, and this works whichever view is showing.
    {
        let a = app.clone();
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, state| {
            if !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK) {
                return glib::Propagation::Proceed;
            }
            // While a page is being written on its keys come first: Ctrl+I
            // is italic there, not a new interlinear.
            if a.view.has_focus() && !a.note_open.get() {
                let taken = if a.writing.get() {
                    a.writer_key(key, state) == glib::Propagation::Stop
                } else {
                    a.emphasis_key(key, state)
                };
                if taken {
                    return glib::Propagation::Stop;
                }
            }
            match key {
                gdk::Key::i | gdk::Key::I => {
                    a.new_interlinear(None);
                    glib::Propagation::Stop
                }
                gdk::Key::p | gdk::Key::P => {
                    // Ctrl+P prints; with Shift it writes a PDF instead.
                    a.export_pdf(!state.contains(gdk::ModifierType::SHIFT_MASK));
                    glib::Propagation::Stop
                }
                // Undo belongs here, at the window, rather than on the text
                // view and the outline where it used to live: the diagram
                // canvas is neither of those, and the keys should mean the same
                // thing whichever view is showing.
                gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add
                    if a.canvas.is_open() =>
                {
                    a.canvas.zoom_by(Canvas::ZOOM_STEP);
                    glib::Propagation::Stop
                }
                gdk::Key::minus | gdk::Key::KP_Subtract if a.canvas.is_open() => {
                    a.canvas.zoom_by(1.0 / Canvas::ZOOM_STEP);
                    glib::Propagation::Stop
                }
                gdk::Key::_0 | gdk::Key::KP_0 if a.canvas.is_open() => {
                    a.canvas.zoom_actual();
                    glib::Propagation::Stop
                }
                gdk::Key::_9 | gdk::Key::KP_9 if a.canvas.is_open() => {
                    a.canvas.zoom_fit();
                    glib::Propagation::Stop
                }
                // On the Bible page it is the Bible that is searched; the
                // Library's search is still at its button.
                gdk::Key::f | gdk::Key::F if a.stack.visible_child_name().as_deref() == Some("bible") => {
                    a.bible.focus_search();
                    glib::Propagation::Stop
                }
                gdk::Key::f | gdk::Key::F => {
                    a.show_search();
                    glib::Propagation::Stop
                }
                gdk::Key::r | gdk::Key::R => {
                    let anchor = a.related_btn.clone();
                    a.show_related(anchor.upcast_ref::<gtk::Widget>());
                    glib::Propagation::Stop
                }
                gdk::Key::z | gdk::Key::Z => {
                    if state.contains(gdk::ModifierType::SHIFT_MASK) {
                        a.redo();
                    } else {
                        a.undo();
                    }
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            }
        });
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        window.add_controller(keys);
    }

    // ---- actions -----------------------------------------------------------
    add_action(&window, "save", {
        let a = app.clone();
        move || {
            a.save_doc();
            a.dirty_doc.set(false);
        }
    });
    add_action(&window, "toggle-sidebar", {
        let s = split.clone();
        move || s.set_show_sidebar(!s.shows_sidebar())
    });
    add_action(&window, "new-outline", {
        let a = app.clone();
        move || a.new_outline()
    });
    add_action(&window, "new-interlinear", {
        let a = app.clone();
        move || a.new_interlinear(None)
    });
    add_action(&window, "new-book", {
        let a = app.clone();
        move || a.new_book()
    });
    add_action(&window, "new-teaching", {
        let a = app.clone();
        move || a.new_teaching()
    });
    add_action(&window, "work-on-passage", {
        let a = app.clone();
        move || a.work_on_passage()
    });
    // What the + beside a passage in the Library offers. Each carries the
    // passage's folder, since the menu belongs to a row and not to whatever
    // happens to be open.
    add_path_action(&window, "passage-sheet", {
        let a = app.clone();
        move |dir| a.new_interlinear(Some(dir))
    });
    add_path_action(&window, "passage-notes", {
        let a = app.clone();
        move |dir| a.create_piece(&dir, Piece::Notes)
    });
    add_path_action(&window, "passage-sermon", {
        let a = app.clone();
        move |dir| a.create_piece(&dir, Piece::Sermon)
    });
    {
        let a = app.clone();
        details_edit.connect_clicked(move |_| {
            let dir = a.path.borrow().as_deref().and_then(passage::folder_of);
            if let Some(dir) = dir {
                a.sermon_details(&dir);
            }
        });
    }
    {
        // The width of a sermon's column, one of three, and remembered.
        let now = WRITE_COLUMNS
            .iter()
            .find(|(_, _, wide)| *wide == app.write_column.get())
            .map_or(WRITE_COLUMNS[0].0, |(name, _, _)| *name);
        let action =
            gio::SimpleAction::new_stateful("write-width", Some(glib::VariantTy::STRING), &now.to_variant());
        let a = app.clone();
        action.connect_activate(move |action, chosen| {
            let Some(name) = chosen.and_then(|v| v.str()) else { return };
            let Some((_, _, wide)) = WRITE_COLUMNS.iter().find(|(n, _, _)| *n == name) else { return };
            action.set_state(&name.to_variant());
            a.write_column.set(*wide);
            a.fit_column();
            a.save_window_state();
        });
        window.add_action(&action);
    }
    {
        // The face a sermon is written in, and remembered.
        let now = if app.write_serif.get() { "serif" } else { "mono" };
        let action =
            gio::SimpleAction::new_stateful("write-face", Some(glib::VariantTy::STRING), &now.to_variant());
        let a = app.clone();
        action.connect_activate(move |action, chosen| {
            let Some(name) = chosen.and_then(|v| v.str()) else { return };
            action.set_state(&name.to_variant());
            a.write_serif.set(name != "mono");
            a.set_write_size(a.write_size.get());
            a.dirty_style.set(true);
            a.save_window_state();
        });
        window.add_action(&action);
    }
    add_action(&window, "write-smaller", {
        let a = app.clone();
        move || a.set_write_size(a.write_size.get() / 1.1)
    });
    add_action(&window, "write-larger", {
        let a = app.clone();
        move || a.set_write_size(a.write_size.get() * 1.1)
    });
    {
        // Grammar marked in a sermon, or not, and remembered.
        let action = gio::SimpleAction::new_stateful("grammar", None, &app.grammar_on.get().to_variant());
        let a = app.clone();
        action.connect_activate(move |action, _| {
            let on = !a.grammar_on.get();
            a.grammar_on.set(on);
            action.set_state(&on.to_variant());
            a.dirty_style.set(true);
            a.save_window_state();
        });
        window.add_action(&action);
    }
    add_path_action(&window, "passage-details", {
        let a = app.clone();
        move |dir| a.sermon_details(&dir)
    });
    add_action(&window, "details-passage", {
        let a = app.clone();
        move || {
            let dir = a.menu_target.borrow().clone();
            if let Some(dir) = dir {
                a.sermon_details(&dir);
            }
        }
    });
    add_action(&window, "choose-library", {
        let a = app.clone();
        move || a.choose_library()
    });
    add_action(&window, "rename-open", {
        let a = app.clone();
        move || a.rename_open_document()
    });
    add_action(&window, "rename-listed", {
        let a = app.clone();
        move || a.rename_from_sidebar()
    });
    add_action(&window, "trash-open", {
        let a = app.clone();
        move || a.trash_open_document()
    });
    add_action(&window, "trash-passage", {
        let a = app.clone();
        move || {
            let dir = a.menu_target.borrow().clone();
            if let Some(dir) = dir {
                a.confirm_trash_passage(&dir);
            }
        }
    });
    add_action(&window, "trash-listed", {
        let a = app.clone();
        move || a.trash_from_sidebar()
    });
    add_action(&window, "export-pdf", {
        let a = app.clone();
        move || a.export_pdf(false)
    });
    add_action(&window, "print", {
        let a = app.clone();
        move || a.export_pdf(true)
    });
    add_action(&window, "export-docx", {
        let a = app.clone();
        move || a.export_words("docx")
    });
    add_action(&window, "export-rtf", {
        let a = app.clone();
        move || a.export_words("rtf")
    });
    add_action(&window, "import-notes", {
        let a = app.clone();
        move || a.import_notes()
    });
    add_action(&window, "claude-settings", {
        let a = app.clone();
        move || a.claude_settings()
    });
    add_action(&window, "analyse", {
        let a = app.clone();
        move || a.open_analysis()
    });
    {
        let a = app.clone();
        app.analysis.connect_run(move |start| if start { a.analyse() } else { a.stop_analysing() });
        let a = app.clone();
        app.analysis.connect_apply(move |at| a.apply_suggestion(at));
        let a = app.clone();
        app.analysis.connect_dismiss(move |(at, aside)| a.dismiss_suggestion(at, aside));
        let a = app.clone();
        app.analysis.connect_find(move |words| a.find_words(&words));
        let a = app.clone();
        app.analysis.connect_settings(move |()| a.claude_settings());
        let a = app.clone();
        app.analysis.connect_say(move |(item, said)| a.discuss(item, said));
        let a = app.clone();
        app.analysis.connect_hush(move |()| a.hush());
    }
    {
        // A note chosen in the list goes where the caret is.
        let a = app.clone();
        app.quotes.connect_pick(move |id| {
            let at = a.buffer.iter_at_mark(&a.buffer.get_insert()).offset() as usize;
            a.set_quote(&id, at);
        });
        // And one dragged onto the page goes where it is let go: after the
        // paragraph under the pointer, which the caret follows to show it.
        let drop = gtk::DropTarget::new(crate::quotes::Dragged::static_type(), gdk::DragAction::COPY);
        let under = |a: &App, x: f64, y: f64| {
            let (bx, by) = a.view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
            a.view.iter_at_location(bx, by).unwrap_or_else(|| a.buffer.end_iter())
        };
        let a = app.clone();
        drop.connect_motion(move |_, x, y| {
            if !a.writing.get() {
                return gdk::DragAction::empty();
            }
            let mut at = under(&a, x, y);
            if !at.ends_line() {
                at.forward_to_line_end();
            }
            a.buffer.place_cursor(&at);
            gdk::DragAction::COPY
        });
        let a = app.clone();
        drop.connect_drop(move |_, value, x, y| {
            let Ok(dragged) = value.get::<crate::quotes::Dragged>() else { return false };
            if !a.writing.get() {
                return false;
            }
            let at = under(&a, x, y).offset() as usize;
            a.set_quote(&dragged.0, at);
            a.view.grab_focus();
            true
        });
        app.view.add_controller(drop);
    }
    add_action(&window, "make-diagram", {
        let a = app.clone();
        move || a.make_diagram()
    });
    {
        let a = app.clone();
        to_diagram.connect_clicked(move |_| a.make_diagram());
    }
    {
        let a = app.clone();
        fold_btn.connect_clicked(move |_| a.toggle_all());
    }
    {
        let a = app.clone();
        related_btn.connect_clicked(move |b| a.show_related(b.upcast_ref::<gtk::Widget>()));
    }
    {
        let a = app.clone();
        find_btn.connect_clicked(move |_| a.show_search());
    }
    {
        let a = app.clone();
        rows_btn.connect_clicked(move |b| a.edit_rows(b.upcast_ref::<gtk::Widget>()));
    }
    {
        let a = app.clone();
        to_sheet.connect_clicked(move |_| {
            if let Some(name) = a.canvas.source() {
                a.open_beside(&name);
            }
        });
    }
    add_action(&window, "open-outline", {
        let a = app.clone();
        move || a.open_dialog()
    });
    // Undo and redo as window actions rather than the text view's own bindings,
    // so they work from the outline pane too.
    add_action(&window, "undo", {
        let a = app.clone();
        move || a.undo()
    });
    add_action(&window, "redo", {
        let a = app.clone();
        move || a.redo()
    });
    // Asked for after a change to an interlinear, to count again what of it
    // is done.
    add_action(&window, "count-sheet", {
        let a = app.clone();
        move || a.sync_work_bar()
    });
    add_action(&window, "close", {
        let w = window.clone();
        move || w.close()
    });
    gapp.set_accels_for_action("win.save", &["<Primary>s", "<Meta>s"]);
    gapp.set_accels_for_action("win.toggle-sidebar", &["<Primary>backslash", "<Meta>backslash"]);
    gapp.set_accels_for_action("win.new-outline", &["<Primary>n", "<Meta>n"]);
    // Ctrl+I, not Ctrl+Shift+N: a two-modifier accelerator never fires here,
    // the same reason redo had to be handled by hand.
    gapp.set_accels_for_action("win.new-interlinear", &["<Primary>i", "<Meta>i"]);
    gapp.set_accels_for_action("win.print", &["<Primary>p", "<Meta>p"]);
    gapp.set_accels_for_action("win.export-pdf", &["<Primary><Shift>p", "<Meta><Shift>p"]);
    gapp.set_accels_for_action("win.open-outline", &["<Primary>o", "<Meta>o"]);
    gapp.set_accels_for_action("win.close", &["<Primary>w", "<Primary>q", "<Meta>w", "<Meta>q"]);
    gapp.set_accels_for_action("win.undo", &["<Primary>z", "<Meta>z"]);
    // Both spellings: with Shift held the keyval is uppercase, and matching
    // only the lower-case form silently never fires.
    gapp.set_accels_for_action(
        "win.redo",
        &["<Primary><Shift>z", "<Primary><Shift>Z", "<Primary>y", "<Meta><Shift>z", "<Meta><Shift>Z", "<Meta>y"],
    );

    // Styling keeps up with typing; re-parsing and saving run slower.
    {
        let a = app.clone();
        glib::timeout_add_local(Duration::from_millis(STYLE_MS), move || {
            a.history_note(false);
            if a.dirty_style.get() {
                a.dirty_style.set(false);
                a.restyle();
                // A note taken out of the sermon, or typed into it, is seen
                // in the list of them as soon as it is on the page.
                if a.writing.get() && a.beside_inner.visible_child_name().as_deref() == Some("quotes") {
                    a.quotes.mark(&a.text());
                }
                // And a change Claude offered is seen to be made, or to
                // apply no longer, as the words it is about are written on.
                if a.writing.get() && a.beside_inner.visible_child_name().as_deref() == Some("analysis") {
                    a.analysis.mark(&a.text());
                }
            }
            if a.dirty_cursor.get() {
                a.dirty_cursor.set(false);
                a.sync_outline_to_cursor();
            }
            glib::ControlFlow::Continue
        });
    }
    {
        let a = app.clone();
        glib::timeout_add_local(Duration::from_millis(SAVE_DOC_MS), move || {
            if a.dirty_doc.get() && !a.conflict.get() {
                a.dirty_doc.set(false);
                if a.sheet.borrow().is_none() && a.canvas.take().is_none() {
                    a.refresh_structure();
                }
                a.save_doc();
            }
            glib::ControlFlow::Continue
        });
    }
    {
        let a = app.clone();
        glib::timeout_add_local(Duration::from_millis(WATCH_MS), move || {
            a.check_disk();
            glib::ControlFlow::Continue
        });
    }
    {
        let a = app.clone();
        glib::timeout_add_local(Duration::from_millis(SAVE_STATE_MS), move || {
            if a.dirty_state.get() {
                a.dirty_state.set(false);
                a.save_state();
            }
            a.reader.save();
            a.bible.save();
            glib::ControlFlow::Continue
        });
    }
    {
        let a = app.clone();
        window.connect_close_request(move |_| {
            a.save_doc();
            a.save_state();
            a.reader.save();
            a.bible.save();
            a.save_window_state();
            glib::Propagation::Proceed
        });
    }

    app.install_gutter();
    app.refresh_library();
    // The program opens on the home page, which has what was last worked on
    // at the top of its list, unless it was asked for a document.
    match cli.filter(|p| p.exists()) {
        Some(p) => app.open(&p),
        None => app.fill_home(),
    }
    {
        // Once the window is up, so that nothing waits on it.
        let a = app.clone();
        glib::timeout_add_local_once(Duration::from_millis(800), move || a.fetch_texts_at_start());
    }
    app
}

fn add_action(window: &adw::ApplicationWindow, name: &str, f: impl Fn() + 'static) {
    let a = gio::SimpleAction::new(name, None);
    a.connect_activate(move |_, _| f());
    window.add_action(&a);
}

/// An action that is told which folder it is about.
fn add_path_action(window: &adw::ApplicationWindow, name: &str, f: impl Fn(PathBuf) + 'static) {
    let a = gio::SimpleAction::new(name, Some(glib::VariantTy::STRING));
    a.connect_activate(move |_, target| {
        if let Some(dir) = target.and_then(|v| v.str()) {
            f(PathBuf::from(dir));
        }
    });
    window.add_action(&a);
}

/// A provider at USER priority, above both the app's own stylesheet and
/// libadwaita's, so the palette's colour definitions win.
fn install_theme() -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_USER,
        );
    }
    provider
}

/// Set while the program is kept light, whatever the desktop's theme is.
static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn apply_theme(provider: &gtk::CssProvider) {
    // Light is libadwaita's own light, with none of a theme's colours: a
    // dark theme's palette has nothing to say about a light page.
    if LIGHT.load(std::sync::atomic::Ordering::Relaxed) {
        provider.load_from_string("");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight);
        return;
    }
    // With no theme's palette there is only the desktop to follow, and a
    // desktop that is light already would leave the switch doing nothing.
    // So off is dark, and the switch is one between the two.
    let Some(palette) = theme::Palette::load() else {
        provider.load_from_string("");
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        return;
    };
    provider.load_from_string(&palette.css());
    // Follow the theme's own light/dark rather than the desktop's preference,
    // which can disagree with the palette that is actually loaded.
    adw::StyleManager::default().set_color_scheme(if palette.dark {
        adw::ColorScheme::ForceDark
    } else {
        adw::ColorScheme::ForceLight
    });
}

fn load_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&format!("{CSS}{}{}{}", crate::quotes::CSS, crate::analysis::CSS, crate::home::CSS));
    if let Some(display) = gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

impl App {
    pub fn present(&self) {
        self.window.present();
        // A widget cannot take focus before it is mapped, and the first document
        // opens while the window is still being built.
        let list = self.list.clone();
        let view = self.view.clone();
        let tree = self.tree.clone();
        glib::idle_add_local_once(move || {
            // A document with no sections yet -- text pasted in, nothing marked
            // up -- leaves the outline empty, and an empty list cannot take
            // focus. Land in the text instead, which is the only place there is
            // anything to do.
            if tree.n_items() > 0 {
                list.grab_focus();
            } else {
                view.grab_focus();
            }
        });
    }

    fn text(&self) -> String {
        let (s, e) = self.buffer.bounds();
        self.buffer.text(&s, &e, true).to_string()
    }

    // ---- rows --------------------------------------------------------------

    /// Build a row once: label, expander, and the drag/drop controllers.
    /// Controllers go on here rather than in `bind` because rows are recycled --
    /// binding would add a fresh pair every time the row scrolled past.
    fn setup_row(self: &Rc<Self>, item: &glib::Object) {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let label = gtk::Label::builder()
            .xalign(0.0)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        let expander = gtk::TreeExpander::new();
        expander.set_child(Some(&label));
        item.set_child(Some(&expander));

        let drag = gtk::DragSource::new();
        drag.set_actions(gdk::DragAction::MOVE);
        {
            let ex = expander.clone();
            drag.connect_prepare(move |_, _, _| {
                let ptr = unsafe { ex.data::<String>("oma-path") }?;
                let key = unsafe { ptr.as_ref() }.clone();
                Some(gdk::ContentProvider::for_value(&key.to_value()))
            });
        }
        expander.add_controller(drag);

        let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
        {
            let me = self.clone();
            let ex = expander.clone();
            drop.connect_drop(move |_, value, _x, y| {
                let Ok(from) = value.get::<String>() else { return false };
                let Some(ptr) = (unsafe { ex.data::<String>("oma-path") }) else { return false };
                let to = unsafe { ptr.as_ref() }.clone();
                let height = ex.height() as f64;
                let zone = if height > 0.0 { y / height } else { 0.5 };
                // The move rebuilds the outline, destroying every row including
                // the one whose drop controller is running right now. Doing that
                // inside the drop hangs GTK mid-drag, so let the drag finish
                // first and move on the next idle.
                let me = me.clone();
                glib::idle_add_local_once(move || me.drop_section(&from, &to, zone));
                true
            });
        }
        expander.add_controller(drop);

    }

    // ---- spelling ----------------------------------------------------------

    /// The word the cursor is in, with its bounds in the buffer.
    fn word_at_cursor(&self) -> Option<(String, gtk::TextIter, gtk::TextIter)> {
        let at = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let line = at.line();
        let column = at.line_offset() as usize;
        let text = self.text();
        let raw = text.lines().nth(line as usize)?;
        let (from, to) = crate::spell::words(raw)
            .into_iter()
            .find(|&(a, b)| column >= a && column <= b)?;
        let word: String = raw.chars().take(to).skip(from).collect();
        let mut start = self.buffer.iter_at_line(line)?;
        start.forward_chars(from as i32);
        let mut end = self.buffer.iter_at_line(line)?;
        end.forward_chars(to as i32);
        Some((word, start, end))
    }

    /// Where a position in the text sits on screen.
    fn rect_for(&self, at: &gtk::TextIter) -> gdk::Rectangle {
        let place = self.view.iter_location(at);
        let (x, y) =
            self.view
                .buffer_to_window_coords(gtk::TextWindowType::Widget, place.x(), place.y());
        gdk::Rectangle::new(x, y, place.width().max(1), place.height())
    }

    /// Answer for whatever is marked under the cursor: a misspelling first,
    /// and if the word is spelled rightly, what the grammar has against it.
    fn show_remark(self: &Rc<Self>) {
        let at = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let misspelled = self.buffer.tag_table().lookup("misspelled").is_some_and(|tag| at.has_tag(&tag));
        if misspelled || !self.show_grammar() {
            self.show_spelling();
        }
    }

    /// Say what the grammar has against the words under the cursor, and offer
    /// what would put them right. Says whether there was anything to say.
    fn show_grammar(self: &Rc<Self>) -> bool {
        if !self.writing.get() || !self.grammar_on.get() {
            return false;
        }
        let at = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let column = at.line_offset() as usize;
        let text = self.text();
        let Some(raw) = text.lines().nth(at.line() as usize) else { return false };
        let found = self.grammar.check(raw);
        let Some(finding) = found.iter().find(|f| column >= f.from && column <= f.to).cloned() else {
            return false;
        };
        let Some(line_start) = self.buffer.iter_at_line(at.line()) else { return false };
        let base = line_start.offset();
        let mut start = line_start;
        start.forward_chars(finding.from as i32);

        let popover = gtk::Popover::new();
        popover.set_parent(&self.view);
        popover.set_autohide(true);
        popover.set_pointing_to(Some(&self.rect_for(&start)));

        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.set_margin_top(8);
        column.set_margin_bottom(8);
        column.set_margin_start(8);
        column.set_margin_end(8);
        column.set_size_request(260, -1);

        let said = gtk::Label::new(Some(&finding.message));
        said.set_wrap(true);
        said.set_max_width_chars(34);
        said.set_xalign(0.0);
        said.set_margin_start(6);
        said.set_margin_end(6);
        said.set_margin_bottom(4);
        column.append(&said);

        for fix in &finding.fixes {
            let button = gtk::Button::with_label(&fix.label);
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Fill);
            let me = self.clone();
            let popover2 = popover.clone();
            let fix = fix.clone();
            button.connect_clicked(move |_| {
                me.replace_range(base + fix.from as i32, base + fix.to as i32, &fix.text);
                popover2.popdown();
            });
            column.append(&button);
        }

        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let ignore = gtk::Button::with_label("Ignore this");
        ignore.add_css_class("flat");
        {
            let me = self.clone();
            let popover2 = popover.clone();
            ignore.connect_clicked(move |_| {
                me.grammar.ignore(&finding);
                me.dirty_style.set(true);
                me.restyle();
                popover2.popdown();
            });
        }
        column.append(&ignore);

        popover.set_child(Some(&column));
        {
            let me = self.clone();
            popover.connect_closed(move |p| {
                me.note_open.set(false);
                p.unparent();
            });
        }
        self.note_open.set(true);
        popover.popup();
        true
    }

    /// Offer corrections for the misspelled word under the cursor.
    fn show_spelling(self: &Rc<Self>) {
        let Some(speller) = self.speller.as_ref() else { return };
        let Some((word, start, end)) = self.word_at_cursor() else { return };
        if speller.is_correct(&word) {
            return;
        }
        let suggestions = speller.suggest(&word);

        let popover = gtk::Popover::new();
        popover.set_parent(&self.view);
        popover.set_autohide(true);
        popover.set_pointing_to(Some(&self.rect_for(&start)));

        let column = gtk::Box::new(gtk::Orientation::Vertical, 4);
        column.set_margin_top(8);
        column.set_margin_bottom(8);
        column.set_margin_start(8);
        column.set_margin_end(8);
        column.set_size_request(220, -1);

        if suggestions.is_empty() {
            let none = gtk::Label::new(Some("No suggestions"));
            none.add_css_class("dim-label");
            none.set_margin_bottom(4);
            column.append(&none);
        }
        for suggestion in &suggestions {
            let button = gtk::Button::with_label(suggestion);
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Fill);
            let me = self.clone();
            let popover2 = popover.clone();
            let replacement = suggestion.clone();
            let (from, to) = (start.offset(), end.offset());
            button.connect_clicked(move |_| {
                me.replace_range(from, to, &replacement);
                popover2.popdown();
            });
            column.append(&button);
        }

        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        let learn = gtk::Button::with_label("Add to dictionary");
        learn.add_css_class("flat");
        {
            let me = self.clone();
            let popover2 = popover.clone();
            let word = word.clone();
            learn.connect_clicked(move |_| {
                if let Some(speller) = me.speller.as_ref() {
                    speller.learn(&word);
                }
                me.dirty_style.set(true);
                me.restyle();
                popover2.popdown();
            });
        }
        column.append(&learn);

        popover.set_child(Some(&column));
        {
            let me = self.clone();
            popover.connect_closed(move |p| {
                me.note_open.set(false);
                p.unparent();
            });
        }
        // Reuses the note flag: it means "a popover owns the keyboard", which is
        // what the capture-phase handlers need to know.
        self.note_open.set(true);
        popover.popup();
    }

    fn replace_range(&self, from: i32, to: i32, text: &str) {
        let mut start = self.buffer.iter_at_offset(from);
        let mut end = self.buffer.iter_at_offset(to);
        self.buffer.delete(&mut start, &mut end);
        self.buffer.insert(&mut start, text);
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
    }

    // ---- fold triangles ----------------------------------------------------

    /// A section can be folded if it has anything underneath to hide. Text
    /// counts: a section holding a whole book and no subsections yet is exactly
    /// the one you most want to collapse.
    fn foldable(node: &crate::model::Node) -> bool {
        !node.children.is_empty() || !node.body.trim().is_empty()
    }

    /// Every toggle carries a triangle just left of its title, whether or not
    /// there is anything in it yet. They are painted on a layer over the text
    /// view rather than written into the text -- a marker character in the
    /// buffer would end up in the file.
    fn install_gutter(self: &Rc<Self>) {
        let area = gtk::DrawingArea::new();
        // Painted only: clicks fall through to the text beneath, and the
        // gesture below picks out the ones that land on a triangle.
        area.set_can_target(false);
        {
            let me = self.clone();
            area.set_draw_func(move |area, cr, _, _| me.draw_gutter(area, cr));
        }
        self.doc_overlay.add_overlay(&area);
        {
            let me = self.clone();
            let click = gtk::GestureClick::new();
            // Ahead of the text view's own handling, so a click on a triangle
            // opens or closes the toggle instead of moving the cursor.
            click.set_propagation_phase(gtk::PropagationPhase::Capture);
            click.connect_pressed(move |gesture, _, x, y| {
                let Some(path) = me.triangle_under(x, y) else { return };
                gesture.set_state(gtk::EventSequenceState::Claimed);
                // Folding rewrites the buffer the click landed on. Doing that
                // inside the gesture is the shape that hung the app on a drag,
                // so it waits until the gesture has finished.
                let me = me.clone();
                glib::idle_add_local_once(move || me.toggle_fold(&path));
            });
            self.view.add_controller(click);
        }
        *self.gutter.borrow_mut() = Some(area);
    }

    fn queue_gutter(&self) {
        let Some(area) = self.gutter.borrow().clone() else { return };
        area.queue_draw();
        // And once more when the text view has caught up. It lays lines out
        // lazily, so straight after a fold the lines further down still
        // report where they used to be, and triangles drawn now would be left
        // hanging beside nothing.
        glib::timeout_add_local_once(Duration::from_millis(90), move || area.queue_draw());
    }

    /// Heading lines currently on screen: the buffer line, the section's path,
    /// and whether it holds anything.
    fn visible_headings(&self) -> Vec<(i32, NodePath, bool)> {
        // Line numbers come from the buffer, which is what is on screen. Whether
        // a section holds anything comes from the whole document: folding
        // removes a section's contents from the buffer, so judging by the
        // buffer would make every closed toggle look empty.
        let text = self.text();
        let onscreen = parse::parse(&text);
        let walk = onscreen.walk();
        let heads = docview::heading_lines(&text);
        let rect = self.view.visible_rect();
        let (top, _) = self.view.line_at_y(rect.y());
        let (bottom, _) = self.view.line_at_y(rect.y() + rect.height());
        (top.line()..=bottom.line())
            .filter_map(|line| {
                let idx = heads.iter().position(|&l| l == line as usize)?;
                let (path, _) = walk.get(idx)?;
                Some((line, path.clone(), self.is_foldable(path)))
            })
            .collect()
    }

    /// Where the triangle for the heading on `line` is centred, in the text
    /// view's own coordinates: just left of the first letter of the title.
    fn triangle_spot(&self, line: i32) -> Option<(f64, f64)> {
        // The start of the line, not the first letter after the marker. GTK
        // lays a line out without its hidden characters but still counts them
        // when asked where an iter is, so asking about the first visible
        // letter answers with a spot as many letters too far right as there
        // are hashes hidden. The line start has nothing hidden before it.
        let at = self.buffer.iter_at_line(line)?;
        let spot = self.view.iter_location(&at);
        let (x, y) = self
            .view
            .buffer_to_window_coords(gtk::TextWindowType::Widget, spot.x(), spot.y());
        Some((x as f64 - 11.0, y as f64 + spot.height() as f64 / 2.0))
    }

    /// Beside each heading of a sermon, how many words are said under it:
    /// small and to the right, in the margin where there is one, and at the
    /// column's edge where there is not.
    fn draw_section_words(&self, area: &gtk::DrawingArea, cr: &gtk4::cairo::Context) {
        let colour = area.color();
        let rect = self.view.visible_rect();
        let width = self.view.width();
        let edge = width - self.view.right_margin();
        for &(line, words) in self.section_words.borrow().iter() {
            if words == 0 {
                continue;
            }
            let Some(at) = self.buffer.iter_at_line(line as i32) else { continue };
            let spot = self.view.iter_location(&at);
            if spot.y() + spot.height() < rect.y() || spot.y() > rect.y() + rect.height() {
                continue;
            }
            let said = if words == 1 { "1 word".to_string() } else { format!("{words} words") };
            let layout = area.create_pango_layout(Some(&said));
            let mut font = layout.context().font_description().unwrap_or_default();
            font.set_size(9 * gtk4::pango::SCALE);
            layout.set_font_description(Some(&font));
            let (wide, high) = layout.pixel_size();
            let (_, y) = self.view.buffer_to_window_coords(gtk::TextWindowType::Widget, spot.x(), spot.y());
            let x = if width - edge >= wide + 20 {
                edge + 10
            } else {
                // No margin to speak of: it goes at the end of the heading's
                // own line, unless the heading runs that far itself.
                let mut end = at;
                end.forward_to_line_end();
                let last = self.view.iter_location(&end);
                let (reach, _) =
                    self.view.buffer_to_window_coords(gtk::TextWindowType::Widget, last.x(), last.y());
                if last.y() != spot.y() || reach + 12 > edge - wide {
                    continue;
                }
                edge - wide
            };
            cr.set_source_rgba(colour.red() as f64, colour.green() as f64, colour.blue() as f64, 0.5);
            cr.move_to(x as f64, y as f64 + (spot.height() - high) as f64 / 2.0);
            pangocairo::functions::show_layout(cr, &layout);
        }
    }

    fn draw_gutter(&self, area: &gtk::DrawingArea, cr: &gtk4::cairo::Context) {
        if self.writing.get() {
            return self.draw_section_words(area, cr);
        }
        let collapsed = self.dstate.borrow().collapsed.clone();
        let colour = area.color();
        for (line, path, holds_something) in self.visible_headings() {
            let Some((x, y)) = self.triangle_spot(line) else { continue };
            // An empty toggle still has its triangle, only fainter.
            cr.set_source_rgba(
                colour.red() as f64,
                colour.green() as f64,
                colour.blue() as f64,
                if holds_something { 0.6 } else { 0.28 },
            );
            triangle(cr, x, y, !collapsed.contains(&path_key(&path)));
            let _ = cr.fill();
        }
    }

    /// The toggle whose triangle is under the pointer, if there is one.
    fn triangle_under(&self, x: f64, y: f64) -> Option<NodePath> {
        if self.writing.get() {
            return None;
        }
        self.visible_headings().into_iter().find_map(|(line, path, _)| {
            let (cx, cy) = self.triangle_spot(line)?;
            ((x - cx).abs() <= 10.0 && (y - cy).abs() <= 11.0).then_some(path)
        })
    }

    /// Fold or unfold a section, keeping the outline and the gutter in step.
    fn toggle_fold(&self, path: &[usize]) {
        let key = path_key(path);
        {
            let mut st = self.dstate.borrow_mut();
            if !st.collapsed.remove(&key) {
                st.collapsed.insert(key);
            }
        }
        self.dirty_state.set(true);
        self.apply_folds();
        self.loading.set(true);
        self.apply_expansion();
        self.loading.set(false);
        self.queue_gutter();
    }

    /// Whether this section has anything under it to fold away.
    fn is_foldable(&self, path: &[usize]) -> bool {
        self.doc.borrow().get(path).map(Self::foldable).unwrap_or(false)
    }

    // ---- toggles ----------------------------------------------------------
    //
    // The keys a Notion toggle list answers to, applied to headings. Each edit
    // is made in the text where the cursor is, never by rebuilding the buffer,
    // so typing stays quick and the closed toggles around it stay closed.

    /// The section a buffer line belongs to: the line its heading is on, and
    /// its path. Read from the buffer, where every heading still on screen has
    /// the same path it has in the whole document.
    fn toggle_at_line(&self, line: usize) -> Option<(usize, NodePath)> {
        let text = self.text();
        let heads = docview::heading_lines(&text);
        let idx = heads.iter().rposition(|&l| l <= line)?;
        let path = parse::parse(&text).walk().get(idx)?.0.clone();
        Some((heads[idx], path))
    }

    /// Which sections are closed, as positions in a walk of the whole
    /// document. A position survives an edit that a path does not: adding or
    /// removing one heading moves everything after it by exactly one.
    fn collapsed_positions(&self, full: &Document) -> Vec<usize> {
        let st = self.dstate.borrow();
        full.walk()
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| st.collapsed.contains(&path_key(p)))
            .map(|(i, _)| i)
            .collect()
    }

    /// Finish an edit that added or removed a heading: carry every closed
    /// toggle across to its new path, then let the outline catch up.
    fn settle_toggle_edit(&self, closed: Vec<usize>, change: Change) {
        let full = parse::parse(&self.full_text());
        let walk = full.walk();
        let position_of = |line: usize| {
            self.toggle_at_line(line)
                .and_then(|(_, p)| walk.iter().position(|(q, _)| *q == p))
        };
        let moved: Vec<usize> = match change {
            Change::Added { line } => {
                let at = position_of(line).unwrap_or(usize::MAX);
                closed.into_iter().map(|i| if i >= at { i + 1 } else { i }).collect()
            }
            // The second half of a split title takes the contents with it,
            // so it takes the closed state too.
            Change::Split { at } => {
                closed.into_iter().map(|i| if i >= at { i + 1 } else { i }).collect()
            }
            Change::Removed { at } => closed
                .into_iter()
                .filter(|&i| i != at)
                .map(|i| if i > at { i - 1 } else { i })
                .collect(),
        };
        {
            let mut st = self.dstate.borrow_mut();
            st.collapsed = moved
                .iter()
                .filter_map(|&i| walk.get(i))
                .map(|(p, _)| path_key(p))
                .collect();
            // A title turned back into text joins the section above it. If
            // that one is closed it opens, or the words would vanish as typed.
            if matches!(change, Change::Removed { .. }) {
                if let Some((_, p)) = self.toggle_at_line(self.cursor_line() as usize) {
                    st.collapsed.remove(&path_key(&p));
                }
            }
        }
        self.dirty_state.set(true);
        self.refresh_structure();
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
        self.sync_outline_to_cursor();
        self.view.scroll_mark_onscreen(&self.buffer.get_insert());
    }

    /// Write an empty toggle at `depth` so that it starts on buffer line
    /// `line`, leave the cursor in its title, and report the line it is on.
    fn insert_toggle_line(&self, line: usize, depth: usize) -> usize {
        let text = self.text();
        let mut at = self
            .buffer
            .iter_at_line(line as i32)
            .filter(|_| line < text.lines().count())
            .unwrap_or_else(|| self.buffer.end_iter());
        let offset = at.offset();
        // What comes before includes anything folded away at this very spot:
        // a closed toggle's contents are parked on a mark that stays ahead of
        // whatever is inserted here.
        let mut before = self.buffer.text(&self.buffer.start_iter(), &at, true).to_string();
        for fold in self.folds.borrow().iter() {
            if self.buffer.iter_at_mark(&fold.mark).offset() == offset {
                before.push_str(&fold.text);
            }
        }
        let after = self.buffer.text(&at, &self.buffer.end_iter(), true).to_string();
        let (lead, trail) = docview::heading_padding(&before, &after);
        let marker = docview::toggle_marker(depth);
        self.buffer.insert(&mut at, &format!("{lead}{marker}{trail}"));
        let title = self
            .buffer
            .iter_at_offset(offset + (lead.len() + marker.chars().count()) as i32);
        self.buffer.place_cursor(&title);
        title.line() as usize
    }

    /// Enter in a toggle's title, answered the way Notion answers it:
    ///
    /// - on an empty title, the toggle turns back into ordinary text;
    /// - at the start of a title, an empty toggle opens above;
    /// - in the middle of a title, the title splits in two;
    /// - at the end, a new toggle follows -- nested inside when this one is
    ///   open and holds something, directly below it otherwise.
    ///
    /// Returns false when the cursor is not in a title, leaving Enter to mean
    /// a new line.
    fn enter_in_toggle(&self) -> bool {
        if self.buffer.has_selection() {
            return false;
        }
        let text = self.text();
        let kinds = docview::classify(&text);
        let cursor = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let line = cursor.line() as usize;
        let Some(&docview::Line::Heading { depth, marker }) = kinds.get(line) else {
            return false;
        };
        let raw = text.lines().nth(line).unwrap_or("");
        let length = raw.chars().count();
        let column = cursor.line_offset() as usize;
        let unnamed = raw.chars().skip(marker).all(char::is_whitespace);

        let Some((_, path)) = self.toggle_at_line(line) else { return false };
        let full = parse::parse(&self.full_text());
        let closed = self.collapsed_positions(&full);
        let Some(position) = full.walk().iter().position(|(p, _)| *p == path) else {
            return false;
        };
        let is_closed = self.dstate.borrow().collapsed.contains(&path_key(&path));
        let holds_something = full.get(&path).map(Self::foldable).unwrap_or(false);

        self.loading.set(true);
        self.buffer.begin_user_action();
        let change = if unnamed {
            if let Some(mut from) = self.buffer.iter_at_line(line as i32) {
                let mut to = from;
                if !to.ends_line() {
                    to.forward_to_line_end();
                }
                self.buffer.delete(&mut from, &mut to);
            }
            Change::Removed { at: position }
        } else if column <= marker {
            let added = self.insert_toggle_line(line, depth);
            // The cursor stays with the title it was in, now two lines down.
            if let Some(mut back) = self.buffer.iter_at_line(added as i32 + 2) {
                back.forward_chars(marker as i32);
                self.buffer.place_cursor(&back);
            }
            Change::Added { line: added }
        } else if column < length {
            // The space the title was cut at belongs to neither half.
            let mut from = cursor;
            while from.line_offset() as usize > marker {
                let mut back = from;
                back.backward_char();
                if back.char() != ' ' {
                    break;
                }
                from = back;
            }
            let mut at = cursor;
            while !at.ends_line() && at.char() == ' ' {
                at.forward_char();
            }
            self.buffer.delete(&mut from, &mut at);
            self.buffer
                .insert(&mut at, &format!("\n\n{}", docview::toggle_marker(depth)));
            self.buffer.place_cursor(&at);
            Change::Split { at: position }
        } else {
            let inside = !is_closed && holds_something && depth < docview::DEEPEST;
            let added = if inside {
                self.insert_toggle_line(docview::first_child_line(&text, line), depth + 1)
            } else {
                self.insert_toggle_line(docview::after_section(&text, line), depth)
            };
            Change::Added { line: added }
        };
        self.buffer.end_user_action();
        self.loading.set(false);
        self.settle_toggle_edit(closed, change);
        true
    }

    /// Backspace at the very start of a title turns the toggle back into
    /// ordinary text, as it does in Notion. The words stay; only the toggle
    /// goes, and what was in it joins the section above.
    fn backspace_in_toggle(&self) -> bool {
        if self.buffer.has_selection() {
            return false;
        }
        let text = self.text();
        let kinds = docview::classify(&text);
        let cursor = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let line = cursor.line() as usize;
        let Some(&docview::Line::Heading { marker, .. }) = kinds.get(line) else {
            return false;
        };
        if cursor.line_offset() as usize > marker {
            return false;
        }
        let Some((_, path)) = self.toggle_at_line(line) else { return false };
        let full = parse::parse(&self.full_text());
        let closed = self.collapsed_positions(&full);
        let Some(position) = full.walk().iter().position(|(p, _)| *p == path) else {
            return false;
        };
        let Some(mut from) = self.buffer.iter_at_line(line as i32) else { return false };
        let mut to = from;
        to.forward_chars(marker as i32);

        self.loading.set(true);
        self.buffer.begin_user_action();
        self.buffer.delete(&mut from, &mut to);
        self.buffer.place_cursor(&from);
        self.buffer.end_user_action();
        self.loading.set(false);
        self.settle_toggle_edit(closed, Change::Removed { at: position });
        true
    }

    /// Turn the line the cursor is on into a toggle, nested in the section it
    /// was text of -- which is where Notion puts it.
    ///
    /// With `typed` this is the space that completes `> ` at the start of a
    /// line, and applies only there. Without it, it is Ctrl+Shift+7 and
    /// applies to any line of text.
    fn line_to_toggle(&self, typed: bool) -> bool {
        if self.buffer.has_selection() {
            return false;
        }
        let text = self.text();
        let kinds = docview::classify(&text);
        let cursor = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let line = cursor.line() as usize;
        let raw = text.lines().nth(line).unwrap_or("");
        let depth = match kinds.get(line) {
            Some(&docview::Line::Body { depth, .. }) => depth,
            _ => return false,
        };
        if typed && !(raw.starts_with('>') && cursor.line_offset() == 1) {
            return false;
        }
        // Text above the first heading belongs to no section, so there is
        // nothing to nest in and the toggle starts at the top level.
        let nested = kinds[..line].iter().any(|k| matches!(k, docview::Line::Heading { .. }));
        let depth = if nested { (depth + 1).min(docview::DEEPEST) } else { 0 };

        let full = parse::parse(&self.full_text());
        let closed = self.collapsed_positions(&full);
        let Some(mut start) = self.buffer.iter_at_line(line as i32) else { return false };
        let crowded = line > 0
            && !text.lines().nth(line - 1).map(|l| l.trim().is_empty()).unwrap_or(true);

        self.loading.set(true);
        self.buffer.begin_user_action();
        if typed {
            let mut quote = start;
            quote.forward_char();
            self.buffer.delete(&mut start, &mut quote);
        }
        let marker = docview::toggle_marker(depth);
        let lead = if crowded { "\n" } else { "" };
        self.buffer.insert(&mut start, &format!("{lead}{marker}"));
        let added = start.line() as usize;
        if typed {
            self.buffer.place_cursor(&start);
        } else {
            let mut end = start;
            if !end.ends_line() {
                end.forward_to_line_end();
            }
            self.buffer.place_cursor(&end);
        }
        self.buffer.end_user_action();
        self.loading.set(false);
        self.settle_toggle_edit(closed, Change::Added { line: added });
        true
    }

    /// Ctrl+Enter: open or close the toggle the cursor is in.
    fn toggle_at_cursor(&self) {
        if self.dirty_doc.get() {
            self.refresh_structure();
        }
        let line = self.cursor_line() as usize;
        let Some((heading, path)) = self.toggle_at_line(line) else { return };
        // Closing from inside the text would fold the cursor away with it.
        if heading != line {
            if let Some(mut title) = self.buffer.iter_at_line(heading as i32) {
                if !title.ends_line() {
                    title.forward_to_line_end();
                }
                self.buffer.place_cursor(&title);
            }
        }
        self.toggle_fold(&path);
        self.view.scroll_mark_onscreen(&self.buffer.get_insert());
    }

    /// Ctrl+Alt+T: open every toggle if any is closed, otherwise close them all.
    fn toggle_all(&self) {
        if self.dirty_doc.get() {
            self.refresh_structure();
        }
        let opening = !self.dstate.borrow().collapsed.is_empty();
        if opening {
            self.dstate.borrow_mut().collapsed.clear();
        } else {
            // The cursor goes to the title of its outermost toggle, which is
            // the only part of it still showing once everything is closed.
            if let Some((_, path)) = self.toggle_at_line(self.cursor_line() as usize) {
                if let Some(mut title) = self
                    .buffer_line_for(&path[..1])
                    .and_then(|l| self.buffer.iter_at_line(l as i32))
                {
                    if !title.ends_line() {
                        title.forward_to_line_end();
                    }
                    self.buffer.place_cursor(&title);
                }
            }
            let all: Vec<String> = self
                .doc
                .borrow()
                .walk()
                .iter()
                .filter(|(_, n)| Self::foldable(n))
                .map(|(p, _)| path_key(p))
                .collect();
            self.dstate.borrow_mut().collapsed.extend(all);
        }
        self.dirty_state.set(true);
        self.apply_folds();
        self.loading.set(true);
        self.apply_expansion();
        self.loading.set(false);
        self.queue_gutter();
        self.view.scroll_mark_onscreen(&self.buffer.get_insert());
    }

    // ---- notes ------------------------------------------------------------

    /// Which note, if any, the given place in the text belongs to.
    fn note_at(&self, iter: &gtk::TextIter) -> Option<String> {
        let text = self.text();
        let line = text.lines().nth(iter.line() as usize)?;
        let col = iter.line_offset() as usize;
        docview::anchors(line)
            .into_iter()
            .find(|a| col >= a.text.0 && col <= a.text.1)
            .map(|a| a.id)
    }

    /// Wrap the selected words and open an empty note on them.
    fn annotate_selection(self: &Rc<Self>) {
        let Some((mut start, mut end)) = self.buffer.selection_bounds() else {
            // No selection: if the cursor sits in an existing note, open it.
            let at = self.buffer.iter_at_mark(&self.buffer.get_insert());
            if let Some(id) = self.note_at(&at) {
                self.open_note(&id);
            }
            return;
        };
        if start.line() != end.line() {
            return; // an anchor lives within one line
        }
        let selected = self.buffer.text(&start, &end, false).to_string();
        if selected.trim().is_empty() || selected.contains("==") {
            return;
        }
        // Keep any whitespace the selection picked up outside the markers, so
        // the underline sits on the words and the Markdown stays well formed.
        let words = selected.trim();
        let lead = &selected[..selected.len() - selected.trim_start().len()];
        let trail = &selected[selected.trim_end().len()..];
        let id = parse::parse(&self.full_text()).fresh_note_id();

        self.loading.set(true);
        self.buffer.delete(&mut start, &mut end);
        self.buffer.insert(&mut start, &format!("{lead}=={words}==[^{id}]{trail}"));
        // The definition goes at the foot of the file, where notes live.
        let mut tail = self.buffer.end_iter();
        self.buffer.insert(&mut tail, &format!("\n[^{id}]: \n"));
        self.loading.set(false);

        self.dirty_doc.set(true);
        self.dirty_style.set(true);
        self.open_note(&id);
    }

    /// Show a note for reading and editing, anchored where its words are.
    fn open_note(self: &Rc<Self>, id: &str) {
        let doc = parse::parse(&self.full_text());
        let note = doc
            .note(id)
            .cloned()
            .unwrap_or_else(|| Note::comment(id, ""));
        let sources = doc.sources();

        let popover = gtk::Popover::new();
        popover.set_parent(&self.view);
        popover.set_autohide(true);
        popover.set_pointing_to(Some(&self.anchor_rect(id)));

        let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
        column.set_margin_top(10);
        column.set_margin_bottom(10);
        column.set_margin_start(10);
        column.set_margin_end(10);
        column.set_size_request(380, -1);

        // Whose words these are.
        let kinds = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        kinds.add_css_class("linked");
        let mine = gtk::ToggleButton::with_label("My comment");
        let quoted = gtk::ToggleButton::with_label("Quotation");
        quoted.set_group(Some(&mine));
        mine.set_hexpand(true);
        quoted.set_hexpand(true);
        match note.kind {
            NoteKind::Comment => mine.set_active(true),
            NoteKind::Quotation => quoted.set_active(true),
        }
        kinds.append(&mine);
        kinds.append(&quoted);

        let body = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::Word)
            // Tab must move to the next field, not insert a tab: otherwise
            // there is no way out of the note to reach the source.
            .accepts_tab(false)
            .top_margin(6)
            .bottom_margin(6)
            .left_margin(6)
            .right_margin(6)
            .build();
        body.buffer().set_text(&note.text);
        let scroller = gtk::ScrolledWindow::builder()
            .min_content_height(90)
            .max_content_height(260)
            .propagate_natural_height(true)
            .child(&body)
            .build();
        scroller.add_css_class("card");
        column.append(&scroller);
        // After the note, not before it: you write first, then say what it is.
        // It also keeps every field reachable going forward with Tab, which is
        // where GTK's focus handling kept breaking.
        column.append(&kinds);

        // Attribution, shown only for a quotation.
        let source = gtk::Entry::builder()
            .placeholder_text("Source — author, work, page (leave empty for your own note)")
            .text(note.source.clone().unwrap_or_default())
            .build();
        column.append(&source);

        let recent = gtk::Box::new(gtk::Orientation::Vertical, 4);
        for known in sources.iter().take(6) {
            let button = gtk::Button::with_label(known);
            button.add_css_class("flat");
            button.set_halign(gtk::Align::Start);
            let entry = source.clone();
            let value = known.clone();
            button.connect_clicked(move |_| entry.set_text(&value));
            recent.append(&button);
        }
        column.append(&recent);

        // A source only means something for a quotation.
        let reveal_source = {
            let source = source.clone();
            let recent = recent.clone();
            move |quoting: bool| {
                source.set_visible(quoting);
                recent.set_visible(quoting && recent.first_child().is_some());
            }
        };
        reveal_source(note.kind == NoteKind::Quotation);
        {
            let reveal_source = reveal_source.clone();
            quoted.connect_toggled(move |b| reveal_source(b.is_active()));
        }

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let remove = gtk::Button::with_label("Delete");
        remove.add_css_class("destructive-action");
        let done = gtk::Button::with_label("Done");
        done.add_css_class("suggested-action");
        done.set_hexpand(true);
        done.set_halign(gtk::Align::End);
        actions.append(&remove);
        actions.append(&done);
        column.append(&actions);

        popover.set_child(Some(&column));

        {
            let me = self.clone();
            let id = id.to_string();
            let body = body.clone();
            let source = source.clone();
            let quoted = quoted.clone();
            let popover = popover.clone();
            done.connect_clicked(move |_| {
                let buffer = body.buffer();
                let (s, e) = buffer.bounds();
                let text = buffer.text(&s, &e, false).to_string();
                let src = source.text().to_string();
                let kind = if quoted.is_active() {
                    NoteKind::Quotation
                } else {
                    NoteKind::Comment
                };
                me.save_note(&id, kind, &text, &src);
                popover.popdown();
            });
        }
        {
            let me = self.clone();
            let id = id.to_string();
            let popover = popover.clone();
            remove.connect_clicked(move |_| {
                me.delete_note(&id);
                popover.popdown();
            });
        }
        {
            let me = self.clone();
            popover.connect_closed(move |p| {
                me.note_open.set(false);
                // The popover is built fresh each time it is opened.
                p.unparent();
            });
        }
        self.note_open.set(true);
        // Enter saves, Escape abandons -- so a note can be written and filed
        // without ever leaving the keyboard.
        {
            let done = done.clone();
            let popover2 = popover.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, state| {
                let enter = key == gdk::Key::Return || key == gdk::Key::KP_Enter;
                if enter && state.contains(gdk::ModifierType::CONTROL_MASK) {
                    done.emit_clicked();
                    glib::Propagation::Stop
                } else if key == gdk::Key::Escape {
                    popover2.popdown();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            popover.add_controller(keys);
        }
        popover.popup();
        // Land in the note itself: the point of opening it is to write in it.
        let body = body.clone();
        glib::idle_add_local_once(move || {
            body.grab_focus();
        });
    }

    /// Where a note's words sit on screen, for the popover to point at.
    fn anchor_rect(&self, id: &str) -> gdk::Rectangle {
        let text = self.text();
        for (line_no, line) in text.lines().enumerate() {
            let Some(a) = docview::anchors(line).into_iter().find(|a| a.id == id) else {
                continue;
            };
            let Some(mut iter) = self.buffer.iter_at_line(line_no as i32) else { break };
            iter.forward_chars(a.text.0 as i32);
            let place = self.view.iter_location(&iter);
            let (x, y) = self.view.buffer_to_window_coords(
                gtk::TextWindowType::Widget,
                place.x(),
                place.y(),
            );
            return gdk::Rectangle::new(x, y, place.width().max(1), place.height());
        }
        let rect = self.view.visible_rect();
        gdk::Rectangle::new(rect.width() / 2, rect.height() / 3, 1, 1)
    }

    fn save_note(&self, id: &str, kind: NoteKind, text: &str, source: &str) {
        let mut doc = parse::parse(&self.full_text());
        let source = (!source.trim().is_empty() && kind == NoteKind::Quotation)
            .then(|| source.trim().to_string());
        match doc.notes.iter_mut().find(|n| n.id == id) {
            Some(note) => {
                note.kind = kind;
                note.text = text.trim().to_string();
                note.source = source;
            }
            None => doc.notes.push(Note {
                id: id.to_string(),
                kind,
                text: text.trim().to_string(),
                source,
            }),
        }
        self.set_text(&parse::serialize(&doc));
        *self.doc.borrow_mut() = doc;
        self.apply_folds();
        self.dirty_doc.set(true);
    }

    /// Remove a note and unwrap the words it was attached to.
    fn delete_note(&self, id: &str) {
        let mut doc = parse::parse(&self.full_text());
        doc.notes.retain(|n| n.id != id);
        let mut text = parse::serialize(&doc);
        text = unwrap_anchor(&text, id);
        self.set_text(&text);
        *self.doc.borrow_mut() = parse::parse(&text);
        self.apply_folds();
        self.dirty_doc.set(true);
    }

    /// Where a drop lands: near the top or bottom edge of a row it becomes a
    /// sibling above or below, and anywhere in the middle it becomes a child.
    fn drop_section(&self, from: &str, to: &str, zone: f64) {
        let (Some(from), Some(to)) = (parse_path_key(from), parse_path_key(to)) else { return };
        if from == to {
            return;
        }
        let (parent, index) = if zone < 0.25 {
            (to[..to.len() - 1].to_vec(), *to.last().unwrap_or(&0))
        } else if zone > 0.75 {
            (to[..to.len() - 1].to_vec(), to.last().unwrap_or(&0) + 1)
        } else {
            // Clamped by the command to "last child".
            (to.clone(), usize::MAX)
        };
        self.run(Cmd::MoveTo { parent, index }, Some(from));
    }

    /// Break the current section in two at the cursor.
    ///
    /// Done by inserting a heading line into the text rather than by rebuilding
    /// the document from the model: the cursor is a position in the buffer, and
    /// mapping it back onto an offset within a parsed body is both fiddly and
    /// easy to get subtly wrong.
    fn split_at_cursor(&self) {
        let text = self.text();
        let lines = docview::classify(&text);
        let insert = self.buffer.iter_at_mark(&self.buffer.get_insert());
        let line = (insert.line() as usize).min(lines.len().saturating_sub(1));
        let Some(depth) = lines[..=line].iter().rev().find_map(|l| match l {
            docview::Line::Heading { depth, .. } => Some(*depth),
            docview::Line::Body { depth, .. } => Some(*depth),
            // Splitting has no meaning inside the notes at the foot of the file.
            docview::Line::Blank
            | docview::Line::NoteDef
            | docview::Line::Front
            | docview::Line::Ref => None,
        }) else {
            return;
        };

        // Splitting at the very top needs no blank lines above the new heading.
        let lead = if insert.offset() == 0 { "" } else { "\n\n" };
        let snippet = format!("{lead}{} \n\n", "#".repeat((depth + 1).min(6)));
        self.loading.set(true);
        let mut at = insert;
        self.buffer.insert(&mut at, &snippet);
        self.loading.set(false);

        // Land on the new heading, ready to be named. Measured from where the
        // insertion ended rather than from the line the cursor started on:
        // `str::lines()` drops a trailing empty line, so that number gets
        // clamped and is not reliable here.
        if let Some(mut h) = self.buffer.iter_at_line(at.line() - 2) {
            if !h.ends_line() {
                h.forward_to_line_end();
            }
            self.buffer.place_cursor(&h);
        }
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
    }

    fn bind_row(self: &Rc<Self>, item: &glib::Object) {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let Some(row) = item.item().and_downcast::<gtk::TreeListRow>() else { return };
        let Some(obj) = row.item().and_downcast::<NodeObject>() else { return };
        let Some(expander) = item.child().and_downcast::<gtk::TreeExpander>() else { return };
        let Some(label) = expander.child().and_downcast::<gtk::Label>() else { return };

        expander.set_list_row(Some(&row));
        label.set_text(&docview::plain(&obj.display_title()));
        unsafe { expander.set_data("oma-path", path_key(&obj.path())) };
        let binding = obj
            .bind_property("title", &label, "label")
            .transform_to(|_, t: String| {
                Some(if t.trim().is_empty() { "Untitled".to_string() } else { docview::plain(&t) })
            })
            .build();
        unsafe { item.set_data("oma-title-binding", binding) };

        unsafe {
            if row.data::<bool>("oma-watched").is_none() {
                row.set_data("oma-watched", true);
                let me = self.clone();
                row.connect_expanded_notify(move |r| me.on_row_expanded(r));
            }
        }
    }

    /// A row toggling marks state dirty and re-folds the document.
    ///
    /// The work is deferred to idle, and that is not optional: this runs from
    /// inside `gtk_tree_list_row_set_expanded`, and `capture_collapsed` reads
    /// rows back out of the same model. Re-entering a GtkTreeListModel while it
    /// is still mutating segfaults in GTK, which is exactly what it did.
    fn on_row_expanded(self: &Rc<Self>, row: &gtk::TreeListRow) {
        if self.loading.get() {
            return;
        }
        // Only the row's own properties are touched here. Looking rows up by
        // position in the model while it is still mutating segfaults GTK, so
        // everything else waits for idle.
        let Some(obj) = row.item().and_downcast::<NodeObject>() else { return };
        self.pending_toggles.borrow_mut().push((obj.path(), row.is_expanded()));
        self.dirty_state.set(true);
        if self.fold_pending.replace(true) {
            return;
        }
        let me = self.clone();
        glib::idle_add_local_once(move || me.settle_toggles());
    }

    /// Resolve a batch of expansion changes once the model has settled.
    fn settle_toggles(&self) {
        self.fold_pending.set(false);
        let batch = std::mem::take(&mut *self.pending_toggles.borrow_mut());
        let closed: Vec<NodePath> = batch
            .iter()
            .filter(|(_, open)| !*open)
            .map(|(p, _)| p.clone())
            .collect();
        {
            let mut st = self.dstate.borrow_mut();
            for (path, open) in &batch {
                // Collapsing a row destroys its descendants, and they report
                // themselves closed on the way out. That is GTK tearing them
                // down, not the user closing them, so ignore anything beneath a
                // row closed in this same batch.
                if closed.iter().any(|c| c.len() < path.len() && path.starts_with(c)) {
                    continue;
                }
                let key = path_key(path);
                if *open {
                    st.collapsed.remove(&key);
                } else {
                    st.collapsed.insert(key);
                }
            }
        }
        // Expanding a row builds its children fresh, and GtkTreeListModel makes
        // them unexpanded however they were left. Put them back.
        self.loading.set(true);
        self.apply_expansion();
        self.loading.set(false);
        self.apply_folds();
    }

    // ---- document rendering ------------------------------------------------

    /// The line the cursor is on; emphasis markers stay visible there.
    /// Step back. Folding is excluded from the history, so undo moves through
    /// edits rather than through the view being tidied around them.
    fn undo(&self) {
        // A diagram keeps its own history: the text buffer knows nothing about
        // strokes, and the same keys should mean the same thing in both views.
        if self.canvas.is_open() {
            self.canvas.undo();
            return;
        }
        if self.sheet.borrow().is_some() {
            self.step_sheet(true);
            return;
        }
        if self.history.borrow().is_some() {
            self.step_outline(true);
            return;
        }
        if !self.buffer.can_undo() {
            return;
        }
        self.buffer.undo();
        self.after_history_change();
    }

    /// Tell the history what the outline has become, if it has changed.
    /// `whole` marks a change that is one step by itself.
    fn history_note(&self, whole: bool) {
        if !self.history_dirty.replace(false) {
            return;
        }
        let mut history = self.history.borrow_mut();
        let Some(history) = history.as_mut() else { return };
        let text = self.full_text();
        let collapsed = self.dstate.borrow().collapsed.clone();
        history.note(crate::history::Moment { text, collapsed }, whole, std::time::Instant::now());
    }

    /// Take the last change to the outline back, or put it back.
    fn step_outline(&self, back: bool) {
        // What was being typed just now is a step too.
        self.history_note(false);
        let was = self.full_text();
        let then = {
            let mut history = self.history.borrow_mut();
            let Some(history) = history.as_mut() else { return };
            if back { history.undo() } else { history.redo() }
        };
        let Some(then) = then else { return };

        // Only what differs is put back, in the whole text with every toggle
        // open: the rest of the page keeps its place and its styling.
        self.unfold_all();
        let (from, to, text) = crate::history::change(&was, &then.text);
        self.loading.set(true);
        let (mut start, mut end) = (self.buffer.iter_at_offset(from as i32), self.buffer.iter_at_offset(to as i32));
        self.buffer.delete(&mut start, &mut end);
        self.buffer.insert(&mut self.buffer.iter_at_offset(from as i32), &text);
        self.loading.set(false);

        self.dstate.borrow_mut().collapsed = then.collapsed;
        self.dirty_state.set(true);
        *self.doc.borrow_mut() = parse::parse(&then.text);
        self.prune_collapsed();
        // The cursor goes to the end of what came back, and that place is
        // opened if it is inside a shut toggle: a change taken back out of
        // sight would look like nothing happening.
        let place = self.buffer.iter_at_offset((from + text.chars().count()) as i32);
        self.buffer.place_cursor(&place);
        let line = place.line() as usize;
        if let Some((heading, path)) = self.toggle_at_line(line) {
            let mut state = self.dstate.borrow_mut();
            for depth in 1..path.len() {
                state.collapsed.remove(&path_key(&path[..depth]));
            }
            if heading != line {
                state.collapsed.remove(&path_key(&path));
            }
        }
        self.rebuild_tree();
        self.apply_folds();
        self.view.scroll_to_mark(&self.buffer.get_insert(), 0.1, false, 0.0, 0.5);
        // Setting the text back is not itself a change to remember.
        self.history_dirty.set(false);
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
        self.dirty_cursor.set(true);
    }

    /// Remember the sheet before a change to it. `what` names the thing
    /// being changed where it changes a keystroke at a time.
    fn sheet_checkpoint(&self, what: Option<&str>) {
        if let Some(sheet) = self.sheet.borrow().as_ref() {
            self.sheet_history.borrow_mut().checkpoint(sheet, what);
        }
        // What is done is counted again once the change has been made.
        let bar = self.work_bar.clone();
        glib::idle_add_local_once(move || {
            let _ = bar.activate_action("win.count-sheet", None);
        });
    }

    /// Set the bar over an interlinear to the sheet that is open: there at
    /// all only while one is, its rows as the sheet has them, and how many
    /// of its words are done -- a gloss and a parsing, as "Next unfinished"
    /// has it.
    fn sync_work_bar(&self) {
        let page = self.stack.visible_child_name().map(|n| n.to_string()).unwrap_or_default();
        let held = self.sheet.borrow();
        let sheet = held.as_ref().filter(|_| page == "interlinear" || page == "stepper");
        self.work_bar.set_visible(sheet.is_some());
        let Some(sheet) = sheet else { return };
        for (name, toggle) in &self.row_toggles {
            let shown = sheet.rows.iter().any(|row| row == name);
            if toggle.is_active() != shown {
                toggle.set_active(shown);
            }
        }
        let all = sheet.words.len();
        let done = sheet.words.iter().filter(|w| w.gloss.is_some() && w.parse.is_some()).count();
        self.sheet_done.set_text(&format!("{done} / {all} done"));
        self.sheet_done.set_tooltip_text(Some(&format!(
            "{done} of {all} words done. A word is done when it has a gloss and a parsing"
        )));
        self.sheet_meter.set_fraction(if all == 0 { 0.0 } else { done as f64 / all as f64 });
    }

    /// Show one of the standard rows under each word, or stop showing it.
    fn show_row(self: &Rc<Self>, name: &str, shown: bool) {
        let rows = {
            let held = self.sheet.borrow();
            let Some(sheet) = held.as_ref() else { return };
            // Set to what it already is: the bar being made to agree with
            // the sheet, and nothing to do.
            if sheet.rows.iter().any(|row| row == name) == shown {
                return;
            }
            let mut rows: Vec<String> = sheet.rows.iter().filter(|row| *row != name).cloned().collect();
            if shown {
                rows.push(name.to_string());
            }
            rows
        };
        self.sheet_checkpoint(None);
        if let Some(sheet) = self.sheet.borrow_mut().as_mut() {
            sheet.set_rows(&rows);
        }
        if let Some(sheet) = self.sheet.borrow().as_ref() {
            self.grid.show(sheet);
        }
        self.dirty_doc.set(true);
        self.sync_work_bar();
    }

    /// Take the last change to the sheet back, or put it back.
    fn step_sheet(&self, back: bool) {
        let then = {
            let held = self.sheet.borrow();
            let Some(now) = held.as_ref() else { return };
            let mut history = self.sheet_history.borrow_mut();
            if back { history.undo(now) } else { history.redo(now) }
        };
        let Some(then) = then else { return };
        // Whichever view of the sheet is showing is shown again, at the
        // word it was on.
        if self.step_btn.is_active() {
            self.stepper.show(&then, self.stepper.current());
        } else {
            let at = self.grid.focused();
            self.grid.show(&then);
            if let Some(at) = at {
                self.grid.focus_word(at);
            }
        }
        *self.sheet.borrow_mut() = Some(then);
        self.dirty_doc.set(true);
    }

    fn redo(&self) {
        if self.canvas.is_open() {
            self.canvas.redo();
            return;
        }
        if self.sheet.borrow().is_some() {
            self.step_sheet(false);
            return;
        }
        if self.history.borrow().is_some() {
            self.step_outline(false);
            return;
        }
        if !self.buffer.can_redo() {
            return;
        }
        self.buffer.redo();
        self.after_history_change();
    }

    fn after_history_change(&self) {
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
        self.dirty_cursor.set(true);
        self.refresh_structure();
    }

    fn cursor_line(&self) -> i32 {
        self.buffer.iter_at_mark(&self.buffer.get_insert()).line()
    }

    /// Lines on screen, plus enough either side to cover a small scroll.
    fn visible_lines(&self) -> (i32, i32) {
        let rect = self.view.visible_rect();
        let (top, _) = self.view.line_at_y(rect.y());
        let (bottom, _) = self.view.line_at_y(rect.y() + rect.height());
        const OVERSCAN: i32 = 60;
        (top.line() - OVERSCAN, bottom.line() + OVERSCAN)
    }

    fn restyle(&self) {
        if self.writing.get() {
            return self.restyle_writing();
        }
        self.loading.set(true);
        let (first, last) = self.visible_lines();
        docview::restyle_range(
            &self.buffer,
            first,
            last,
            self.cursor_line(),
            self.speller.as_ref(),
        );
        self.loading.set(false);
        self.apply_folds();
        self.show_word_count(crate::writer::word_count(&self.full_text()));
    }

    /// Restore every folded section, leaving the buffer holding the whole file.
    fn unfold_all(&self) {
        if self.folds.borrow().is_empty() {
            return;
        }
        let mut folds = std::mem::take(&mut *self.folds.borrow_mut());
        // Descending offset, so each insertion leaves earlier offsets valid.
        folds.sort_by_key(|f| std::cmp::Reverse(self.buffer.iter_at_mark(&f.mark).offset()));
        self.loading.set(true);
        self.buffer.begin_irreversible_action();
        for f in folds {
            let mut at = self.buffer.iter_at_mark(&f.mark);
            self.buffer.insert(&mut at, &f.text);
            self.buffer.delete_mark(&f.mark);
        }
        self.buffer.end_irreversible_action();
        self.loading.set(false);
    }

    /// Make the buffer match what is collapsed: unfold everything, then lift out
    /// each collapsed section's contents. Folding wholesale rather than
    /// incrementally keeps nesting trivial -- a collapsed section inside another
    /// collapsed section is simply never folded separately.
    fn apply_folds(&self) {
        // A sermon has no sections to close.
        if self.writing.get() {
            return;
        }
        self.unfold_all();

        // Anything with content under it may fold: the gutter triangle beside
        // the heading is always there to reopen it, which is what makes this
        // safe now where it was not before.
        let doc = self.doc.borrow();
        let collapsed: Vec<NodePath> = self
            .dstate
            .borrow()
            .collapsed
            .iter()
            .filter_map(|k| parse_path_key(k))
            .filter(|p| doc.get(p).map(Self::foldable).unwrap_or(false))
            .collect();
        drop(doc);
        let outermost: Vec<&NodePath> = collapsed
            .iter()
            .filter(|p| !collapsed.iter().any(|q| q.len() < p.len() && p.starts_with(q)))
            .collect();

        let text = self.text();
        // Parse once for the whole pass: buffer_line_for parses on every call,
        // which turned folding into one full parse per folded section.
        let walk_order = parse::parse(&text);
        let walk = walk_order.walk();
        let heads = docview::heading_lines(&text);
        let mut ranges: Vec<(usize, usize)> = outermost
            .iter()
            .filter_map(|p| {
                let idx = walk.iter().position(|(q, _)| q == *p)?;
                heads.get(idx).map(|&l| docview::section_range(&text, l))
            })
            .collect();
        // Descending, so each deletion leaves earlier line numbers valid.
        ranges.sort_by_key(|&(s, _)| std::cmp::Reverse(s));

        if ranges.is_empty() {
            // begin_irreversible_action clears the whole undo history, and this
            // runs on every restyle. Calling it when there is nothing to fold
            // wiped undo several times a second.
            docview::restyle_range(
                &self.buffer,
                0,
                i32::MAX,
                self.cursor_line(),
                self.speller.as_ref(),
            );
            self.queue_gutter();
            return;
        }
        self.loading.set(true);
        self.buffer.begin_irreversible_action();
        for (start, end) in ranges {
            // Whole lines only, from the one after the heading. Starting at the
            // end of the heading line would swallow its newline and weld the
            // next heading onto it.
            let Some(mut from) = self.buffer.iter_at_line(start as i32 + 1) else { continue };
            let mut to = match self.buffer.iter_at_line(end as i32) {
                Some(i) => i,
                None => self.buffer.end_iter(),
            };
            if from >= to {
                continue;
            }
            let lifted = self.buffer.text(&from, &to, true).to_string();
            let mark = self.buffer.create_mark(None, &from, true);
            self.buffer.delete(&mut from, &mut to);
            self.folds.borrow_mut().push(Fold { mark, text: lifted });
        }
        self.buffer.end_irreversible_action();
        self.loading.set(false);
        let (first, last) = self.visible_lines();
        docview::restyle_range(
            &self.buffer,
            first,
            last,
            self.cursor_line(),
            self.speller.as_ref(),
        );
        self.queue_gutter();
    }

    /// Drop fold state that no longer names a section.
    ///
    /// An empty toggle may be closed like any other: every heading carries a
    /// triangle now, so nothing can be closed with no way to reopen it. Only
    /// keys whose section has gone are dropped.
    fn prune_collapsed(&self) {
        let doc = self.doc.borrow();
        let before = self.dstate.borrow().collapsed.len();
        self.dstate.borrow_mut().collapsed.retain(|k| {
            parse_path_key(k).map(|p| doc.get(&p).is_some()).unwrap_or(false)
        });
        if self.dstate.borrow().collapsed.len() != before {
            self.dirty_state.set(true);
        }
    }

    /// The whole file, with folded sections spliced back in. Everything that
    /// reads the document -- saving, re-parsing -- goes through this, never the
    /// buffer directly, or folded text would be lost.
    fn full_text(&self) -> String {
        let mut text = self.text();
        let folds = self.folds.borrow();
        if folds.is_empty() {
            return text;
        }
        let mut parked: Vec<(usize, &str)> = folds
            .iter()
            .map(|f| (self.buffer.iter_at_mark(&f.mark).offset() as usize, f.text.as_str()))
            .collect();
        parked.sort_by_key(|&(o, _)| std::cmp::Reverse(o));
        for (chars, chunk) in parked {
            let byte = text
                .char_indices()
                .nth(chars)
                .map(|(b, _)| b)
                .unwrap_or(text.len());
            text.insert_str(byte, chunk);
        }
        text
    }

    /// Which buffer line a section's heading is on right now. Parsed from the
    /// buffer rather than the full text because folding removes a section's
    /// contents but keeps its heading, so every still-visible node keeps the
    /// same path in both.
    fn buffer_line_for(&self, path: &[usize]) -> Option<usize> {
        let text = self.text();
        let idx = parse::parse(&text).walk().iter().position(|(p, _)| p == path)?;
        docview::heading_lines(&text).get(idx).copied()
    }

    /// The document a sidebar row stands for, if it stands for one: group
    /// headers and the empty-library notice do not.
    fn path_for_row(&self, row: &gtk::ListBoxRow) -> Option<PathBuf> {
        let index = row.index();
        if index < 0 {
            return None;
        }
        self.lib_paths.borrow().get(index as usize).cloned().flatten()
    }

    fn path_at_index(&self, index: usize) -> Option<NodePath> {
        self.doc.borrow().walk().get(index).map(|(p, _)| p.clone())
    }

    // ---- structure ---------------------------------------------------------

    /// Re-parse the buffer and rebuild the outline. Expansion is restored from
    /// stored state, so folding survives editing.
    fn refresh_structure(&self) {
        let text = self.full_text();
        *self.doc.borrow_mut() = parse::parse(&text);
        self.prune_collapsed();
        self.rebuild_tree();
        self.apply_folds();
    }

    fn rebuild_tree(&self) {
        self.loading.set(true);
        self.root_store.remove_all();
        {
            let d = self.doc.borrow();
            for (i, n) in d.roots.iter().enumerate() {
                self.root_store
                    .append(&NodeObject::new(vec![i], &n.title, !n.children.is_empty()));
            }
        }
        self.apply_expansion();
        // A rebuilt list has nothing selected. Put the highlight back on the
        // section it was on, or it goes out every time the text is re-read.
        let row = self.selected.borrow().as_ref().and_then(|p| self.find_row(p));
        if let Some(row) = row {
            self.selection.set_selected(row);
        }
        self.loading.set(false);
    }

    fn apply_expansion(&self) {
        let collapsed = self.dstate.borrow().collapsed.clone();
        let mut i = 0;
        while i < self.tree.n_items() {
            if let Some(row) = self.tree.row(i) {
                if row.is_expandable() {
                    if let Some(obj) = row.item().and_downcast::<NodeObject>() {
                        let want = !collapsed.contains(&path_key(&obj.path()));
                        if row.is_expanded() != want {
                            row.set_expanded(want);
                        }
                    }
                }
            }
            i += 1;
        }
    }

    fn find_row(&self, path: &[usize]) -> Option<u32> {
        (0..self.tree.n_items()).find(|&i| {
            self.tree
                .row(i)
                .and_then(|r| r.item())
                .and_downcast::<NodeObject>()
                .map(|o| o.path() == path)
                .unwrap_or(false)
        })
    }

    // ---- navigation --------------------------------------------------------

    fn on_outline_selected(&self) {
        if self.loading.get() {
            return;
        }
        let Some(row) = self.selection.selected_item().and_downcast::<gtk::TreeListRow>() else {
            return;
        };
        let Some(obj) = row.item().and_downcast::<NodeObject>() else { return };
        let path = obj.path();
        *self.selected.borrow_mut() = Some(path.clone());
        self.dstate.borrow_mut().selected = Some(path_key(&path));
        self.dirty_state.set(true);
        self.scroll_to(&path);
    }

    /// Bring a section's heading to the top of the view without moving focus.
    fn scroll_to(&self, path: &[usize]) {
        let Some(line) = self.buffer_line_for(path) else { return };
        let Some(iter) = self.buffer.iter_at_line(line as i32) else { return };
        self.view.scroll_to_iter(&mut iter.clone(), 0.0, true, 0.0, 0.08);
    }

    /// Follow the cursor: highlight whichever section it is sitting in.
    fn sync_outline_to_cursor(&self) {
        let Some((_, path)) = self.toggle_at_line(self.cursor_line() as usize) else { return };
        // Compared against the row actually highlighted, not the path last
        // remembered: rebuilding the outline drops its selection, and the
        // cursor is still in the same section afterwards.
        let row = self.find_row(&path);
        *self.selected.borrow_mut() = Some(path);
        if let Some(row) = row.filter(|&r| self.selection.selected() != r) {
            self.loading.set(true);
            self.selection.set_selected(row);
            self.loading.set(false);
        }
    }

    /// Put the text cursor at the end of a section's heading and focus it.
    fn put_cursor_at(&self, path: &[usize]) {
        let Some(line) = self.buffer_line_for(path) else { return };
        let Some(mut iter) = self.buffer.iter_at_line(line as i32) else { return };
        if !iter.ends_line() {
            iter.forward_to_line_end();
        }
        self.buffer.place_cursor(&iter);
        // Only as far as it takes to show the line: restructuring a section
        // already on screen should not move the page under the reader.
        self.view.scroll_to_iter(&mut iter.clone(), 0.1, false, 0.0, 0.0);
        self.focus_document();
    }

    fn focus_document(&self) {
        self.view.grab_focus();
    }

    fn focus_outline(&self) {
        self.list.grab_focus();
    }

    fn selected_row(&self) -> Option<gtk::TreeListRow> {
        let i = self.selection.selected();
        if i == gtk::INVALID_LIST_POSITION {
            return None;
        }
        self.tree.row(i)
    }

    fn set_expanded(&self, expand: bool) -> bool {
        match self.selected_row() {
            Some(row) if row.is_expandable() && row.is_expanded() != expand => {
                row.set_expanded(expand);
                true
            }
            _ => false,
        }
    }

    fn collapse_or_parent(&self) {
        if self.set_expanded(false) {
            return;
        }
        // A section with text but no subsections has no expander in the outline,
        // yet it still has something to fold.
        let here = self.selected.borrow().clone();
        if let Some(p) = here.as_ref() {
            let key = path_key(p);
            if self.is_foldable(p) && !self.dstate.borrow().collapsed.contains(&key) {
                self.toggle_fold(p);
                return;
            }
        }
        if let Some(p) = here.filter(|p| p.len() > 1) {
            self.select_path(&p[..p.len() - 1]);
        }
    }

    fn expand_or_child(&self) {
        if self.set_expanded(true) {
            return;
        }
        let here = self.selected.borrow().clone();
        if let Some(p) = here.as_ref() {
            let key = path_key(p);
            if self.dstate.borrow().collapsed.contains(&key) {
                self.toggle_fold(p);
                return;
            }
        }
        let child = self.selected.borrow().clone().and_then(|p| {
            let has = self.doc.borrow().get(&p).map(|n| !n.children.is_empty()).unwrap_or(false);
            has.then(|| {
                let mut c = p.clone();
                c.push(0);
                c
            })
        });
        if let Some(c) = child {
            self.select_path(&c);
        }
    }

    fn select_path(&self, path: &[usize]) {
        self.loading.set(true);
        for depth in 1..path.len() {
            if let Some(row) = self.find_row(&path[..depth]).and_then(|i| self.tree.row(i)) {
                if row.is_expandable() && !row.is_expanded() {
                    row.set_expanded(true);
                }
            }
        }
        self.loading.set(false);
        if let Some(i) = self.find_row(path) {
            self.selection.set_selected(i);
            *self.selected.borrow_mut() = Some(path.to_vec());
            self.list.scroll_to(i, gtk::ListScrollFlags::NONE, None);
            self.dstate.borrow_mut().selected = Some(path_key(path));
            self.dirty_state.set(true);
            self.list.grab_focus();
        }
    }

    // ---- editing -----------------------------------------------------------

    /// Structural commands work on the parsed document and re-render the buffer.
    /// Plain typing never goes through here, so the cost is paid only on the
    /// rare restructuring keystroke.
    /// Run a structural command without leaving the document. `run` hands focus
    /// to the outline, which is right when the command came from there and
    /// wrong when it came from the text.
    fn apply_cmd_in_document(self: &Rc<Self>, cmd: Cmd) {
        // The section the cursor is in right now, not the one the outline last
        // caught up with: straight after Enter makes a toggle, Tab has to nest
        // that toggle and not the one above it.
        if let Some((_, here)) = self.toggle_at_line(self.cursor_line() as usize) {
            *self.selected.borrow_mut() = Some(here);
        }
        self.apply_cmd(cmd);
        let landed = self.selected.borrow().clone();
        if let Some(p) = landed {
            self.put_cursor_at(&p);
        }
    }

    fn apply_cmd(self: &Rc<Self>, cmd: Cmd) {
        let at = self.selected.borrow().clone();
        if cmd.is_destructive() && self.needs_confirmation(at.as_deref()) {
            self.confirm_delete(at);
            return;
        }
        self.run(cmd, at);
    }

    fn run(&self, cmd: Cmd, at: Option<NodePath>) {
        // What was typed before this is a step of its own.
        self.history_note(false);
        // Restructuring rewrites the whole buffer from the full document.
        self.unfold_all();
        let mut doc = parse::parse(&self.text());
        // Closed toggles are remembered by path, and a command renumbers the
        // paths. Each section carries its own state through instead.
        for key in self.dstate.borrow().collapsed.iter() {
            if let Some(node) = parse_path_key(key).and_then(|p| doc.get_mut(&p)) {
                node.folded = true;
            }
        }
        let Some(out) = edit::apply(&mut doc, at.as_deref(), cmd) else {
            // Nothing happened, but the buffer was unfolded to find that out.
            self.apply_folds();
            return;
        };
        if let Some(node) = out.lifted {
            *self.clipboard.borrow_mut() = Some(node);
        }

        let select = match out.select {
            Some(p) => p,
            None => doc.push_root(crate::model::Node::new("")),
        };
        // Whatever the selection landed in opens, as it does in Notion when a
        // block is nested into a closed toggle: it must not vanish from view.
        for depth in 1..select.len() {
            if let Some(node) = doc.get_mut(&select[..depth]) {
                node.folded = false;
            }
        }
        self.dstate.borrow_mut().collapsed = doc
            .walk()
            .iter()
            .filter(|(_, n)| n.folded)
            .map(|(p, _)| path_key(p))
            .collect();
        self.dirty_state.set(true);
        self.set_text(&parse::serialize(&doc));
        *self.doc.borrow_mut() = doc;
        self.rebuild_tree();
        self.apply_folds();
        self.dirty_doc.set(true);
        // And so is this: two sections moved one after the other are taken
        // back one at a time.
        self.history_dirty.set(true);
        self.history_note(true);

        if out.focus_title {
            // A fresh section: land the cursor where its name goes.
            self.select_path(&select);
            self.put_cursor_at(&select);
        } else {
            self.select_path(&select);
            self.scroll_to(&select);
        }
    }

    fn set_text(&self, text: &str) {
        self.loading.set(true);
        // Replacing the buffer invalidates every parked fold. Their marks
        // collapse to the start, and `text` already contains everything, so
        // keeping them would splice each folded section in a second time at the
        // top of the file -- which is exactly what corrupted a document.
        self.folds.borrow_mut().clear();
        self.buffer.set_text(text);
        if self.writing.get() {
            self.restyle_writing();
        } else {
            docview::restyle(&self.buffer);
        }
        self.loading.set(false);
    }

    fn needs_confirmation(&self, at: Option<&[usize]>) -> bool {
        let Some(p) = at else { return false };
        let d = self.doc.borrow();
        d.get(p)
            .map(|n| !n.children.is_empty() || !n.body.trim().is_empty())
            .unwrap_or(false)
    }

    fn confirm_delete(self: &Rc<Self>, at: Option<NodePath>) {
        let Some(p) = at.clone() else { return };
        let (title, kids, has_body) = {
            let d = self.doc.borrow();
            match d.get(&p) {
                Some(n) => (
                    n.title.trim().to_string(),
                    count_descendants(n),
                    !n.body.trim().is_empty(),
                ),
                None => return,
            }
        };
        let heading = if title.is_empty() {
            "Delete this untitled section?".to_string()
        } else {
            format!("Delete \u{201c}{title}\u{201d}?")
        };
        let mut detail = String::new();
        if kids > 0 {
            detail.push_str(&format!(
                "{kids} section{} beneath it will go too",
                if kids == 1 { "" } else { "s" }
            ));
        }
        if has_body {
            if !detail.is_empty() {
                detail.push_str(", and ");
            }
            detail.push_str("its text will be deleted");
        }
        if detail.is_empty() {
            detail.push_str("This cannot be undone");
        }
        detail.push('.');

        let dlg = adw::AlertDialog::new(Some(&heading), Some(&detail));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("delete", "Delete");
        dlg.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
        dlg.set_default_response(Some("cancel"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        dlg.connect_response(None, move |_, resp| {
            if resp == "delete" {
                me.run(Cmd::Delete, at.clone());
            }
        });
        dlg.present(Some(&self.window));
    }

    // ---- documents ---------------------------------------------------------

    pub fn open(&self, path: &PathBuf) {
        self.dismiss_removal_offer();
        self.set_writing(None);
        *self.history.borrow_mut() = None;
        // Whatever is open goes to disk first, whichever kind is arriving:
        // autosave is on a timer, so switching can otherwise outrun it.
        if self.path.borrow().is_some() {
            self.save_doc();
            self.save_state();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
        }
        match library::kind_of(path) {
            Some(library::Kind::Interlinear) => {
                self.open_interlinear(path);
                return;
            }
            Some(library::Kind::Diagram) => {
                self.open_diagram(path);
                return;
            }
            _ => {}
        }

        let src = std::fs::read_to_string(path).unwrap_or_default();
        *self.sheet.borrow_mut() = None;
        self.canvas.clear();
        self.to_diagram.set_visible(false);
        self.to_sheet.set_visible(false);
        self.rows_btn.set_visible(false);
        self.step_btn.set_active(false);
        self.step_btn.set_visible(false);
        self.related_btn.set_visible(true);
        *self.path.borrow_mut() = Some(path.clone());
        self.sync_details_bar();
        // A sermon is written as a page, not worked as an outline.
        let sermon = passage::is_main(path);
        self.set_writing(passage::folder_of(path).filter(|_| sermon).as_deref());
        self.fold_btn.set_visible(!self.writing.get());
        *self.dstate.borrow_mut() = state::load_doc_state(path);
        *self.selected.borrow_mut() = None;
        self.set_text(&src);
        if !self.writing.get() {
            self.head_outline(path, &src);
        }
        *self.doc.borrow_mut() = parse::parse(&src);
        self.prune_collapsed();

        let title = self.doc.borrow().title.clone().unwrap_or_else(|| library::title_of(path));
        self.wtitle.set_title(&title);
        self.wtitle.set_subtitle(&self.pretty(path));
        self.wtitle.remove_css_class("oma-error");
        self.window.set_title(Some(&format!("{title} — Omaverse")));
        self.stack.set_visible_child_name("doc");

        self.rebuild_tree();
        self.apply_folds();
        self.queue_gutter();
        // An outline keeps its own history; a sermon's page keeps the text
        // view's, which nothing there disturbs.
        *self.history.borrow_mut() = (!self.writing.get()).then(|| {
            crate::history::History::new(crate::history::Moment {
                text: src.clone(),
                collapsed: self.dstate.borrow().collapsed.clone(),
            })
        });
        self.history_dirty.set(false);

        self.record_stamp(path);
        self.conflict.set(false);
        self.conflict_asked.set(false);
        state::push_recent(&mut self.recent.borrow_mut(), path);
        self.save_window_state();

        let remembered = self
            .dstate
            .borrow()
            .selected
            .clone()
            .and_then(|k| parse_path_key(&k))
            .filter(|p| self.doc.borrow().get(p).is_some());
        match remembered {
            Some(p) => {
                self.select_path(&p);
                self.scroll_to(&p);
            }
            None if !self.doc.borrow().is_empty() => self.select_path(&[0]),
            None => self.focus_document(),
        }
    }

    /// Everything Omaverse can open, then each kind on its own.
    fn md_filters() -> (gio::ListStore, gtk::FileFilter) {
        let any = gtk::FileFilter::new();
        any.set_name(Some("Omaverse documents"));
        any.add_suffix("md");
        any.add_suffix("toml");
        let md = gtk::FileFilter::new();
        md.set_name(Some("Outlines"));
        md.add_suffix("md");
        let toml = gtk::FileFilter::new();
        toml.set_name(Some("Interlinears and diagrams"));
        toml.add_suffix("toml");
        let all = gtk::FileFilter::new();
        all.set_name(Some("All files"));
        all.add_pattern("*");
        let store = gio::ListStore::new::<gtk::FileFilter>();
        store.append(&any);
        store.append(&md);
        store.append(&toml);
        store.append(&all);
        (store, any)
    }

    fn chooser_start_dir(&self) -> gio::File {
        let dir = self.cfg.borrow().outline_dir.clone();
        let dir = &dir;
        if !dir.exists() {
            let _ = std::fs::create_dir_all(dir);
        }
        let start = if dir.exists() {
            dir.clone()
        } else {
            self.path
                .borrow()
                .clone()
                .and_then(|p| p.parent().map(|q| q.to_path_buf()))
                .unwrap_or_else(state::home)
        };
        gio::File::for_path(start)
    }

    fn new_outline(self: &Rc<Self>) {
        let (filters, default) = Self::md_filters();
        let dialog = gtk::FileDialog::builder()
            .title("New outline")
            .accept_label("Create")
            .initial_folder(&self.chooser_start_dir())
            .initial_name("Untitled.md")
            .filters(&filters)
            .default_filter(&default)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                me.create_outline_at(&path);
            }
        });
    }

    // ---- books and passages ----------------------------------------------

    /// Start a book: a folder of its own with the outline of the whole book in
    /// it, which is where every passage worked on later will be kept.
    fn new_book(self: &Rc<Self>) {
        let name = gtk::Entry::builder()
            .placeholder_text("Book — e.g. Genesis, or 1 Thessalonians")
            .activates_default(true)
            .build();
        name.set_size_request(320, -1);
        let dlg = adw::AlertDialog::new(
            Some("New book"),
            Some("Outline the whole book first. Each passage you work on is kept beside it."),
        );
        dlg.set_extra_child(Some(&name));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("create", "Create");
        dlg.set_response_appearance("create", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("create"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            let book = name.text().trim().to_string();
            // A name is one folder, never a path to somewhere else.
            if answer != "create" || book.is_empty() || book.contains(std::path::is_separator) {
                return;
            }
            let dir = me.cfg.borrow().outline_dir.join(&book);
            me.create_outline_at(&dir.join(format!("{book}.md")));
        });
        dlg.present(Some(&self.window));
    }

    /// The folder a new passage goes in: the book the open document belongs
    /// to, or failing that a folder named for the book in the reference.
    fn book_folder(&self, book: Option<&str>) -> PathBuf {
        let root = self.cfg.borrow().outline_dir.clone();
        let open = self.path.borrow().clone();
        let beside = open.as_deref().and_then(|p| {
            // From inside a passage, its book is one folder further up.
            let dir = match passage::folder_of(p) {
                Some(passage) => passage.parent()?.to_path_buf(),
                None => p.parent()?.to_path_buf(),
            };
            (dir != root && dir.starts_with(&root)).then_some(dir)
        });
        beside.unwrap_or_else(|| root.join(book.unwrap_or("Passages")))
    }

    /// The book the open outline is about: its folder's name when it has a
    /// folder of its own, and otherwise its title.
    fn book_name(&self) -> Option<String> {
        let root = self.cfg.borrow().outline_dir.clone();
        let folder = self.path.borrow().as_deref().and_then(|p| {
            let dir = p.parent()?;
            (dir != root && dir.starts_with(&root))
                .then(|| dir.file_name().map(|n| n.to_string_lossy().to_string()))
                .flatten()
        });
        folder.or_else(|| {
            let title = self.doc.borrow().title.clone()?;
            Reference::parse(&title).and_then(|r| r.book).or(Some(title))
        })
    }

    /// Begin detailed work on some verses of the book: name them, and a place
    /// is made in the Library for everything that follows. Started from a
    /// section of the outline, its verses and its name are already filled in;
    /// both can be changed, because a sermon does not always keep to one
    /// section.
    fn work_on_passage(self: &Rc<Self>) {
        if self.sheet.borrow().is_some() || self.canvas.is_open() || self.path.borrow().is_none() {
            self.wtitle.set_subtitle("Open the book's outline first — a passage starts from it");
            return;
        }
        let title = self.section_title().unwrap_or_default();
        let named = crate::reference::in_title(&title);
        let mut verses = self.current_reference();
        if let Some(r) = verses.as_mut() {
            if let Some(book) = self.book_name() {
                r.book = Some(book);
            }
        }
        let name = named.map(|(_, name)| name).unwrap_or(title);

        let reference = gtk::Entry::builder()
            .placeholder_text("Verses — e.g. Genesis 18:1-33")
            .activates_default(true)
            .build();
        match &verses {
            Some(r) => reference.set_text(&r.to_string()),
            None => {
                if let Some(book) = self.book_name() {
                    reference.set_text(&format!("{book} "));
                }
            }
        }
        let called = gtk::Entry::builder()
            .placeholder_text("What it is called — optional")
            .activates_default(true)
            .text(name)
            .build();
        let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
        column.set_size_request(380, -1);
        column.append(&reference);
        column.append(&called);

        let dlg = adw::AlertDialog::new(
            Some("Work on a passage"),
            Some("Its interlinears, diagrams, notes and sermon are kept together under these verses."),
        );
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("create", "Start");
        dlg.set_response_appearance("create", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("create"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer == "create" {
                me.create_passage(reference.text().trim(), called.text().trim());
            }
        });
        dlg.present(Some(&self.window));
    }

    /// Every kind of teaching the Library already holds, for offering again.
    fn kinds_in_use(&self) -> Vec<String> {
        let mut kinds: Vec<String> = Vec::new();
        for group in library::scan(&self.cfg.borrow().outline_dir) {
            for worked in &group.passages {
                if let Some(form) = &worked.passage.form {
                    if !kinds.contains(form) {
                        kinds.push(form.clone());
                    }
                }
            }
        }
        kinds
    }

    /// Begin a sermon, a study, or any other teaching, without an outline
    /// to begin it from: say what kind it is, what it is on, and what it is
    /// called. On a passage it goes under that passage's book; on none, or
    /// on several, it goes with the topical teaching.
    fn new_teaching(self: &Rc<Self>) {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
        column.set_size_request(400, -1);
        let (kind_box, kind) = crate::sermons::kind_picker(passage::FORMS[1], &self.kinds_in_use());
        column.append(&kind_box);
        let reference = gtk::Entry::builder()
            .placeholder_text("Passage — Genesis 18:1-33. Leave empty for a topic")
            .activates_default(true)
            .build();
        let called = gtk::Entry::builder()
            .placeholder_text("What it is called — needed where there is no one passage")
            .activates_default(true)
            .build();
        column.append(&reference);
        column.append(&called);

        let dlg = adw::AlertDialog::new(
            Some("New sermon or study"),
            Some("It is given a place in the Library with its notes, and shows in the manager. Interlinears and diagrams can be added to it, and need not be."),
        );
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("create", "Start");
        dlg.set_response_appearance("create", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("create"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer == "create" {
                me.create_teaching(&kind(), reference.text().trim(), called.text().trim());
            }
        });
        dlg.present(Some(&self.window));
    }

    fn create_teaching(&self, kind: &str, reference: &str, title: &str) {
        match self.place_teaching(kind, reference, title) {
            Some((_, true)) => {
                self.refresh_library();
                self.toasts.add_toast(adw::Toast::new("That is already in the Library"));
            }
            Some((dir, false)) => {
                self.sermons.refresh();
                self.create_piece(&dir, Piece::Sermon);
            }
            None => {}
        }
    }

    /// Find or make the folder for teaching of this kind on this passage,
    /// or called this. Says where it is, and whether it was there already.
    fn place_teaching(&self, kind: &str, reference: &str, title: &str) -> Option<(PathBuf, bool)> {
        let form = passage::read_form(kind);
        let root = self.cfg.borrow().outline_dir.clone();
        // One passage with its book named is filed under that book. Anything
        // else -- no passage, several, or one that cannot be read as verses
        // -- is filed by what it is called.
        let verses = Reference::parse(reference).filter(|r| r.book.is_some());
        let (dir, kept) = match &verses {
            Some(verses) => {
                let book = verses.book.clone().unwrap_or_default();
                (root.join(book).join(passage::folder_for(verses, form.as_deref())), verses.to_string())
            }
            None if title.is_empty() => {
                self.toasts.add_toast(adw::Toast::new(
                    "Give it a passage with its book, like Genesis 18:1-33, or say what it is called",
                ));
                return None;
            }
            None => (root.join(passage::TOPICAL).join(passage::tidy_name(title)), reference.to_string()),
        };
        let manifest = dir.join(passage::MANIFEST);
        if manifest.is_file() {
            return Some((dir, true));
        }
        let mut made = Passage::new(kept, Some(title.to_string()));
        made.form = form;
        if let Err(e) = crate::atomic_write(&manifest, made.to_toml().as_bytes()) {
            eprintln!("omaverse: could not create {}: {e}", manifest.display());
            self.toasts.add_toast(adw::Toast::new(&format!("Could not start it — {e}")));
            return None;
        }
        Some((dir, false))
    }

    /// Give a sermon kept in the manager alone its place in the Library: a
    /// folder and a page, carrying its day and the rest. Where the Library
    /// already has that passage -- it was begun there afterwards -- the two
    /// become one, the day going to the one in the Library.
    fn adopt(&self, entry: &crate::sermons::Entry) {
        let Some((dir, existed)) = self.place_teaching(&entry.form, &entry.passage, &entry.title) else { return };
        let Some(mut found) = Passage::load(&dir) else { return };
        found.take_in(&entry.date, &entry.place, &entry.series, &entry.ot_reading, &entry.nt_reading, &entry.tags);
        if let Err(e) = found.save(&dir) {
            eprintln!("omaverse: could not save {}: {e}", dir.display());
            self.toasts.add_toast(adw::Toast::new(&format!("Could not move it — {e}")));
            return;
        }
        self.sermons.forget(entry);
        self.create_piece(&dir, Piece::Sermon);
        let said = match existed {
            true => format!("Joined to {}, which was already in the Library", found.name()),
            false => format!("{} is now in the Library", found.name()),
        };
        self.toasts.add_toast(adw::Toast::new(&said));
    }

    fn create_passage(&self, reference: &str, title: &str) {
        let Some(verses) = Reference::parse(reference) else {
            self.toasts.add_toast(adw::Toast::new(&format!(
                "“{reference}” is not a passage — write it like Genesis 18:1-33"
            )));
            return;
        };
        let dir = self.book_folder(verses.book.as_deref()).join(passage::folder_name(&verses));
        let manifest = dir.join(passage::MANIFEST);
        // Starting a passage twice finds the one already there.
        if manifest.is_file() {
            self.refresh_library();
            self.toasts.add_toast(adw::Toast::new(&format!("{verses} is already in the Library")));
            return;
        }
        let made = Passage::new(verses.to_string(), Some(title.to_string()));
        if let Err(e) = crate::atomic_write(&manifest, made.to_toml().as_bytes()) {
            eprintln!("omaverse: could not create {}: {e}", manifest.display());
            self.toasts.add_toast(adw::Toast::new(&format!("Could not start the passage — {e}")));
            return;
        }
        self.refresh_library();
        self.toasts.add_toast(adw::Toast::new(&format!(
            "{verses} is in the Library — add to it with the + beside it"
        )));
    }

    /// Open a passage's notes or its sermon, making it first if this is the
    /// first time. Both are ordinary Markdown, written like any outline.
    fn create_piece(&self, dir: &Path, piece: Piece) {
        // The sermon's place is taken by whatever the teaching is: a study
        // has its study where a sermon has its sermon.
        let path = match piece {
            Piece::Sermon => passage::main_file(dir),
            _ => dir.join(piece.file_name()),
        };
        if !path.exists() {
            let label = passage::piece_label(&path);
            let title = match Passage::load(dir) {
                Some(p) => format!("{} — {label}", p.name()),
                None => label,
            };
            let d = Document { title: Some(title), ..Default::default() };
            if let Err(e) = crate::atomic_write(&path, parse::serialize(&d).as_bytes()) {
                eprintln!("omaverse: could not create {}: {e}", path.display());
                self.toasts.add_toast(adw::Toast::new(&format!("Could not create — {e}")));
                return;
            }
        }
        self.refresh_library();
        self.open(&path);
        self.focus_document();
    }

    /// Start a sheet: say what passage it is, in what language, and paste the
    /// text in. Pasting here rather than afterwards is the point -- the words
    /// have to exist before there is anything to annotate.
    ///
    /// Given a passage folder -- or with a document from one already open --
    /// the sheet belongs to that passage: the verses are filled in, and it is
    /// saved there under its language without asking where.
    fn new_interlinear(self: &Rc<Self>, into: Option<PathBuf>) {
        let into = into.or_else(|| self.path.borrow().as_deref().and_then(passage::folder_of));
        let home = into.as_ref().and_then(|dir| Passage::load(dir).map(|p| (dir.clone(), p)));

        let reference = gtk::Entry::builder()
            .placeholder_text("Passage — e.g. Jude 4, or Romans 8:1-4")
            .build();
        if let Some((_, passage)) = &home {
            reference.set_text(&passage.reference);
        }

        let language = gtk::DropDown::from_strings(&["Greek", "Hebrew", "Other"]);
        // With the Greek already done, the one being started is the Hebrew.
        if let Some((dir, _)) = &home {
            let done = |l| dir.join(Piece::Interlinear(l).file_name()).exists();
            use crate::interlinear::Language::{Greek, Hebrew};
            if done(Greek) && !done(Hebrew) {
                language.set_selected(1);
            }
        }
        // An Old Testament passage with neither sheet yet starts with the
        // Hebrew, which is the one that can be looked up.
        if let Some((dir, passage)) = &home {
            use crate::interlinear::Language::{Greek, Hebrew};
            let none_yet = [Greek, Hebrew]
                .iter()
                .all(|l| !dir.join(Piece::Interlinear(*l).file_name()).exists());
            if none_yet && source::lookup(&passage.reference, Hebrew).is_ok() {
                language.set_selected(1);
            }
        }
        let language_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let language_label = gtk::Label::new(Some("Language"));
        language_label.set_halign(gtk::Align::Start);
        language_row.append(&language_label);
        language.set_hexpand(true);
        language_row.append(&language);

        let passage = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::Word)
            .accepts_tab(false)
            .top_margin(6)
            .bottom_margin(6)
            .left_margin(6)
            .right_margin(6)
            .build();
        passage.add_css_class("oma-word-entry");
        let passage_box = gtk::ScrolledWindow::builder()
            .min_content_height(120)
            .max_content_height(260)
            .propagate_natural_height(true)
            .child(&passage)
            .build();
        passage_box.add_css_class("card");

        let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
        column.set_size_request(420, -1);
        column.append(&reference);
        column.append(&language_row);
        let hint = gtk::Label::new(None);
        hint.add_css_class("dim-label");
        hint.set_halign(gtk::Align::Start);
        hint.set_xalign(0.0);
        hint.set_wrap(true);
        hint.set_max_width_chars(48);
        column.append(&hint);
        column.append(&passage_box);

        // Say, as the passage and language are chosen, whether the words can
        // be looked up or have to be pasted, so Create holds no surprise.
        let chosen_language = {
            let language = language.clone();
            move || {
                crate::interlinear::Language::of(
                    &language
                        .selected_item()
                        .and_then(|i| i.downcast::<gtk::StringObject>().ok())
                        .map(|s| s.string().to_string())
                        .unwrap_or_default(),
                )
            }
        };
        let say = {
            let hint = hint.clone();
            let reference = reference.clone();
            let chosen_language = chosen_language.clone();
            move || {
                let said = match source::lookup(&reference.text(), chosen_language()) {
                    Ok(found) if found.part.local().exists() => format!(
                        "Leave this empty to fill in the words from the {}, or paste your own",
                        found.part.describe()
                    ),
                    Ok(found) => format!(
                        "Leave this empty to fill in the words from the {} — fetched once, {} MB — or paste your own{}",
                        found.part.describe(),
                        found.part.megabytes,
                        found.part.asks()
                    ),
                    Err(why) => why.explain(),
                };
                hint.set_text(&said);
            }
        };
        say();
        {
            let say = say.clone();
            reference.connect_changed(move |_| say());
        }
        {
            let say = say.clone();
            language.connect_selected_notify(move |_| say());
        }

        let dlg = adw::AlertDialog::new(Some("New interlinear"), None);
        if let Some((_, passage)) = &home {
            dlg.set_body(&format!(
                "Kept with {}, under its language. A passage can hold one in Hebrew and one in Greek.",
                passage.reference
            ));
        }
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("create", "Create");
        dlg.set_response_appearance("create", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("create"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer != "create" {
                return;
            }
            let reference = reference.text().to_string().trim().to_string();
            if reference.is_empty() {
                return;
            }
            let language = chosen_language();
            let buffer = passage.buffer();
            let (start, end) = buffer.bounds();
            let text = buffer.text(&start, &end, false).to_string();
            let place = {
                let me = me.clone();
                let dir = home.as_ref().map(|(dir, _)| dir.clone());
                move |sheet: Interlinear| match &dir {
                    Some(dir) => {
                        let path = dir.join(Piece::Interlinear(sheet.language).file_name());
                        me.create_sheet_at(&path, sheet);
                    }
                    None => me.choose_sheet_path(sheet),
                }
            };
            // Nothing pasted, and the passage is one that can be looked up.
            if text.trim().is_empty() {
                if let Ok(found) = source::lookup(&reference, language) {
                    me.sheet_from_source(found, reference, language, place);
                    return;
                }
            }
            let mut sheet = Interlinear::new(reference, language);
            sheet.append_text(&text);
            place(sheet);
        });
        dlg.present(Some(&self.window));
    }

    /// Where the sheet goes. The same chooser as a new outline, so one habit
    /// covers both.
    fn choose_sheet_path(self: &Rc<Self>, sheet: Interlinear) {
        let safe: String = sheet
            .reference
            .chars()
            .map(|c| if std::path::is_separator(c) || c == ':' { '-' } else { c })
            .collect();
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        let toml = gtk::FileFilter::new();
        toml.set_name(Some("Interlinear"));
        toml.add_suffix("toml");
        filters.append(&toml);

        let dialog = gtk::FileDialog::builder()
            .title("New interlinear")
            .accept_label("Create")
            .initial_folder(&self.chooser_start_dir())
            .initial_name(format!("{safe}.toml"))
            .filters(&filters)
            .default_filter(&toml)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                me.create_sheet_at(&path, sheet.clone());
            }
        });
    }

    /// Build a sheet from the published text, fetching the part of it that
    /// holds this passage if it has not been fetched before.
    fn sheet_from_source(
        self: &Rc<Self>,
        found: source::Lookup,
        reference: String,
        language: crate::interlinear::Language,
        place: impl Fn(Interlinear) + 'static,
    ) {
        let local = found.part.local();
        let part = found.part;
        let build = {
            let me = self.clone();
            let local = local.clone();
            move || {
                let data = match std::fs::read_to_string(&local) {
                    Ok(data) => data,
                    Err(e) => {
                        eprintln!("omaverse: could not read {}: {e}", local.display());
                        me.toasts.add_toast(adw::Toast::new("Could not read the text — paste the passage"));
                        return;
                    }
                };
                let sheet = found.sheet(&reference, language, &data);
                if sheet.words.is_empty() {
                    // A verse that is not there, most likely: say so, and
                    // make nothing, since an empty sheet would look like one.
                    me.toasts.add_toast(adw::Toast::new(&format!(
                        "No words found for {reference} — check the verses, or paste the passage"
                    )));
                    return;
                }
                place(sheet);
            }
        };
        if local.exists() {
            build();
            return;
        }
        if self.fetching.get() {
            // The texts are on their way already; two fetches of one file
            // would write over each other.
            self.toasts.add_toast(adw::Toast::new("The texts are still being fetched — try again in a moment"));
            return;
        }

        let fetching = adw::Toast::new(&format!(
            "Fetching the {} ({} MB) — this happens once",
            part.describe(),
            part.megabytes
        ));
        fetching.set_timeout(0);
        self.toasts.add_toast(fetching.clone());
        let failed = {
            let me = self.clone();
            let fetching = fetching.clone();
            move |why: String| {
                eprintln!("omaverse: could not fetch the {}: {why}", part.describe());
                part.discard();
                fetching.dismiss();
                me.toasts.add_toast(adw::Toast::new(
                    "Could not fetch the text — check the connection, or paste the passage",
                ));
            }
        };
        if let Some(dir) = local.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Everything is fetched to one side and only then made into the
        // text, so a download that stops halfway is never mistaken for it.
        let wanted = part.downloads();
        let mut command: Vec<std::ffi::OsString> =
            ["curl", "--fail", "--silent", "--location"].iter().map(Into::into).collect();
        for (url, to) in &wanted {
            command.push("--output".into());
            command.push(to.clone().into_os_string());
            command.push(url.into());
        }
        let command: Vec<&std::ffi::OsStr> = command.iter().map(|s| s.as_os_str()).collect();
        let fetch = match gio::Subprocess::newv(&command, gio::SubprocessFlags::NONE) {
            Ok(fetch) => fetch,
            Err(e) => return failed(e.to_string()),
        };
        let running = fetch.clone();
        fetch.wait_async(gio::Cancellable::NONE, move |done| {
            if done.is_err() || !running.is_successful() {
                return failed(format!("curl left with {}", running.exit_status()));
            }
            if let Err(e) = part.assemble() {
                return failed(e.to_string());
            }
            fetching.dismiss();
            build();
        });
    }

    fn create_sheet_at(&self, chosen: &Path, sheet: Interlinear) {
        let text = chosen.to_string_lossy();
        let path = if text.ends_with(".toml") {
            chosen.to_path_buf()
        } else {
            PathBuf::from(format!("{text}.toml"))
        };
        // The same rule as outlines: never write over something already there.
        if std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
            self.refresh_library();
            self.open(&path.clone());
            self.wtitle
                .set_subtitle(&format!("{} — opened the existing sheet", self.pretty(&path)));
            return;
        }
        if let Err(e) = crate::atomic_write(&path, sheet.to_toml().as_bytes()) {
            eprintln!("omaverse: could not create {}: {e}", path.display());
            self.wtitle.set_subtitle(&format!("Could not create — {e}"));
            self.wtitle.add_css_class("oma-error");
            return;
        }
        self.refresh_library();
        self.open(&path);
    }

    fn open_dialog(self: &Rc<Self>) {
        let (filters, default) = Self::md_filters();
        let dialog = gtk::FileDialog::builder()
            .title("Open a document")
            .initial_folder(&self.chooser_start_dir())
            .filters(&filters)
            .default_filter(&default)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                me.refresh_library();
                me.open(&path);
            }
        });
    }

    fn create_outline_at(&self, chosen: &Path) {
        // Append rather than replace the extension: `with_extension` would turn
        // "1 Cor 1.1" into "1 Cor 1.md".
        let text = chosen.to_string_lossy();
        let path = if text.ends_with(".md") {
            chosen.to_path_buf()
        } else {
            PathBuf::from(format!("{text}.md"))
        };
        if std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
            self.refresh_library();
            self.open(&path);
            self.wtitle
                .set_subtitle(&format!("{} — opened the existing outline", self.pretty(&path)));
            return;
        }
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled".to_string());
        let d = Document { title: Some(name), ..Default::default() };
        if let Err(e) = crate::atomic_write(&path, parse::serialize(&d).as_bytes()) {
            eprintln!("omaverse: could not create {}: {e}", path.display());
            self.wtitle.set_subtitle(&format!("Could not create outline — {e}"));
            self.wtitle.add_css_class("oma-error");
            return;
        }
        self.refresh_library();
        self.open(&path);
        if let Some(p) = self.path_at_index(0) {
            self.put_cursor_at(&p);
        }
    }

    // ---- editing a word ----------------------------------------------------

    /// Choose which fields are written under each word. The file format has
    /// always allowed any name here; this is where you say so.
    fn edit_rows(self: &Rc<Self>, anchor: &gtk::Widget) {
        let Some(sheet) = self.sheet.borrow().clone() else { return };
        let popover = gtk::Popover::new();
        popover.set_parent(anchor);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_margin_top(10);
        column.set_margin_bottom(10);
        column.set_margin_start(10);
        column.set_margin_end(10);
        column.set_size_request(320, -1);

        let caption = gtk::Label::new(Some("Shown under each word"));
        caption.add_css_class("oma-group");
        caption.set_halign(gtk::Align::Start);
        column.append(&caption);

        let entry = gtk::Entry::builder()
            .text(sheet.rows.join(", "))
            .placeholder_text("gloss, parse")
            .build();
        column.append(&entry);

        let hint = gtk::Label::new(Some(
            "Separated by commas, in the order they appear. Any name will do — \
             gloss, lemma, parse and note are always offered when editing a word, \
             and anything else you name here becomes a field of its own.",
        ));
        hint.add_css_class("dim-label");
        hint.set_wrap(true);
        hint.set_xalign(0.0);
        hint.set_max_width_chars(40);
        column.append(&hint);

        let apply = gtk::Button::with_label("Apply");
        apply.add_css_class("suggested-action");
        apply.set_halign(gtk::Align::End);
        column.append(&apply);
        popover.set_child(Some(&column));

        let commit = {
            let me = self.clone();
            let entry = entry.clone();
            let popover = popover.clone();
            move || {
                let names: Vec<String> =
                    entry.text().split(',').map(|s| s.trim().to_string()).collect();
                me.sheet_checkpoint(None);
                {
                    let mut held = me.sheet.borrow_mut();
                    let Some(sheet) = held.as_mut() else { return };
                    sheet.set_rows(&names);
                }
                if let Some(sheet) = me.sheet.borrow().as_ref() {
                    me.grid.show(sheet);
                }
                me.dirty_doc.set(true);
                popover.popdown();
            }
        };
        {
            let commit = commit.clone();
            apply.connect_clicked(move |_| commit());
        }
        entry.connect_activate(move |_| commit());

        popover.connect_closed(|p| p.unparent());
        popover.popup();
        // Focus once the popover is up: grabbing it synchronously, before the
        // surface is mapped, closes the popover again.
        glib::idle_add_local_once(move || {
            entry.grab_focus();
        });
    }

    /// How a field's name reads as a caption: the four standard ones have
    /// settled spellings, and anything the sheet invents is shown as written.
    fn field_caption(name: &str) -> String {
        match name {
            "gloss" => "Gloss".into(),
            "lemma" => "Lemma".into(),
            "parse" => "Parsing".into(),
            "note" => "Note".into(),
            other => {
                let mut c = other.chars();
                match c.next() {
                    Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    None => String::new(),
                }
            }
        }
    }

    fn edit_word(self: &Rc<Self>, id: &str) {
        let Some(word) = self.sheet.borrow().as_ref().and_then(|s| s.word(id).cloned()) else {
            return;
        };
        let rtl = self
            .sheet
            .borrow()
            .as_ref()
            .map(|s| s.language.right_to_left())
            .unwrap_or(false);

        let popover = gtk::Popover::new();
        popover.set_parent(&self.grid.root);
        popover.set_autohide(true);
        if let Some(index) = self.grid.index_of(id) {
            if let Some(rect) = self.grid.rect_for(index) {
                popover.set_pointing_to(Some(&rect));
            }
        }

        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_margin_top(12);
        column.set_margin_bottom(12);
        column.set_margin_start(12);
        column.set_margin_end(12);
        column.set_size_request(300, -1);

        // The word itself is editable: pasted text carries punctuation and the
        // occasional join that wants correcting.
        let text = gtk::Entry::builder().text(&word.text).build();
        text.add_css_class("oma-word-entry");
        if rtl {
            text.set_direction(gtk::TextDirection::Rtl);
        }
        gtk::prelude::EditableExt::set_alignment(&text, 0.5);
        column.append(&text);
        column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

        let names = self
            .sheet
            .borrow()
            .as_ref()
            .map(|s| s.fields())
            .unwrap_or_default();
        let mut entries: Vec<(String, gtk::Entry)> = Vec::new();
        for field in names {
            let caption = gtk::Label::new(Some(&Self::field_caption(&field)));
            caption.add_css_class("oma-group");
            caption.set_halign(gtk::Align::Start);
            let entry = gtk::Entry::builder()
                .text(word.field(&field).unwrap_or(""))
                .activates_default(true)
                .hexpand(true)
                .build();
            match word.key(&field) {
                None => {
                    column.append(&caption);
                    column.append(&entry);
                }
                // The sheet knows the answer. It stays out of sight until
                // asked for, one field of one word at a time. Its place is
                // kept beside the caption all along, so showing it moves
                // nothing: a popover that changes size is closed by some
                // compositors.
                Some(answer) => {
                    let heading = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                    heading.append(&caption);
                    let said = gtk::Label::new(Some(answer));
                    said.add_css_class("oma-key");
                    said.set_hexpand(true);
                    said.set_xalign(1.0);
                    said.set_ellipsize(pango::EllipsizeMode::End);
                    said.set_opacity(0.0);
                    heading.append(&said);
                    column.append(&heading);

                    let line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                    line.append(&entry);
                    let reveal = gtk::Button::builder()
                        .icon_name("view-reveal-symbolic")
                        .tooltip_text("Show the answer")
                        .build();
                    reveal.add_css_class("flat");
                    line.append(&reveal);
                    column.append(&line);

                    let answer = answer.to_string();
                    reveal.connect_clicked(move |_| {
                        let hidden = said.opacity() == 0.0;
                        said.set_opacity(if hidden { 1.0 } else { 0.0 });
                        // A long parsing is cut short; pointing at it gives
                        // the whole of it.
                        said.set_tooltip_text(hidden.then_some(answer.as_str()));
                    });
                }
            }
            entries.push((field, entry));
        }

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let remove = gtk::Button::from_icon_name("user-trash-symbolic");
        remove.set_tooltip_text(Some("Remove this word (Delete)"));
        remove.add_css_class("flat");
        actions.append(&remove);
        let next = gtk::Button::with_label("Save and next");
        next.set_hexpand(true);
        next.set_halign(gtk::Align::End);
        let done = gtk::Button::with_label("Done");
        done.add_css_class("suggested-action");
        actions.append(&next);
        actions.append(&done);
        column.append(&actions);
        popover.set_child(Some(&column));

        let commit = {
            let me = self.clone();
            let id = id.to_string();
            let text = text.clone();
            let entries = entries.clone();
            move || {
                me.apply_word_edit(&id, &text.text(), &entries);
            }
        };

        {
            let commit = commit.clone();
            let popover = popover.clone();
            done.connect_clicked(move |_| {
                commit();
                popover.popdown();
            });
        }
        {
            // Working through a passage is the common case, so saving and
            // stepping on is one button rather than two actions.
            let commit = commit.clone();
            let me = self.clone();
            let id = id.to_string();
            let popover = popover.clone();
            next.connect_clicked(move |_| {
                commit();
                popover.popdown();
                me.edit_next_after(&id);
            });
        }
        {
            let me = self.clone();
            let id = id.to_string();
            let popover = popover.clone();
            remove.connect_clicked(move |_| {
                // Closing first keeps the popover from pointing at a word that
                // is no longer there.
                popover.popdown();
                let me = me.clone();
                let id = id.clone();
                glib::idle_add_local_once(move || me.remove_word(&id));
            });
        }
        {
            // Tab would otherwise walk out of the popover and back into the
            // grid, so the fields are cycled by hand.
            let mut ring: Vec<gtk::Entry> = vec![text.clone()];
            ring.extend(entries.iter().map(|(_, e)| e.clone()));

            let commit = commit.clone();
            let target = popover.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, mods| {
                match key {
                    gdk::Key::Return | gdk::Key::KP_Enter => {
                        commit();
                        target.popdown();
                    }
                    gdk::Key::Escape => target.popdown(),
                    gdk::Key::Tab | gdk::Key::ISO_Left_Tab => {
                        let back = key == gdk::Key::ISO_Left_Tab
                            || mods.contains(gdk::ModifierType::SHIFT_MASK);
                        // An entry delegates focus to the text widget inside
                        // it, so asking the entry itself always says no.
                        let at = ring
                            .iter()
                            .position(|e| e.has_focus() || e.focus_child().is_some())
                            .unwrap_or(0);
                        let next = if back {
                            (at + ring.len() - 1) % ring.len()
                        } else {
                            (at + 1) % ring.len()
                        };
                        ring[next].grab_focus();
                    }
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            });
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            popover.add_controller(keys);
        }

        popover.connect_closed(|p| p.unparent());
        popover.popup();
        let first = entries.first().map(|(_, e)| e.clone());
        glib::idle_add_local_once(move || {
            if let Some(entry) = first {
                entry.grab_focus();
            }
        });
    }

    /// Take a word out of the sheet. Pasted passages carry verse numbers and
    /// footnote marks, and they are not words.
    fn remove_word(self: &Rc<Self>, id: &str) {
        self.sheet_checkpoint(None);
        let removed = {
            let mut held = self.sheet.borrow_mut();
            let Some(sheet) = held.as_mut() else { return };
            sheet.remove_word(id)
        };
        let Some((at, word)) = removed else { return };

        if let Some(sheet) = self.sheet.borrow().as_ref() {
            self.grid.show(sheet);
        }
        self.dirty_doc.set(true);
        // Stay where the deleted word was, so a run of them clears with
        // repeated presses.
        self.grid.focus_word(at);

        let toast = adw::Toast::new(&format!("Removed “{}”", word.text));
        toast.set_button_label(Some("Undo"));
        let me = self.clone();
        let restored = RefCell::new(Some(word));
        // The offer only stands for the sheet it was made about.
        let on_path = self.path.borrow().clone();
        toast.connect_button_clicked(move |_| {
            if *me.path.borrow() != on_path {
                return;
            }
            let Some(word) = restored.borrow_mut().take() else { return };
            me.sheet_checkpoint(None);
            {
                let mut held = me.sheet.borrow_mut();
                let Some(sheet) = held.as_mut() else { return };
                sheet.insert_word(at, word);
            }
            if let Some(sheet) = me.sheet.borrow().as_ref() {
                me.grid.show(sheet);
            }
            me.dirty_doc.set(true);
            me.grid.focus_word(at);
        });
        self.dismiss_removal_offer();
        *self.last_removal.borrow_mut() = Some(toast.clone());
        self.toasts.add_toast(toast);
    }

    /// Withdraw a standing undo offer, so it cannot be taken up once the
    /// positions it refers to have moved on.
    fn dismiss_removal_offer(&self) {
        if let Some(toast) = self.last_removal.borrow_mut().take() {
            toast.dismiss();
        }
    }

    fn apply_word_edit(&self, id: &str, text: &str, entries: &[(String, gtk::Entry)]) {
        self.sheet_checkpoint(None);
        {
            let mut held = self.sheet.borrow_mut();
            let Some(sheet) = held.as_mut() else { return };
            let Some(word) = sheet.word_mut(id) else { return };
            let text = text.trim();
            if !text.is_empty() {
                word.text = text.to_string();
            }
            for (field, entry) in entries {
                word.set_field(field, &entry.text());
            }
        }
        if let Some(sheet) = self.sheet.borrow().as_ref() {
            self.grid.show(sheet);
        }
        self.dirty_doc.set(true);
    }

    /// Move to the word after this one and open it.
    fn edit_next_after(self: &Rc<Self>, id: &str) {
        let Some(index) = self.grid.index_of(id) else { return };
        let next_id = self
            .sheet
            .borrow()
            .as_ref()
            .and_then(|s| s.words.get(index + 1).map(|w| w.id.clone()));
        let Some(next_id) = next_id else { return };
        self.grid.focus_word(index + 1);
        let me = self.clone();
        // Let the popover finish closing before the next one opens.
        glib::idle_add_local_once(move || me.edit_word(&next_id));
    }

    /// Write the sheet back. Sheets are TOML, so they do not go through the
    /// Markdown path at all.
    fn save_sheet(&self, path: &Path) {
        let Some(sheet) = self.sheet.borrow().as_ref().cloned() else { return };
        match crate::atomic_write(path, sheet.to_toml().as_bytes()) {
            Ok(()) => {
                self.record_stamp(path);
                self.wtitle.set_subtitle(&self.pretty(path));
                self.wtitle.remove_css_class("oma-error");
            }
            Err(e) => {
                eprintln!("omaverse: could not save {}: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Not saved — {e}"));
                self.wtitle.add_css_class("oma-error");
            }
        }
    }

    /// Point the library somewhere else. Without this the only way to move it
    /// is to find and edit a TOML file, which is no way to start.
    fn choose_library(self: &Rc<Self>) {
        let current = gio::File::for_path(&self.cfg.borrow().outline_dir);
        let dialog = gtk::FileDialog::builder()
            .title("Choose the folder your outlines live in")
            .accept_label("Use this folder")
            .initial_folder(&current)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.select_folder(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(dir) = res.ok().and_then(|f| f.path()) {
                me.cfg.borrow_mut().outline_dir = dir.clone();
                me.cfg.borrow().save();
                me.refresh_library();
                // Reading is kept in the Library, so it changes with it.
                me.reader.set_library(&dir);
                me.planner.set_library(&dir);
                me.bible.set_library(&dir);
                me.sermons.set_library(&dir);
                let showing = me.stack.visible_child_name();
                match showing.as_deref() {
                    Some("sermons") => me.sermons.show(),
                    Some("plan") => me.planner.show(),
                    Some("reader") => me.reader.resume(),
                    Some("bible") => me.bible.show(),
                    _ => {}
                }
            }
        });
    }

    /// Give a document a different file name, keeping its extension and its
    /// folder. Renaming is the other half of deleting: without it the only way
    /// to correct a name is to make a new document and move the text by hand.
    fn rename_document(self: &Rc<Self>, path: &Path) {
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let dlg = adw::AlertDialog::new(Some("Rename"), None);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_margin_top(6);
        let entry = gtk::Entry::builder().text(&stem).build();
        entry.set_activates_default(true);
        column.append(&entry);
        let hint = gtk::Label::new(Some(&format!(
            "In {}",
            path.parent()
                .map(|p| self.pretty(p))
                .unwrap_or_else(|| ".".into())
        )));
        hint.add_css_class("dim-label");
        hint.set_wrap(true);
        hint.set_xalign(0.0);
        hint.set_max_width_chars(40);
        column.append(&hint);
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("rename", "Rename");
        dlg.set_response_appearance("rename", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("rename"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        let path = path.to_path_buf();
        {
            let entry = entry.clone();
            dlg.connect_response(None, move |_, answer| {
                if answer == "rename" {
                    me.do_rename(&path, &entry.text());
                }
            });
        }
        dlg.present(Some(&self.window));
        // Focused once the dialog is up, so the name can be typed over at once.
        glib::idle_add_local_once(move || {
            entry.grab_focus();
        });
    }

    fn do_rename(self: &Rc<Self>, from: &Path, name: &str) {
        let name = name.trim();
        if name.is_empty() || name == from.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default()
        {
            return;
        }
        // A name, not a path: a rename should never quietly move a document
        // somewhere else, or climb out of the library.
        if name.contains(std::path::is_separator) || name.starts_with('.') {
            self.wtitle
                .set_subtitle("A name cannot contain a path separator or begin with a dot");
            self.wtitle.add_css_class("oma-error");
            return;
        }
        let Some(dir) = from.parent() else { return };
        let to = match from.extension().and_then(|e| e.to_str()) {
            Some(ext) => dir.join(format!("{name}.{ext}")),
            None => dir.join(name),
        };
        if to.exists() {
            self.wtitle
                .set_subtitle(&format!("{} already exists", self.pretty(&to)));
            self.wtitle.add_css_class("oma-error");
            return;
        }

        let open = self.path.borrow().as_deref() == Some(from);
        if open {
            // Write it out under the old name first: the rename moves whatever
            // is on disk, so anything unsaved would otherwise be lost.
            self.save_doc();
            self.dirty_doc.set(false);
        }
        if let Err(e) = std::fs::rename(from, &to) {
            eprintln!("omaverse: could not rename {}: {e}", from.display());
            self.wtitle.set_subtitle(&format!("Not renamed — {e}"));
            self.wtitle.add_css_class("oma-error");
            return;
        }

        state::forget_doc(from);
        for p in self.recent.borrow_mut().iter_mut() {
            if p == from {
                *p = to.clone();
            }
        }
        if open {
            // The document has not changed, only where it lives. Point at the
            // new name rather than reopening: opening flushes what is current
            // first, and at that moment the old name would be written back out.
            *self.path.borrow_mut() = Some(to.clone());
            self.record_stamp(&to);
            self.wtitle.set_subtitle(&self.pretty(&to));
            self.wtitle.remove_css_class("oma-error");
            state::push_recent(&mut self.recent.borrow_mut(), &to);
        }
        self.refresh_library();
        self.save_window_state();
        self.toasts
            .add_toast(adw::Toast::new(&format!("Renamed to {name}")));
    }

    fn rename_from_sidebar(self: &Rc<Self>) {
        let Some(path) = self.menu_target.borrow().clone() else { return };
        self.rename_document(&path);
    }

    fn rename_open_document(self: &Rc<Self>) {
        let Some(path) = self.path.borrow().clone() else {
            self.wtitle.set_subtitle("Nothing open to rename");
            return;
        };
        self.rename_document(&path);
    }

    // ---- getting rid of a document -----------------------------------------

    /// Ask first, and say plainly what is going. The file goes to the desktop
    /// trash rather than being unlinked: a document is a year of someone's
    /// study, and the one thing worse than deleting it is deleting it for good.
    fn confirm_trash(self: &Rc<Self>, path: &Path) {
        let name = self.pretty(path);
        let title = library::title_of(path);
        let dlg = adw::AlertDialog::new(
            Some(&format!("Move “{title}” to the trash?")),
            Some(&format!("{name}\n\nIt can be put back from your file manager.")),
        );
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("trash", "Move to Trash");
        dlg.set_response_appearance("trash", adw::ResponseAppearance::Destructive);
        dlg.set_default_response(Some("cancel"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        let path = path.to_path_buf();
        dlg.connect_response(None, move |_, answer| {
            if answer == "trash" {
                me.trash(&path);
            }
        });
        dlg.present(Some(&self.window));
    }

    fn trash(self: &Rc<Self>, path: &Path) {
        // Read the title while the file is still there to read it from.
        let title = library::title_of(path);
        if let Err(e) = gio::File::for_path(path).trash(gio::Cancellable::NONE) {
            // Not every filesystem has a trash — a memory-backed directory or a
            // stick formatted elsewhere has nowhere to put it. Rather than
            // leave the document undeletable, say so and ask again, because
            // this time there is no way back.
            eprintln!("omaverse: could not trash {}: {e}", path.display());
            self.confirm_erase(path, &e.to_string());
            return;
        }

        self.after_removal(path, "Moved to the trash:", &title);
    }

    /// The second asking, when there is no trash to move the file to. This one
    /// really does destroy it, so it says so and nothing is the default.
    fn confirm_erase(self: &Rc<Self>, path: &Path, why: &str) {
        let title = library::title_of(path);
        let named = title.clone();
        let dlg = adw::AlertDialog::new(
            Some(&format!("Delete “{title}” for good?")),
            Some(&format!(
                "{}\n\nIt could not be moved to the trash: {why}. Deleting it here \
                 removes it from the disk, and it cannot be put back.",
                self.pretty(path)
            )),
        );
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("erase", "Delete Permanently");
        dlg.set_response_appearance("erase", adw::ResponseAppearance::Destructive);
        dlg.set_default_response(Some("cancel"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        let path = path.to_path_buf();
        dlg.connect_response(None, move |_, answer| {
            if answer != "erase" {
                me.wtitle.set_subtitle(&me.pretty(&path));
                me.wtitle.remove_css_class("oma-error");
                return;
            }
            if let Err(e) = std::fs::remove_file(&path) {
                eprintln!("omaverse: could not delete {}: {e}", path.display());
                me.wtitle.set_subtitle(&format!("Not deleted — {e}"));
                me.wtitle.add_css_class("oma-error");
                return;
            }
            me.after_removal(&path, "Deleted", &named);
        });
        dlg.present(Some(&self.window));
    }

    /// Tidy up once a document has actually gone, however it went. Nothing here
    /// runs until the file is really gone, so cancelling leaves the document
    /// exactly as it was.
    fn after_removal(self: &Rc<Self>, path: &Path, verb: &str, title: &str) {
        if self.path.borrow().as_deref() == Some(path) {
            // Anything still pending belongs to a document that no longer
            // exists, so drop it rather than writing it back out.
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
            self.dismiss_removal_offer();
        }
        state::forget_doc(path);
        self.recent.borrow_mut().retain(|p| p != path);
        if self.path.borrow().as_deref() == Some(path) {
            self.close_document();
        }
        self.refresh_library();
        self.save_window_state();
        self.toasts.add_toast(adw::Toast::new(&format!("{verb} “{title}”")));
    }

    // ---- writing a sermon --------------------------------------------------

    /// Turn the page into one for writing a sermon on, with the passage in
    /// this folder to set beside it, or back into one for an outline.
    fn set_writing(&self, passage: Option<&Path>) {
        let on = passage.is_some();
        if !on && !self.writing.get() {
            return;
        }
        self.writing.set(on);
        if on {
            self.view.add_css_class("oma-write");
            self.view.set_top_margin(44);
        } else {
            self.view.remove_css_class("oma-write");
            self.view.set_top_margin(16);
            self.view.set_left_margin(12);
            self.view.set_right_margin(36);
        }
        self.word_box.set_visible(on);
        self.write_tools.set_visible(on);
        self.beside_btn.set_visible(on);
        self.side_stack.set_visible_child_name(if on { "beside" } else { "outline" });
        match passage {
            Some(dir) => self.fill_beside(dir),
            None => self.side_stack.set_visible(true),
        }
        self.fit_column();
        self.queue_gutter();
    }

    /// Set the size a sermon is written at.
    fn set_write_size(&self, points: f64) {
        let points = points.clamp(WRITE_SIZE * 0.5, WRITE_SIZE * 3.0);
        self.write_size.set(points);
        let face = match self.write_serif.get() {
            true => "'Source Serif 4', 'Source Serif Pro', 'Noto Serif', 'DejaVu Serif', serif",
            false => "'IBM Plex Mono', monospace",
        };
        self.write_css.load_from_string(&format!(
            "textview.oma-write {{ font-family: {face}; font-size: {points:.1}pt; }}"
        ));
        // The column is counted in characters, so it changes with them, once
        // the new size has taken.
        self.fit_column();
    }

    /// Put the column in the middle, once the page has settled. Margins are
    /// never changed while the page is being laid out: a text view asked to
    /// lay itself out again from inside its own layout gives up altogether.
    fn fit_column(&self) {
        if !self.writing.get() || self.fitting.replace(true) {
            return;
        }
        let view = self.view.clone();
        let scroll = self.doc_scroll.clone();
        let fitting = self.fitting.clone();
        let column = self.write_column.get();
        glib::timeout_add_local_once(Duration::from_millis(30), move || {
            fitting.set(false);
            if view.has_css_class("oma-write") {
                fit_column(&view, &scroll, column);
            }
        });
    }

    /// Style the page as a sermon is styled, and count its words.
    fn restyle_writing(&self) {
        let was = self.loading.replace(true);
        let buffer = &self.buffer;
        let text = self.text();
        let insert = buffer.iter_at_mark(&buffer.get_insert());
        let caret =
            (!buffer.has_selection()).then(|| (insert.line() as usize, insert.line_offset() as usize));
        // Grammar is read a little at each pass, so that a long sermon newly
        // opened does not hold the window still while all of it is read.
        let began = std::time::Instant::now();
        let grammar = self.grammar_on.get();
        let ready = grammar && self.grammar.ready();
        let mut unread = grammar && !ready;
        let (start, end) = buffer.bounds();
        buffer.remove_all_tags(&start, &end);
        let character = self.view.create_pango_layout(Some("0")).pixel_size().0.max(1);
        let hangs = crate::writer::hangs(&text);
        let serif = self.write_serif.get();
        // What heads the file is kept out of sight until the caret is put
        // in it, which is how it is changed here.
        let front_end = text
            .lines()
            .next()
            .filter(|first| first.trim_end() == "---")
            .and_then(|_| text.lines().skip(1).position(|l| l.trim_end() == "---"))
            .map(|n| n + 1);
        if let Some(last) = front_end.filter(|last| insert.line() as usize > *last && !buffer.has_selection()) {
            if let Some(to) = buffer.iter_at_line(last as i32 + 1) {
                buffer.apply_tag_by_name("marker", &buffer.start_iter(), &to);
            }
        }
        for (n, (line, raw)) in crate::writer::paint(&text, caret).iter().zip(text.lines()).enumerate() {
            let Some(line_start) = buffer.iter_at_line(n as i32) else { continue };
            // A list item that runs on begins its next lines under its words,
            // not back at the margin. The face is of one width, so how far
            // that is can be counted in characters.
            if let Some((marker, room)) = hangs.get(n).copied().flatten() {
                let hang = marker + room;
                // Room let in after a count shorter than its neighbours', so
                // that the words of every item in the list begin in line. It
                // is put on the space that ends the count.
                if room > 0 && marker > 0 {
                    let name = format!("w-room-{room}");
                    let spacing = room as i32 * character * pango::SCALE;
                    let table = buffer.tag_table();
                    match table.lookup(&name) {
                        Some(tag) if tag.letter_spacing() != spacing => tag.set_letter_spacing(spacing),
                        Some(_) => {}
                        None => {
                            table.add(&gtk::TextTag::builder().name(&name).letter_spacing(spacing).build());
                        }
                    }
                    let (mut from, mut to) = (line_start, line_start);
                    from.forward_chars(marker as i32 - 1);
                    to.forward_chars(marker as i32);
                    buffer.apply_tag_by_name(&name, &from, &to);
                }
                // In a face of one width that is so many characters; in any
                // other the count itself is measured.
                let (name, indent) = match serif {
                    false => (format!("w-hang-{hang}"), -(hang as i32 * character)),
                    true => {
                        let lead: String = raw.chars().take(marker).collect();
                        let wide = self.view.create_pango_layout(Some(&lead)).pixel_size().0
                            + room as i32 * character;
                        (format!("w-hangpx-{wide}"), -wide)
                    }
                };
                let table = buffer.tag_table();
                match table.lookup(&name) {
                    Some(tag) if tag.indent() != indent => tag.set_indent(indent),
                    Some(_) => {}
                    None => {
                        table.add(&gtk::TextTag::builder().name(&name).indent(indent).build());
                    }
                }
                let mut line_end = line_start;
                line_end.forward_to_line_end();
                buffer.apply_tag_by_name(&name, &line_start, &line_end);
            }
            let at = |offset: usize| {
                let mut it = line_start;
                it.forward_chars(offset as i32);
                it
            };
            if line.runs.iter().any(|run| run.look == crate::writer::Look::Prompt) {
                let mut line_end = line_start;
                line_end.forward_to_line_end();
                buffer.apply_tag_by_name("w-prompt-ground", &line_start, &line_end);
            }
            for run in &line.runs {
                use crate::writer::Look;
                let tag = match run.look {
                    Look::Marker => "w-marker",
                    Look::Heading => "w-heading",
                    Look::Strong => "strong",
                    Look::Em => "em",
                    Look::Underline => "underline",
                    Look::Code => "code",
                    Look::Strike => "w-strike",
                    Look::Quote => "w-quote",
                    Look::Prompt => "w-prompt",
                    Look::Link => "w-link",
                    Look::Note => "note",
                    Look::Hidden => "marker",
                };
                buffer.apply_tag_by_name(tag, &at(run.from), &at(run.to));
            }
            if let (true, Some(speller)) = (line.prose, self.speller.as_ref()) {
                for (from, to) in crate::spell::words(raw) {
                    let word: String = raw.chars().take(to).skip(from).collect();
                    if !speller.is_correct(&word) {
                        buffer.apply_tag_by_name("misspelled", &at(from), &at(to));
                    }
                }
            }
            if line.prose && ready {
                let found = match self.grammar.known(raw) {
                    Some(found) => Some(found),
                    None if began.elapsed() < GRAMMAR_AT_ONCE => Some(self.grammar.check(raw)),
                    None => None,
                };
                match found {
                    Some(found) => {
                        for finding in found.iter() {
                            buffer.apply_tag_by_name("grammar", &at(finding.from), &at(finding.to));
                        }
                    }
                    None => unread = true,
                }
            }
        }
        if unread {
            self.dirty_style.set(true);
        }
        self.loading.set(was);
        self.show_word_count(crate::writer::word_count(&text));
        *self.section_words.borrow_mut() = crate::writer::section_counts(&text);
        self.queue_gutter();
    }

    /// Say how long the sermon is, and how far towards the length set for it.
    fn show_word_count(&self, words: usize) {
        let goal = self.word_goal.get();
        let (_, along) = passage::progress(words, goal);
        match goal {
            Some(goal) => {
                self.word_count.set_text(&format!(
                    "{} / {} words",
                    passage::thousands(words),
                    passage::thousands(goal as usize)
                ));
                self.word_pct
                    .set_text(&format!("{}%", (words as f64 * 100.0 / goal.max(1) as f64).round() as u64));
            }
            None => {
                self.word_count.set_text(&format!(
                    "{} {}",
                    passage::thousands(words),
                    if words == 1 { "word" } else { "words" }
                ));
                self.word_pct.set_text("");
            }
        }
        self.word_bar.set_visible(along.is_some());
        self.word_bar.set_fraction(along.unwrap_or(0.0));
    }

    /// Make a change to the sermon as one edit, so one undo takes it back.
    fn writer_edit(&self, edit: crate::writer::Edit) {
        let buffer = &self.buffer;
        buffer.begin_user_action();
        let (mut from, mut to) = (buffer.iter_at_offset(edit.from as i32), buffer.iter_at_offset(edit.to as i32));
        if edit.from != edit.to {
            buffer.delete(&mut from, &mut to);
        }
        if !edit.text.is_empty() {
            buffer.insert(&mut buffer.iter_at_offset(edit.from as i32), &edit.text);
        }
        buffer.end_user_action();
        buffer.select_range(
            &buffer.iter_at_offset(edit.select.1 as i32),
            &buffer.iter_at_offset(edit.select.0 as i32),
        );
        self.view.scroll_mark_onscreen(&buffer.get_insert());
    }

    /// Bold, italic and underline, by the keys every editor gives them, in a
    /// sermon and in an outline alike. Says whether the key was one of them.
    fn emphasis_key(&self, key: gdk::Key, state: gdk::ModifierType) -> bool {
        use crate::writer;
        let ctrl = state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK);
        if !ctrl || state.intersects(gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::ALT_MASK) {
            return false;
        }
        let text = self.text();
        let insert = self.buffer.iter_at_mark(&self.buffer.get_insert()).offset() as usize;
        let (start, end) = self
            .buffer
            .selection_bounds()
            .map(|(a, b)| (a.offset() as usize, b.offset() as usize))
            .unwrap_or((insert, insert));
        let edit = match key {
            gdk::Key::b | gdk::Key::B => writer::toggle_wrap(&text, start, end, "**"),
            gdk::Key::i | gdk::Key::I => writer::toggle_wrap(&text, start, end, "*"),
            gdk::Key::u | gdk::Key::U => writer::toggle_underline(&text, start, end),
            _ => return false,
        };
        self.writer_edit(edit);
        true
    }

    /// The keys a sermon is written with. They are Omawrite's.
    fn writer_key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        use crate::writer;
        let ctrl = state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK);
        let shift = state.contains(gdk::ModifierType::SHIFT_MASK);
        let alt = state.contains(gdk::ModifierType::ALT_MASK);
        if self.emphasis_key(key, state) {
            return glib::Propagation::Stop;
        }
        let text = self.text();
        let insert = self.buffer.iter_at_mark(&self.buffer.get_insert()).offset() as usize;
        let (start, end) = self
            .buffer
            .selection_bounds()
            .map(|(a, b)| (a.offset() as usize, b.offset() as usize))
            .unwrap_or((insert, insert));

        let edit = match key {
            gdk::Key::Return | gdk::Key::KP_Enter if !ctrl && !alt => {
                Some(writer::smart_return(&text, start, end, shift))
            }
            gdk::Key::BackSpace if !ctrl && !alt && !shift && start == end => {
                match writer::backspace_break(&text, start) {
                    Some(edit) => Some(edit),
                    None => return glib::Propagation::Proceed,
                }
            }
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if !ctrl && !alt => {
                let out = shift || key == gdk::Key::ISO_Left_Tab;
                match writer::indent_list(&text, start, end, out) {
                    Some(edit) => Some(edit),
                    // Shift+Tab outside a list does nothing, and does not
                    // walk the focus off the page either.
                    None if out => return glib::Propagation::Stop,
                    None => return glib::Propagation::Proceed,
                }
            }
            gdk::Key::x | gdk::Key::X if ctrl && shift => Some(writer::toggle_wrap(&text, start, end, "~~")),
            gdk::Key::k | gdk::Key::K if ctrl && !shift => Some(writer::link(&text, start, end)),
            gdk::Key::m | gdk::Key::M if ctrl && shift => Some(writer::toggle_prompt(&text, start)),
            _ => None,
        };
        if let Some(edit) = edit {
            self.writer_edit(edit);
            return glib::Propagation::Stop;
        }

        match key {
            gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add if ctrl => {
                self.set_write_size(self.write_size.get() * 1.1);
            }
            gdk::Key::minus | gdk::Key::KP_Subtract if ctrl => {
                self.set_write_size(self.write_size.get() / 1.1);
            }
            gdk::Key::_0 | gdk::Key::KP_0 if ctrl => self.set_write_size(WRITE_SIZE),
            gdk::Key::z | gdk::Key::Z if ctrl => {
                if shift {
                    self.redo();
                } else {
                    self.undo();
                }
            }
            gdk::Key::y | gdk::Key::Y if ctrl => self.redo(),
            gdk::Key::F7 => self.show_remark(),
            gdk::Key::a | gdk::Key::A if ctrl && shift => self.annotate_selection(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    /// The folder of the passage whose document is open.
    fn open_passage(&self) -> Option<PathBuf> {
        self.path.borrow().as_deref().and_then(passage::folder_of)
    }

    /// Put a reading note into the sermon after the paragraph at `at`, as a
    /// quotation with its footnote, in one step that undo takes back.
    fn set_quote(&self, id: &str, at: usize) {
        if !self.writing.get() {
            return;
        }
        let Some(dir) = self.open_passage() else { return };
        let notes = crate::quotes::load(&crate::quotes::file_in(&dir));
        let Some(note) = notes.iter().find(|n| n.id == id) else { return };
        let text = self.text();
        let (changed, caret) = crate::quotes::set_in(&text, at, note);
        // Only what is new is written: the page up to there is left be.
        let same = text.chars().zip(changed.chars()).take_while(|(a, b)| a == b).count();
        self.writer_edit(crate::writer::Edit {
            from: same,
            to: text.chars().count(),
            text: changed.chars().skip(same).collect(),
            select: (caret, caret),
        });
        self.quotes.show(notes, &self.text());
    }

    /// Bring reading notes in from a spreadsheet, for the passage that is
    /// open. Those it has already are passed over.
    fn import_notes(self: &Rc<Self>) {
        let Some(dir) = self.open_passage() else {
            self.toasts.add_toast(adw::Toast::new("Open something of the passage the notes are for first"));
            return;
        };
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some("Spreadsheet (CSV)"));
        filter.add_suffix("csv");
        filters.append(&filter);
        let downloads = glib::user_special_dir(glib::UserDirectory::Downloads).map(gio::File::for_path);
        let dialog = gtk::FileDialog::builder()
            .title("Import reading notes")
            .accept_label("Import")
            .filters(&filters)
            .default_filter(&filter)
            .modal(true)
            .build();
        if let Some(downloads) = &downloads {
            dialog.set_initial_folder(Some(downloads));
        }
        let me = self.clone();
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(chosen) = res.ok().and_then(|f| f.path()) else { return };
            let read = std::fs::read_to_string(&chosen)
                .map_err(|e| e.to_string())
                .and_then(|text| crate::quotes::read_csv(&text));
            let new = match read {
                Ok(new) => new,
                Err(e) => {
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not import — {e}")));
                    return;
                }
            };
            let file = crate::quotes::file_in(&dir);
            let mut kept = crate::quotes::load(&file);
            let found = new.len();
            let added = crate::quotes::merge(&mut kept, new);
            if added > 0 {
                if let Err(e) = crate::quotes::save(&file, &kept) {
                    eprintln!("omaverse: could not keep the notes in {}: {e}", file.display());
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not keep the notes — {e}")));
                    return;
                }
            }
            let said = match (added, found - added) {
                (0, _) => "Nothing new: every note was here already".to_string(),
                (n, 0) => format!("Imported {n} notes"),
                (n, old) => format!("Imported {n} notes; {old} were here already"),
            };
            // They are what is beside the sermon from now on: shown at once
            // if a sermon of this passage is open, and when one next is.
            *me.beside_choice.borrow_mut() = READING_NOTES.to_string();
            let open = me.writing.get() && me.open_passage().as_deref() == Some(dir.as_path());
            let said = if open { said } else { format!("{said}. Open the sermon to see them beside it") };
            me.toasts.add_toast(adw::Toast::new(&said));
            if open {
                me.fill_beside(&dir);
                me.beside_btn.set_active(true);
            }
        });
    }

    /// Find what there is in a passage's folder to set beside its sermon.
    fn fill_beside(&self, dir: &Path) {
        let main = passage::main_file(dir);
        let mut english = Vec::new();
        let mut texts = Vec::new();
        let mut files = Vec::new();
        let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        names.sort();
        for path in names {
            let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            match library::kind_of(&path) {
                Some(library::Kind::Interlinear) => {
                    let language = stem.split(' ').next().unwrap_or("").to_string();
                    english.push((format!("My English, from the {language}"), Beside::English(path.clone())));
                    texts.push((format!("The {language} text"), Beside::Text(path)));
                }
                Some(library::Kind::Diagram) => {}
                _ if path.extension().is_some_and(|e| e == "md")
                    && path != main =>
                {
                    files.push((stem, Beside::File(path)));
                }
                _ => {}
            }
        }
        // Other teaching on the same verses -- the sermon beside a study, a
        // study beside the sermon -- lends what was made for it: the sheets
        // this one has none of its own of, and its pages.
        let reference = Passage::load(dir).map(|p| p.reference).unwrap_or_default();
        let verses = Reference::parse(&reference);
        let mut beside: Vec<(PathBuf, Passage)> = dir
            .parent()
            .filter(|_| verses.is_some())
            .and_then(|above| std::fs::read_dir(above).ok())
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|other| other != dir)
                    .filter_map(|other| Passage::load(&other).map(|p| (other, p)))
                    .filter(|(_, p)| Reference::parse(&p.reference) == verses)
                    .collect()
            })
            .unwrap_or_default();
        beside.sort_by_key(|(path, p)| (!p.is_sermon(), path.clone()));
        for (other, lent) in beside {
            let whose = lent.said();
            let lent_main = other.join(lent.main_name());
            let mut names: Vec<PathBuf> = std::fs::read_dir(&other)
                .map(|entries| entries.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            names.sort();
            for path in names {
                let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                match library::kind_of(&path) {
                    Some(library::Kind::Interlinear) => {
                        let language = stem.split(' ').next().unwrap_or("").to_string();
                        let label = format!("My English, from the {language}");
                        if !english.iter().any(|(l, _)| *l == label) {
                            english.push((label, Beside::English(path.clone())));
                            texts.push((format!("The {language} text"), Beside::Text(path)));
                        }
                    }
                    Some(library::Kind::Diagram) => {}
                    _ if path == lent_main => {
                        files.push((format!("The {whose} on these verses"), Beside::File(path)));
                    }
                    _ if path.extension().is_some_and(|e| e == "md") => {
                        files.push((format!("{stem}, from the {whose}"), Beside::File(path)));
                    }
                    _ => {}
                }
            }
        }
        // The book's outline is in the folder above, and may have a section
        // on these verses.
        if let (Some(wanted), Some(book)) = (Reference::parse(&reference), dir.parent()) {
            let mut outlines: Vec<PathBuf> = std::fs::read_dir(book)
                .map(|entries| entries.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            outlines.sort();
            let found = outlines.into_iter().filter(|p| p.extension().is_some_and(|e| e == "md")).find(|p| {
                std::fs::read_to_string(p).is_ok_and(|text| crate::writer::outline_of(&text, &wanted).is_some())
            });
            if let Some(outline) = found {
                english.push(("The outline of this passage".to_string(), Beside::Outline(outline, reference)));
            }
        }
        english.extend(texts);
        english.extend(files);
        let notes = crate::quotes::file_in(dir);
        if notes.exists() {
            english.push((READING_NOTES.to_string(), Beside::Quotes(notes)));
        }
        if dir.join(passage::MANIFEST).is_file() {
            english.push((ANALYSIS.to_string(), Beside::Analysis(dir.to_path_buf())));
        }

        self.beside_setting.set(true);
        let labels: Vec<&str> = english.iter().map(|(label, _)| label.as_str()).collect();
        self.beside_dd.set_model(Some(&gtk::StringList::new(&labels)));
        let chosen = self.beside_choice.borrow().clone();
        let at = english.iter().position(|(label, _)| *label == chosen).unwrap_or(0);
        if !english.is_empty() {
            self.beside_dd.set_selected(at as u32);
        }
        self.beside_setting.set(false);
        while let Some(tab) = self.beside_tabs.first_child() {
            self.beside_tabs.remove(&tab);
        }
        let few = (2..=4).contains(&english.len());
        self.beside_tabs.set_visible(few);
        self.beside_dd.set_visible(!few);
        if few {
            let mut first: Option<gtk::ToggleButton> = None;
            for (n, (label, _)) in english.iter().enumerate() {
                let said = gtk::Label::new(Some(label));
                said.set_ellipsize(pango::EllipsizeMode::End);
                let tab = gtk::ToggleButton::new();
                tab.set_child(Some(&said));
                tab.add_css_class("oma-tab");
                tab.set_tooltip_text(Some(label));
                tab.set_group(first.as_ref());
                tab.set_active(n == at);
                let dd = self.beside_dd.clone();
                tab.connect_toggled(move |tab| {
                    if tab.is_active() {
                        dd.set_selected(n as u32);
                    }
                });
                first.get_or_insert_with(|| tab.clone());
                self.beside_tabs.append(&tab);
            }
        }
        self.beside_btn.set_sensitive(!english.is_empty());
        *self.beside_sources.borrow_mut() = english;
        self.show_beside();
    }

    /// Show, or put away, what was chosen to go beside the sermon.
    fn show_beside(&self) {
        if !self.writing.get() {
            return;
        }
        let source = self
            .beside_sources
            .borrow()
            .get(self.beside_dd.selected() as usize)
            .map(|(_, source)| source.clone());
        let shown = self.beside_btn.is_active() && source.is_some();
        self.side_stack.set_visible(shown);
        let Some(source) = source.filter(|_| shown) else { return };
        if let Beside::Quotes(path) = &source {
            self.quotes.show(crate::quotes::load(path), &self.text());
            self.beside_inner.set_visible_child_name("quotes");
            return;
        }
        if let Beside::Analysis(dir) = &source {
            self.show_analysis(dir);
            self.beside_inner.set_visible_child_name("analysis");
            return;
        }
        self.beside_inner.set_visible_child_name("text");

        let buffer = self.beside_view.buffer();
        buffer.set_text("");
        let mut end = buffer.end_iter();
        let mut right_to_left = false;
        match &source {
            Beside::File(path) => {
                buffer.insert(&mut end, &std::fs::read_to_string(path).unwrap_or_default());
            }
            Beside::Quotes(_) | Beside::Analysis(_) => {}
            Beside::Outline(path, reference) => {
                let lines = Reference::parse(reference).and_then(|wanted| {
                    crate::writer::outline_of(&std::fs::read_to_string(path).unwrap_or_default(), &wanted)
                });
                // What is written under a heading is set as far in as it is.
                let mut level = 0;
                for (depth, line) in lines.unwrap_or_default() {
                    let from = end.offset();
                    match depth {
                        Some(depth) => {
                            level = depth.min(OUTLINE_LEVELS - 1);
                            if level == 1 {
                                buffer.insert_with_tags_by_name(&mut end, "\n", &["outline-rule"]);
                            }
                            let from = end.offset();
                            insert_marked(&buffer, &mut end, &line, &format!("outline-h{level}"));
                            quiet_reference(&buffer, from, end.offset());
                        }
                        None => {
                            insert_marked(&buffer, &mut end, &line, &format!("outline-b{level}"));
                            quiet_verses(&buffer, from, end.offset());
                        }
                    }
                }
            }
            Beside::English(path) | Beside::Text(path) => {
                let english = matches!(source, Beside::English(_));
                let sheet = std::fs::read_to_string(path).ok().and_then(|text| Interlinear::parse(&text).ok());
                match sheet {
                    Some(sheet) => {
                        right_to_left = !english && sheet.language.right_to_left();
                        for (verse, words) in crate::writer::verses(&sheet, english) {
                            if !verse.is_empty() {
                                buffer.insert_with_tags_by_name(&mut end, &format!("{verse}\u{00a0}\u{00a0}"), &["verse"]);
                            }
                            buffer.insert(&mut end, &words);
                            buffer.insert(&mut end, "\n");
                        }
                    }
                    None => buffer.insert(&mut end, "This sheet could not be read."),
                }
            }
        }
        self.beside_view.set_direction(if right_to_left {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        });
    }

    // ---- Claude's analysis -------------------------------------------------

    /// Whether there is an API key to ask with. The keyring is asked once
    /// and the answer kept, for asking may mean unlocking it.
    fn keyed(&self) -> bool {
        if let Some(known) = self.keyed.get() {
            return known;
        }
        let known = crate::analysis::key::get().is_some();
        self.keyed.set(Some(known));
        known
    }

    /// Whether the analysis of the passage in this folder is on the screen.
    fn shows_analysis_of(&self, dir: &Path) -> bool {
        self.writing.get()
            && self.open_passage().as_deref() == Some(dir)
            && self.beside_inner.visible_child_name().as_deref() == Some("analysis")
    }

    fn show_analysis(&self, dir: &Path) {
        // Conversations that were open belong to the sermon they were about.
        if self.analysis_of.borrow().as_deref() != Some(dir) {
            self.analysis.close_threads();
            *self.analysis_of.borrow_mut() = Some(dir.to_path_buf());
        }
        self.analysis.show(crate::analysis::load(dir), &self.text(), self.keyed());
        let with_claude = self.analysing.borrow().as_ref().is_some_and(|(d, _)| d == dir);
        self.analysis.set_busy(with_claude.then_some("Claude is reading the sermon…"));
        let awaited = self.talking.borrow().as_ref().filter(|(d, _, _)| d == dir).map(|(_, item, _)| *item);
        self.analysis.set_waiting(awaited);
    }

    /// What is sent with the open sermon: the sermon as it stands, and what
    /// there is of its passage.
    fn asked(&self, dir: &Path) -> crate::analysis::Asked {
        let sermon = self.text();
        let words = crate::writer::word_count(&sermon);
        let found = Passage::load(dir);
        // The passage's part of the book's outline, as it would be shown
        // beside the sermon.
        let outline = self.beside_sources.borrow().iter().find_map(|(_, source)| match source {
            Beside::Outline(path, reference) => {
                let wanted = Reference::parse(reference)?;
                let lines = crate::writer::outline_of(&std::fs::read_to_string(path).ok()?, &wanted)?;
                let lines: Vec<String> = lines
                    .into_iter()
                    .map(|(depth, line)| match depth {
                        Some(depth) => format!("{} {}", "#".repeat(depth + 1), line.trim()),
                        None => line.trim_end().to_string(),
                    })
                    .collect();
                Some(lines.join("\n"))
            }
            _ => None,
        });
        let cfg = self.cfg.borrow();
        crate::analysis::Asked {
            model: cfg.claude_model.clone().unwrap_or_else(|| crate::analysis::MODELS[0].0.to_string()),
            standard: cfg.standard.clone().unwrap_or_default(),
            sermon,
            reference: found.as_ref().map(|p| p.reference.clone()).unwrap_or_default(),
            form: found.as_ref().and_then(|p| p.form.clone()),
            title: found.as_ref().and_then(|p| p.title.clone()),
            series: found.as_ref().and_then(|p| p.series.clone()),
            readings: found.iter().flat_map(|p| [p.ot_reading.clone(), p.nt_reading.clone()]).flatten().collect(),
            words,
            goal: found.as_ref().and_then(|p| p.word_goal),
            outline,
            notes: std::fs::read_to_string(dir.join(Piece::Notes.file_name())).ok(),
        }
    }

    /// Say something to Claude about one item of the analysis, and wait
    /// for what it says back.
    fn discuss(self: &Rc<Self>, item: crate::analysis::Item, said: String) {
        use crate::analysis::{self, Heard, Turn, Who};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::TryRecvError;
        use std::sync::Arc;
        let Some(dir) = self.open_passage().filter(|_| self.writing.get()) else { return };
        if self.talking.borrow().is_some() {
            return;
        }
        let Some((key, _)) = analysis::key::get() else {
            self.keyed.set(Some(false));
            self.show_analysis(&dir);
            return;
        };
        let Some(mut kept) = analysis::load(&dir) else { return };
        if !kept.say(item, Turn { who: Who::You, text: said, revised: false }) {
            return;
        }
        let Some(body) = analysis::talk_body(&self.asked(&dir), &kept, item) else { return };
        if let Err(e) = analysis::save(&dir, &kept) {
            self.toasts.add_toast(adw::Toast::new(&format!("Could not keep the analysis — {e}")));
        }
        // An answer belongs to the analysis it was asked of, which may be
        // made again before the answer comes.
        let summary = kept.summary.clone();
        self.analysis.show(Some(kept), &self.text(), true);

        let stop = Arc::new(AtomicBool::new(false));
        let heard = analysis::talk(key, body, stop.clone());
        *self.talking.borrow_mut() = Some((dir.clone(), item, stop.clone()));
        self.analysis.set_waiting(Some(item));
        let me = self.clone();
        glib::timeout_add_local(Duration::from_millis(200), move || {
            if stop.load(Ordering::Relaxed) {
                return glib::ControlFlow::Break;
            }
            loop {
                let outcome = match heard.try_recv() {
                    Ok(Heard::Writing(_)) => continue,
                    Ok(Heard::Done(outcome)) => outcome,
                    Err(TryRecvError::Empty) => return glib::ControlFlow::Continue,
                    Err(TryRecvError::Disconnected) => Err("The answer stopped before it was finished.".to_string()),
                };
                *me.talking.borrow_mut() = None;
                me.talked(&dir, item, &summary, outcome);
                return glib::ControlFlow::Break;
            }
        });
    }

    /// Keep what Claude said back, and show it if its sermon is open.
    fn talked(&self, dir: &Path, item: crate::analysis::Item, summary: &str, outcome: Result<crate::analysis::Reply, String>) {
        let shown = self.shows_analysis_of(dir);
        match outcome {
            Ok(reply) => {
                let kept = crate::analysis::load(dir).filter(|kept| kept.summary == summary);
                let Some(mut kept) = kept else {
                    if shown {
                        self.analysis.set_waiting(None);
                    }
                    return;
                };
                if kept.answer(item, reply) {
                    if let Err(e) = crate::analysis::save(dir, &kept) {
                        self.toasts.add_toast(adw::Toast::new(&format!("Could not keep the analysis — {e}")));
                    }
                }
                if shown {
                    self.analysis.show(Some(kept), &self.text(), true);
                    self.analysis.set_waiting(None);
                } else {
                    self.toasts.add_toast(adw::Toast::new("Claude has answered, beside its sermon"));
                }
            }
            Err(why) => {
                if shown {
                    self.analysis.set_waiting(None);
                    self.analysis.fail(&why);
                } else {
                    self.toasts.add_toast(adw::Toast::new(&format!("Claude's answer failed — {why}")));
                }
            }
        }
    }

    /// Give up on the answer that is being waited for.
    fn hush(&self) {
        if let Some((_, _, stop)) = self.talking.borrow_mut().take() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.analysis.set_waiting(None);
    }

    /// Bring the analysis beside the sermon that is open.
    fn open_analysis(&self) {
        let dir = self.open_passage().filter(|_| self.writing.get());
        let Some(dir) = dir else {
            self.toasts.add_toast(adw::Toast::new("Open a sermon first: it is the sermon Claude reads"));
            return;
        };
        *self.beside_choice.borrow_mut() = ANALYSIS.to_string();
        self.fill_beside(&dir);
        self.beside_btn.set_active(true);
        self.save_window_state();
    }

    /// Send the open sermon to Claude, with what there is of its passage.
    fn analyse(self: &Rc<Self>) {
        use crate::analysis::{self, Heard};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::TryRecvError;
        use std::sync::Arc;
        let Some(dir) = self.open_passage().filter(|_| self.writing.get()) else { return };
        if self.analysing.borrow().is_some() {
            self.toasts.add_toast(adw::Toast::new("Claude is still reading another sermon"));
            return;
        }
        let Some((key, _)) = analysis::key::get() else {
            self.keyed.set(Some(false));
            self.show_analysis(&dir);
            return;
        };
        let asked = self.asked(&dir);
        if asked.words < 50 {
            self.analysis.fail("There is not enough of the sermon yet for Claude to read.");
            return;
        }

        let stop = Arc::new(AtomicBool::new(false));
        let heard = analysis::ask(key, asked, stop.clone());
        *self.analysing.borrow_mut() = Some((dir.clone(), stop.clone()));
        self.analysis.set_busy(Some("Claude is reading the sermon…"));
        let me = self.clone();
        glib::timeout_add_local(Duration::from_millis(200), move || {
            // Called off: whatever comes of it now is not wanted.
            if stop.load(Ordering::Relaxed) {
                return glib::ControlFlow::Break;
            }
            loop {
                let outcome = match heard.try_recv() {
                    Ok(Heard::Writing(so_far)) => {
                        if me.shows_analysis_of(&dir) {
                            me.analysis.set_busy(Some(&format!(
                                "Claude is writing — {} characters so far",
                                passage::thousands(so_far)
                            )));
                        }
                        continue;
                    }
                    Ok(Heard::Done(outcome)) => outcome,
                    Err(TryRecvError::Empty) => return glib::ControlFlow::Continue,
                    Err(TryRecvError::Disconnected) => Err("The analysis stopped before it was finished.".to_string()),
                };
                *me.analysing.borrow_mut() = None;
                me.analysed(&dir, outcome);
                return glib::ControlFlow::Break;
            }
        });
    }

    /// Give up on the analysis that is being waited for.
    fn stop_analysing(&self) {
        if let Some((_, stop)) = self.analysing.borrow_mut().take() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.analysis.set_busy(None);
    }

    /// Keep an analysis that has come, and show it if its sermon is open.
    fn analysed(&self, dir: &Path, outcome: Result<crate::analysis::Analysis, String>) {
        let shown = self.shows_analysis_of(dir);
        match outcome {
            Ok(mut analysis) => {
                analysis.when = glib::DateTime::now_local()
                    .ok()
                    .and_then(|now| now.format("%-e %B %Y").ok())
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                if let Err(e) = crate::analysis::save(dir, &analysis) {
                    eprintln!("omaverse: could not keep the analysis in {}: {e}", dir.display());
                    self.toasts.add_toast(adw::Toast::new(&format!("Could not keep the analysis — {e}")));
                }
                if shown {
                    self.analysis.show(Some(analysis), &self.text(), true);
                    self.analysis.set_busy(None);
                } else {
                    self.toasts.add_toast(adw::Toast::new("Claude's analysis is ready, beside its sermon"));
                }
            }
            Err(why) => {
                if shown {
                    self.analysis.set_busy(None);
                    self.analysis.fail(&why);
                } else {
                    self.toasts.add_toast(adw::Toast::new(&format!("The analysis failed — {why}")));
                }
            }
        }
    }

    /// Make one of Claude's changes in the sermon, as a step undo takes back.
    fn apply_suggestion(&self, at: usize) {
        if !self.writing.get() {
            return;
        }
        let Some(suggestion) = self.analysis.suggestion(at) else { return };
        let text = self.text();
        let Some((from, to, new)) = crate::analysis::change(&text, &suggestion) else {
            self.analysis.mark(&text);
            return;
        };
        let chars = |byte: usize| text[..byte].chars().count();
        let from_chars = chars(from);
        // What is new is left selected, so that it is seen where it went.
        let lead = new.chars().take_while(|c| c.is_whitespace()).count();
        let select = (from_chars + lead, from_chars + new.chars().count());
        self.writer_edit(crate::writer::Edit { from: from_chars, to: chars(to), text: new, select });
        self.view.scroll_to_mark(&self.buffer.get_insert(), 0.0, true, 0.0, 0.35);
        self.view.grab_focus();
        self.analysis.mark(&self.text());
    }

    /// Put one of Claude's changes aside, or take it up again.
    fn dismiss_suggestion(&self, at: usize, aside: bool) {
        let Some(dir) = self.open_passage() else { return };
        let Some(mut analysis) = crate::analysis::load(&dir) else { return };
        let Some(suggestion) = analysis.suggestions.get_mut(at) else { return };
        suggestion.dismissed = aside;
        if let Err(e) = crate::analysis::save(&dir, &analysis) {
            self.toasts.add_toast(adw::Toast::new(&format!("Could not keep the analysis — {e}")));
        }
        self.analysis.show(Some(analysis), &self.text(), self.keyed());
    }

    /// Go to some words of the sermon, and select them.
    fn find_words(&self, words: &str) {
        let text = self.text();
        let Some((from, to)) = crate::analysis::locate(&text, words) else {
            self.toasts.add_toast(adw::Toast::new("Those words are not in the sermon as it now stands"));
            return;
        };
        let chars = |byte: usize| text[..byte].chars().count() as i32;
        self.buffer.select_range(&self.buffer.iter_at_offset(chars(to)), &self.buffer.iter_at_offset(chars(from)));
        self.view.scroll_to_mark(&self.buffer.get_insert(), 0.0, true, 0.0, 0.35);
        self.view.grab_focus();
    }

    /// The API key, the model, and what the preacher holds to.
    fn claude_settings(self: &Rc<Self>) {
        use crate::analysis::{key, MODELS};
        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
        column.set_size_request(460, -1);
        let caption = |text: &str| {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("oma-group");
            label.set_halign(gtk::Align::Start);
            label.set_margin_top(6);
            label
        };
        let hint = |text: &str| {
            let label = gtk::Label::builder().label(text).xalign(0.0).wrap(true).build();
            label.add_css_class("dim-label");
            label.add_css_class("caption");
            label
        };

        column.append(&caption("Anthropic API key"));
        let entry = gtk::PasswordEntry::builder().show_peek_icon(true).build();
        column.append(&entry);
        const NO_KEY: &str = "No key yet. One is made at platform.claude.com, under API keys, and pasted here.";
        let kept = key::get().map(|(_, kept)| kept);
        let kept_line = hint(kept.map_or(NO_KEY, |k| k.describe()));
        column.append(&kept_line);
        if kept.is_some() {
            entry.set_placeholder_text(Some("Paste another to replace it"));
        }
        let forget = gtk::Button::with_label("Remove the key");
        forget.set_halign(gtk::Align::Start);
        forget.add_css_class("flat");
        forget.set_visible(matches!(kept, Some(key::Kept::Keyring | key::Kept::File)));
        column.append(&forget);
        {
            let (me, kept_line, entry) = (self.clone(), kept_line.clone(), entry.clone());
            forget.connect_clicked(move |forget| {
                key::forget();
                me.keyed.set(None);
                kept_line.set_text(key::get().map_or(NO_KEY, |(_, k)| k.describe()));
                entry.set_placeholder_text(None);
                forget.set_visible(false);
            });
        }

        column.append(&caption("Model"));
        let names: Vec<String> = MODELS.iter().map(|(_, name, note)| format!("{name} — {note}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let model = gtk::DropDown::from_strings(&names);
        let chosen = self.cfg.borrow().claude_model.clone();
        let at = MODELS.iter().position(|(id, _, _)| Some(*id) == chosen.as_deref()).unwrap_or(0);
        model.set_selected(at as u32);
        column.append(&model);

        column.append(&caption("Doctrinal standard"));
        let standard = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(10)
            .right_margin(10)
            .accepts_tab(false)
            .build();
        standard.buffer().set_text(self.cfg.borrow().standard.as_deref().unwrap_or(""));
        let framed = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .min_content_height(84)
            .child(&standard)
            .build();
        framed.add_css_class("card");
        column.append(&framed);
        column.append(&hint(
            "What you hold to, in your own words — a confession, a tradition, a statement of faith. A sermon's doctrine is read against it. Left empty, only what plainly contradicts the creeds is remarked on.",
        ));
        let sent = hint(
            "The key stays on this machine and is never put in the Library. Nothing is sent until you press Analyse; then the sermon goes to Anthropic with the outline of its passage, its notes and its details.",
        );
        sent.set_margin_top(8);
        column.append(&sent);

        let dlg = adw::AlertDialog::new(Some("Claude settings"), None);
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("save", "Save");
        dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("save"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer != "save" {
                return;
            }
            let typed = entry.text();
            if !typed.trim().is_empty() {
                match key::set(&typed) {
                    Ok(kept) => me.toasts.add_toast(adw::Toast::new(kept.describe())),
                    Err(why) => me.toasts.add_toast(adw::Toast::new(&why)),
                }
            }
            me.keyed.set(None);
            let buffer = standard.buffer();
            let said = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).trim().to_string();
            {
                let mut cfg = me.cfg.borrow_mut();
                cfg.claude_model = match model.selected() as usize {
                    0 => None,
                    n => MODELS.get(n).map(|(id, _, _)| id.to_string()),
                };
                cfg.standard = (!said.is_empty()).then_some(said);
                cfg.save();
            }
            // The pane may have been saying that a key is wanted.
            if let Some(dir) = me.open_passage().filter(|dir| me.shows_analysis_of(dir)) {
                me.show_analysis(&dir);
            }
        });
        dlg.present(Some(&self.window));
    }

    /// Go to the home page, putting away whatever is open.
    fn show_home(&self) {
        self.dismiss_removal_offer();
        if self.path.borrow().is_some() {
            self.save_doc();
            self.save_state();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
        }
        self.reader.save();
        self.bible.save();
        self.close_document();
        self.details_bar.set_visible(false);
        self.libbox.unselect_all();
        self.fill_home();
    }

    /// Set the home page out as things now stand: the plan, the sermons
    /// that are coming, and what was last worked on.
    fn fill_home(&self) {
        use crate::home::{Ask, Coming, English, Page, Reading, Recent, Tile};
        let today = glib::DateTime::now_local()
            .ok()
            .and_then(|now| now.format("%Y-%m-%d").ok())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let (verses, streak, longest, done_today) = self.planner.record().unwrap_or_default();
        let reading = self.planner.sitting().map(|(corpus, at, of, next)| Reading {
            language: match corpus {
                source::Corpus::Hebrew => "Hebrew",
                source::Corpus::GreekNt | source::Corpus::Septuagint => "Greek",
            }
            .to_string(),
            text: corpus.label().to_string(),
            at,
            of,
            next: next
                .into_iter()
                .map(|(what, read, again)| Tile {
                    ask: Ask::Reading(what.clone()),
                    what,
                    caption: if again { "review".to_string() } else { String::new() },
                    read,
                })
                .collect(),
            verses,
            days: self.planner.finished_days(),
            streak,
            longest,
            done_today,
        });
        let english = self.bible.plan().map(|plan| English {
            name: plan.name.clone(),
            version: self.bible.version_short().to_string(),
            day: plan.day,
            length: plan.length(),
            next: plan
                .today()
                .into_iter()
                .map(|(track, of, what, read)| Tile {
                    what: what.to_string(),
                    caption: of.name.clone(),
                    read,
                    ask: Ask::English(track),
                })
                .collect(),
            chapters: plan.chapters_by_day(),
            days: plan.finished.clone(),
            streak: plan.streak(&today),
            longest: plan.longest_streak(),
            done_today: plan.read_on(&today),
        });

        let root = self.cfg.borrow().outline_dir.clone();
        let mut coming = Vec::new();
        for group in library::scan(&root) {
            for worked in &group.passages {
                // The sermon itself, if it has been begun, and otherwise
                // whatever there is of the passage.
                let sermon = worked.dir.join(worked.passage.main_name());
                // How much of it is written.
                let words =
                    std::fs::read_to_string(&sermon).map(|text| crate::writer::word_count(&text)).unwrap_or(0);
                let open = match sermon.exists() {
                    true => sermon,
                    false => match worked.entries.first() {
                        Some(entry) => entry.path.clone(),
                        None => continue,
                    },
                };
                for preached in worked.passage.preached.iter().filter(|p| p.date >= today) {
                    let mut detail: Vec<String> = Vec::new();
                    detail.extend(preached.place.clone());
                    detail.extend(worked.passage.series.clone());
                    coming.push(Coming {
                        date: preached.date.clone(),
                        what: match &worked.passage.title {
                            Some(title) => format!("{} — {title}", worked.passage.reference),
                            None => worked.passage.reference.clone(),
                        },
                        detail: detail.join(" · "),
                        open: open.clone(),
                        words,
                        goal: worked.passage.word_goal,
                    });
                }
            }
        }
        coming.sort_by(|a, b| a.date.cmp(&b.date));
        coming.truncate(5);

        let recent = self
            .recent
            .borrow()
            .iter()
            .filter(|path| path.exists())
            .take(6)
            .map(|path| {
                let passage = crate::passage::folder_of(path).and_then(|dir| crate::passage::Passage::load(&dir));
                let edited = std::fs::metadata(path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64);
                match passage {
                    // Named by its passage, and under that what it is.
                    Some(passage) => Recent {
                        sermon: path.file_name().is_some_and(|n| n.to_string_lossy() == passage.main_name()),
                        title: match &passage.title {
                            Some(title) => format!("{} — {title}", passage.reference),
                            None => passage.reference.clone(),
                        },
                        kind: crate::passage::piece_label(path),
                        edited,
                        path: path.clone(),
                    },
                    None => Recent {
                        title: library::title_of(path),
                        kind: path
                            .parent()
                            .and_then(|dir| dir.file_name())
                            .map(|name| name.to_string_lossy().to_string())
                            .unwrap_or_else(|| "Document".to_string()),
                        edited,
                        sermon: false,
                        path: path.clone(),
                    },
                }
            })
            .collect();
        self.home.fill(&Page { reading, english, coming, recent }, &today);
    }

    /// Show the sermon manager in place of a document.
    fn show_sermons(&self) {
        self.dismiss_removal_offer();
        if self.path.borrow().is_some() {
            self.save_doc();
            self.save_state();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
        }
        self.close_document();
        self.details_bar.set_visible(false);
        self.libbox.unselect_all();
        self.reader.save();
        self.bible.save();
        self.sermons.show();
        self.stack.set_visible_child_name("sermons");
        self.wtitle.set_title("Sermons");
        self.wtitle.set_subtitle("");
        self.window.set_title(Some("Sermons — Omaverse"));
    }

    /// Show the reading plan, or the reader, in place of a document.
    fn show_reading(&self, plan: bool) {
        self.dismiss_removal_offer();
        if self.path.borrow().is_some() {
            self.save_doc();
            self.save_state();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
        }
        self.close_document();
        self.details_bar.set_visible(false);
        self.libbox.unselect_all();
        self.reader.save();
        self.bible.save();
        let title = if plan {
            self.planner.show();
            "Reading plan".to_string()
        } else {
            self.reader.title()
        };
        self.stack.set_visible_child_name(if plan { "plan" } else { "reader" });
        self.wtitle.set_title(&title);
        self.wtitle.set_subtitle("Reading");
        self.window.set_title(Some(&format!("{title} — Omaverse")));
    }

    /// Show the Bible in English, in place of a document.
    fn show_bible(&self) {
        self.dismiss_removal_offer();
        if self.path.borrow().is_some() {
            self.save_doc();
            self.save_state();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
        }
        self.close_document();
        self.details_bar.set_visible(false);
        self.libbox.unselect_all();
        self.reader.save();
        self.bible.save();
        self.stack.set_visible_child_name("bible");
        self.wtitle.set_subtitle("Bible");
        self.bible.show();
        let title = self.bible.title();
        self.wtitle.set_title(&title);
        self.window.set_title(Some(&format!("{title} — Omaverse")));
    }

    /// Fetch something the Bible page asked for: a translation, the cross
    /// references, or the Hebrew or Greek behind a verse.
    fn fetch_bible(self: &Rc<Self>, what: crate::bibleview::Fetch) {
        use crate::bibleview::Fetch;
        use crate::bible;
        let (url, to, named) = match what {
            Fetch::Original(corpus) => return self.fetch_corpus(corpus),
            Fetch::Version(version) => (version.url(), version.fetched(), version.label().to_string()),
            Fetch::CrossRefs => (bible::CROSS_URL, bible::cross_fetched(), "cross references".to_string()),
        };
        if self.bible_fetching.replace(true) {
            return;
        }
        if let Some(dir) = to.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let fetching = adw::Toast::new(&format!("Fetching the {named} — this happens once"));
        fetching.set_timeout(0);
        self.toasts.add_toast(fetching.clone());
        let failed = {
            let me = self.clone();
            let fetching = fetching.clone();
            let to = to.clone();
            move |why: String| {
                eprintln!("omaverse: could not fetch the {named}: {why}");
                let _ = std::fs::remove_file(&to);
                fetching.dismiss();
                me.bible_fetching.set(false);
                me.toasts.add_toast(adw::Toast::new("Could not fetch it — check the connection"));
            }
        };
        let command = [
            std::ffi::OsStr::new("curl"),
            "--fail".as_ref(),
            "--silent".as_ref(),
            "--location".as_ref(),
            "--output".as_ref(),
            to.as_os_str(),
            url.as_ref(),
        ];
        let fetch = match gio::Subprocess::newv(&command, gio::SubprocessFlags::NONE) {
            Ok(fetch) => fetch,
            Err(e) => return failed(e.to_string()),
        };
        let running = fetch.clone();
        let me = self.clone();
        fetch.wait_async(gio::Cancellable::NONE, move |done| {
            if done.is_err() || !running.is_successful() {
                return failed(format!("curl left with {}", running.exit_status()));
            }
            let made = match what {
                Fetch::Version(version) => version.assemble(),
                _ => bible::cross_assemble(),
            };
            if let Err(e) = made {
                return failed(e.to_string());
            }
            fetching.dismiss();
            me.bible_fetching.set(false);
            me.bible.refresh();
            // With a translation come the cross references, unasked.
            if matches!(what, Fetch::Version(_)) && !bible::cross_local().exists() {
                me.fetch_bible(Fetch::CrossRefs);
            }
        });
    }

    /// Fetch the texts that are not on this machine, when the program is
    /// opened: the Greek New Testament and the Hebrew Bible without asking,
    /// since they are free to all, and the Septuagint only once its terms
    /// have been shown and agreed to.
    fn fetch_texts_at_start(self: &Rc<Self>) {
        use source::Corpus;
        let free: Vec<Corpus> =
            [Corpus::GreekNt, Corpus::Hebrew].into_iter().filter(|c| !c.missing().is_empty()).collect();
        if !free.is_empty() {
            self.fetch_quiet.set(true);
            for corpus in free {
                self.fetch_corpus(corpus);
            }
        }
        let missing = Corpus::Septuagint.missing();
        if missing.is_empty() || source::septuagint_asked() {
            return;
        }
        let megabytes: u32 = missing.iter().map(|p| p.megabytes).sum();
        let dlg = adw::AlertDialog::new(
            Some("Fetch the Septuagint too?"),
            Some(&format!(
                "The Greek New Testament and the Hebrew Bible are being fetched for reading and for \
                 interlinears. The Septuagint ({megabytes} MB) is Rahlfs' text with the CATSS morphology, \
                 which is for study and not for commerce, and whose terms ask each user to send CCAT a \
                 user declaration.\n\nIt can also be fetched later, from the reader."
            )),
        );
        dlg.add_response("later", "Not now");
        dlg.add_response("fetch", "Fetch it");
        dlg.set_response_appearance("fetch", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("fetch"));
        dlg.set_close_response("later");
        let me = self.clone();
        dlg.connect_response(None, move |_, response| {
            source::set_septuagint_asked();
            if response == "fetch" {
                me.fetch_corpus(Corpus::Septuagint);
            }
        });
        dlg.present(Some(&self.window));
    }

    /// Fetch whatever of a text is not here yet, a file at a time, and then
    /// show again whatever was waiting for it. One asked for while another
    /// is coming waits its turn.
    fn fetch_corpus(self: &Rc<Self>, corpus: source::Corpus) {
        if self.fetching.get() {
            // One at a time: this one waits its turn.
            if !self.fetch_queue.borrow().contains(&corpus) {
                self.fetch_queue.borrow_mut().push(corpus);
            }
            return;
        }
        let Some(part) = corpus.missing().into_iter().next() else {
            // Reading it wants its index, which takes a moment to make: make
            // it now and out of the way, not when the reader is first opened.
            std::thread::spawn(move || {
                let _ = corpus.index();
            });
            let showing = self.stack.visible_child_name();
            if matches!(showing.as_deref(), Some("reader") | Some("plan")) {
                self.reader.refresh();
                self.planner.refresh();
            }
            if showing.as_deref() == Some("bible") {
                self.bible.refresh();
            }
            if showing.as_deref() == Some("reader") {
                self.wtitle.set_title(&self.reader.title());
            }
            let next = {
                let mut queue = self.fetch_queue.borrow_mut();
                (!queue.is_empty()).then(|| queue.remove(0))
            };
            match next {
                Some(next) => self.fetch_corpus(next),
                None => self.fetch_quiet.set(false),
            }
            return;
        };
        self.fetching.set(true);
        let fetching = adw::Toast::new(&format!(
            "Fetching the {} ({} MB) — this happens once",
            part.describe(),
            part.megabytes
        ));
        fetching.set_timeout(0);
        self.toasts.add_toast(fetching.clone());
        let failed = {
            let me = self.clone();
            let fetching = fetching.clone();
            move |why: String| {
                eprintln!("omaverse: could not fetch the {}: {why}", part.describe());
                part.discard();
                fetching.dismiss();
                me.fetching.set(false);
                me.fetch_queue.borrow_mut().clear();
                // Fetching that was not asked for fails without a word, and
                // is tried again the next time the program is opened.
                if !me.fetch_quiet.replace(false) {
                    me.toasts.add_toast(adw::Toast::new("Could not fetch the text — check the connection"));
                }
            }
        };
        if let Some(dir) = part.local().parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut command: Vec<std::ffi::OsString> =
            ["curl", "--fail", "--silent", "--location"].iter().map(Into::into).collect();
        for (url, to) in &part.downloads() {
            command.push("--output".into());
            command.push(to.clone().into_os_string());
            command.push(url.into());
        }
        let command: Vec<&std::ffi::OsStr> = command.iter().map(|s| s.as_os_str()).collect();
        let fetch = match gio::Subprocess::newv(&command, gio::SubprocessFlags::NONE) {
            Ok(fetch) => fetch,
            Err(e) => return failed(e.to_string()),
        };
        let running = fetch.clone();
        let me = self.clone();
        fetch.wait_async(gio::Cancellable::NONE, move |done| {
            if done.is_err() || !running.is_successful() {
                return failed(format!("curl left with {}", running.exit_status()));
            }
            if let Err(e) = part.assemble() {
                return failed(e.to_string());
            }
            fetching.dismiss();
            me.fetching.set(false);
            // The next file of it, or the page that was waiting.
            me.fetch_corpus(corpus);
        });
    }

    /// Put the window back to having nothing open.
    fn close_document(&self) {
        self.set_writing(None);
        *self.history.borrow_mut() = None;
        *self.path.borrow_mut() = None;
        *self.sheet.borrow_mut() = None;
        self.canvas.clear();
        self.to_diagram.set_visible(false);
        self.to_sheet.set_visible(false);
        self.rows_btn.set_visible(false);
        self.step_btn.set_active(false);
        self.step_btn.set_visible(false);
        self.related_btn.set_visible(false);
        self.fold_btn.set_visible(false);
        self.folds.borrow_mut().clear();
        *self.disk_stamp.borrow_mut() = None;
        self.conflict.set(false);
        self.conflict_asked.set(false);
        self.stack.set_visible_child_name("empty");
        self.wtitle.set_title("Omaverse");
        self.wtitle.set_subtitle("");
        self.wtitle.remove_css_class("oma-error");
        self.window.set_title(Some("Omaverse"));
    }

    /// What is known about the sermon on a passage: its series, what to find
    /// it by, and each time it was or will be preached.
    /// Say above a sermon what is recorded about it, as it now stands.
    fn sync_details_bar(&self) {
        let sermon = self
            .path
            .borrow()
            .as_ref()
            .filter(|p| passage::is_main(p))
            .and_then(|p| passage::folder_of(p))
            .and_then(|dir| Passage::load(&dir));
        self.details_bar.set_visible(sermon.is_some());
        self.word_goal.set(sermon.as_ref().and_then(|s| s.word_goal));
        if self.writing.get() {
            self.show_word_count(crate::writer::word_count(&self.text()));
        }
        let Some(sermon) = sermon else { return };
        if let Some(under) = self.details_pills.parent() {
            under.set_visible(true);
        }
        let reference = sermon.reference.trim();
        self.write_eyebrow.set_text(
            &match reference.is_empty() {
                true => sermon.form().to_string(),
                false => format!("{} · {reference}", sermon.form()),
            }
            .to_uppercase(),
        );
        let title = sermon.title.clone().unwrap_or_else(|| "Untitled".to_string());
        self.write_title.set_text(&title);
        self.write_title.set_tooltip_text(Some(&title));
        while let Some(pill) = self.details_pills.first_child() {
            self.details_pills.remove(&pill);
        }
        let pill = |text: &str, class: &str| {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("oma-pill");
            label.add_css_class(class);
            label.set_ellipsize(pango::EllipsizeMode::End);
            label.set_tooltip_text(Some(text));
            self.details_pills.append(&label);
        };
        if let Some(series) = &sermon.series {
            pill(series, "purple");
        }
        // The day it is next preached, or failing that the last it was.
        let today = glib::DateTime::now_local().and_then(|now| now.format("%Y-%m-%d")).map(|s| s.to_string()).ok();
        let day = sermon
            .preached
            .iter()
            .find(|p| today.as_deref().is_some_and(|today| p.date.as_str() >= today))
            .or(sermon.preached.last());
        if let Some(day) = day {
            let away = today.as_deref().and_then(|today| crate::home::days_between(today, &day.date));
            let said = match away {
                Some(0) => format!("{} · today", day.date),
                Some(1) => format!("{} · tomorrow", day.date),
                Some(n) if n > 0 => format!("{} · {n} days to go", day.date),
                Some(-1) => format!("{} · yesterday", day.date),
                Some(n) => format!("{} · {} days ago", day.date, -n),
                None => day.date.clone(),
            };
            pill(&said, if away.is_some_and(|n| n >= 0) { "cyan" } else { "quiet" });
            if let Some(place) = &day.place {
                pill(place, "quiet");
            }
        }
        if self.details_pills.first_child().is_none() {
            pill("No series, day or place yet", "quiet");
        }
    }

    /// Above an outline: what it is and how much is in it, and its title,
    /// which the page itself keeps out of sight with the rest of what heads
    /// the file. The caret is begun below that, so it stays out of sight
    /// until it is gone to.
    fn head_outline(&self, path: &Path, text: &str) {
        let front: Vec<&str> = match text.lines().next() {
            Some(first) if first.trim_end() == "---" => {
                text.lines().skip(1).take_while(|l| l.trim_end() != "---").collect()
            }
            _ => Vec::new(),
        };
        let title = front
            .iter()
            .find_map(|l| l.strip_prefix("title:"))
            .map(|t| t.trim().trim_matches('"').to_string())
            .filter(|t| !t.is_empty())
            .or_else(|| path.file_stem().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_default();
        let sections = docview::heading_lines(text).len();
        self.write_eyebrow.set_text(&match sections {
            0 => "OUTLINE".to_string(),
            1 => "OUTLINE · 1 SECTION".to_string(),
            n => format!("OUTLINE · {n} SECTIONS"),
        });
        self.write_title.set_text(&title);
        self.write_title.set_tooltip_text(Some(&title));
        if let Some(under) = self.details_pills.parent() {
            under.set_visible(false);
        }
        self.details_bar.set_visible(true);
        self.word_box.set_visible(true);
        self.show_word_count(crate::writer::word_count(text));
        if !front.is_empty() {
            if let Some(below) = self.buffer.iter_at_line(front.len() as i32 + 2) {
                if self.cursor_line() <= front.len() as i32 + 1 {
                    self.buffer.place_cursor(&below);
                }
            }
        }
    }

    fn sermon_details(self: &Rc<Self>, dir: &Path) {
        let Some(found) = Passage::load(dir) else { return };

        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
        column.set_size_request(440, -1);
        let caption = |text: &str| {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("oma-group");
            label.set_halign(gtk::Align::Start);
            label.set_margin_top(6);
            label
        };

        column.append(&caption("Kind"));
        let (kind_box, kind) = crate::sermons::kind_picker(found.form(), &self.kinds_in_use());
        column.append(&kind_box);

        column.append(&caption("Series"));
        let series = gtk::Entry::builder()
            .text(found.series.as_deref().unwrap_or(""))
            .placeholder_text("The series it belongs to")
            .build();
        column.append(&series);

        column.append(&caption("Tags"));
        let tags = gtk::Entry::builder()
            .text(found.tags.join(", "))
            .placeholder_text("Separated by commas — creation, sabbath")
            .build();
        column.append(&tags);

        // A length to come to and the readings of a service belong to a
        // sermon; other teaching is not asked for them.
        let length_caption = caption("Length");
        column.append(&length_caption);
        let goal = gtk::Entry::builder()
            .text(found.word_goal.map(|n| passage::thousands(n as usize)).unwrap_or_default())
            .placeholder_text("How many words it should run to — 3,000")
            .input_purpose(gtk::InputPurpose::Number)
            .build();
        column.append(&goal);

        let readings_caption = caption("Scripture readings");
        column.append(&readings_caption);
        let old_reading = gtk::Entry::builder()
            .text(found.ot_reading.as_deref().unwrap_or(""))
            .placeholder_text("Old Testament — Isaiah 9:1-7")
            .build();
        column.append(&old_reading);
        let new_reading = gtk::Entry::builder()
            .text(found.nt_reading.as_deref().unwrap_or(""))
            .placeholder_text("New Testament — Luke 1:26-38")
            .build();
        column.append(&new_reading);
        {
            let only_sermon: Vec<gtk::Widget> = vec![
                length_caption.upcast(),
                goal.clone().upcast(),
                readings_caption.upcast(),
                old_reading.clone().upcast(),
                new_reading.clone().upcast(),
            ];
            let kind = kind.clone();
            let show = move || {
                let sermon = passage::read_form(&kind()).is_none();
                for widget in &only_sermon {
                    widget.set_visible(sermon);
                }
            };
            show();
            // The kind may be changed here, and what is asked changes with it.
            if let Some(pick) = kind_box.first_child().and_downcast::<gtk::DropDown>() {
                let show = show.clone();
                pick.connect_selected_notify(move |_| show());
            }
            if let Some(typed) = kind_box.last_child().and_downcast::<gtk::Entry>() {
                typed.connect_changed(move |_| show());
            }
        }

        column.append(&caption(if found.is_sermon() { "Preached" } else { "When and where" }));
        let dlg = adw::AlertDialog::new(
            Some("Details"),
            Some(&format!("For the {} on {}.", found.said(), found.name())),
        );
        let times = gtk::Box::new(gtk::Orientation::Vertical, 6);
        column.append(&times);
        let rows: Rc<RefCell<Vec<(gtk::Entry, gtk::Entry)>>> = Rc::new(RefCell::new(Vec::new()));

        // Saving waits on every date being one a calendar could hold.
        let check = {
            let rows = rows.clone();
            let dlg = dlg.clone();
            move || {
                let mut sound = true;
                for (date, _) in rows.borrow().iter() {
                    let typed = date.text();
                    let bad = !typed.trim().is_empty() && passage::read_date(&typed).is_none();
                    if bad {
                        date.add_css_class("error");
                        sound = false;
                    } else {
                        date.remove_css_class("error");
                    }
                }
                dlg.set_response_enabled("save", sound);
            }
        };
        let add_row = {
            let rows = rows.clone();
            let times = times.clone();
            let check = check.clone();
            move |when: &str, place: &str| {
                let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let date = gtk::Entry::builder()
                    .text(when)
                    .placeholder_text("2026-12-20")
                    .width_chars(11)
                    .tooltip_text("The day, as 2026-12-20 or 12/20/2026")
                    .build();
                let at = gtk::Entry::builder()
                    .text(place)
                    .placeholder_text("Where")
                    .hexpand(true)
                    .build();
                let remove = gtk::Button::from_icon_name("list-remove-symbolic");
                remove.set_tooltip_text(Some("Remove this date"));
                remove.add_css_class("flat");
                // The day can be picked as well as typed. The calendar opens
                // on the day already there.
                let calendar = gtk::Calendar::new();
                let pick = gtk::Popover::new();
                pick.set_child(Some(&calendar));
                let picker = gtk::MenuButton::builder()
                    .icon_name("x-office-calendar-symbolic")
                    .tooltip_text("Pick the day from a calendar")
                    .popover(&pick)
                    .build();
                picker.add_css_class("flat");
                // Whether the calendar is being set rather than clicked:
                // opening it on a day selects that day, and turning to
                // another month may select one too, and neither is a choice.
                let setting = Rc::new(Cell::new(false));
                {
                    let (calendar, date) = (calendar.clone(), date.clone());
                    let setting = setting.clone();
                    pick.connect_show(move |_| {
                        let day = passage::read_date(&date.text()).and_then(|d| {
                            let mut parts = d.split('-').map(|n| n.parse::<i32>().ok());
                            let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
                            glib::DateTime::from_local(y, m, d, 12, 0, 0.0).ok()
                        });
                        setting.set(true);
                        if let Some(day) = day.or_else(|| glib::DateTime::now_local().ok()) {
                            calendar.select_day(&day);
                        }
                        setting.set(false);
                    });
                }
                // Turning the page says so, whether or not it also selects
                // a day, and whichever of the two is said first.
                let turned = {
                    let setting = setting.clone();
                    move |_: &gtk::Calendar| {
                        setting.set(true);
                        let setting = setting.clone();
                        glib::idle_add_local_once(move || setting.set(false));
                    }
                };
                calendar.connect_next_month(turned.clone());
                calendar.connect_prev_month(turned.clone());
                calendar.connect_next_year(turned.clone());
                calendar.connect_prev_year(turned);
                {
                    let (date, pick) = (date.clone(), pick.clone());
                    calendar.connect_day_selected(move |calendar| {
                        if setting.get() {
                            return;
                        }
                        let day = calendar.date();
                        date.set_text(&format!(
                            "{:04}-{:02}-{:02}",
                            day.year(),
                            day.month(),
                            day.day_of_month()
                        ));
                        pick.popdown();
                    });
                }
                line.append(&date);
                line.append(&picker);
                line.append(&at);
                line.append(&remove);
                times.append(&line);
                rows.borrow_mut().push((date.clone(), at));
                {
                    let check = check.clone();
                    date.connect_changed(move |_| check());
                }
                let rows = rows.clone();
                let times = times.clone();
                let check = check.clone();
                remove.connect_clicked(move |_| {
                    rows.borrow_mut().retain(|(d, _)| d != &date);
                    times.remove(&line);
                    check();
                });
            }
        };
        for p in &found.preached {
            add_row(&p.date, p.place.as_deref().unwrap_or(""));
        }
        let another = gtk::Button::with_label("Add a date");
        another.set_halign(gtk::Align::Start);
        another.add_css_class("flat");
        column.append(&another);
        {
            let add_row = add_row.clone();
            let rows = rows.clone();
            another.connect_clicked(move |_| {
                // Today, and wherever it was last preached: the likeliest
                // answer to both, and each a keystroke to change.
                let today = glib::DateTime::now_local()
                    .ok()
                    .and_then(|now| now.format("%Y-%m-%d").ok())
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                let place = rows
                    .borrow()
                    .last()
                    .map(|(_, at)| at.text().to_string())
                    .unwrap_or_default();
                add_row(&today, &place);
            });
        }

        // The list of dates grows, so it scrolls instead of the dialog.
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(420)
            .child(&column)
            .build();
        dlg.set_extra_child(Some(&scroller));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("save", "Save");
        dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("save"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        let dir = dir.to_path_buf();
        dlg.connect_response(None, move |_, answer| {
            if answer != "save" {
                return;
            }
            // Read afresh, so a name changed meanwhile is not written over.
            let Some(mut current) = Passage::load(&dir) else { return };
            let preached = rows
                .borrow()
                .iter()
                .filter_map(|(date, at)| {
                    Some(passage::Preached {
                        date: passage::read_date(&date.text())?,
                        place: Some(at.text().to_string()),
                    })
                })
                .collect();
            current.set_details(&series.text(), passage::read_tags(&tags.text()), preached);
            current.word_goal = passage::read_goal(&goal.text());
            current.set_readings(&old_reading.text(), &new_reading.text());
            // A change of kind renames the document that is the teaching,
            // so it is saved first if it is the one open.
            let open_here = me.path.borrow().as_deref().is_some_and(|p| passage::folder_of(p).as_deref() == Some(&dir));
            // Only a page is saved this way; a sheet or a diagram saves
            // itself, and is not what gets renamed.
            if me.path.borrow().as_deref().is_some_and(passage::is_main) {
                me.save_doc();
            }
            let moved = match passage::change_form(&dir, &mut current, &kind()) {
                Ok(moved) => moved,
                Err(e) => {
                    eprintln!("omaverse: could not rename in {}: {e}", dir.display());
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not change the kind — {e}")));
                    return;
                }
            };
            match current.save(&dir) {
                Ok(()) => {
                    me.refresh_library();
                    match moved {
                        Some((old, new)) if me.path.borrow().as_deref() == Some(&old) => me.open(&new),
                        _ if open_here => {
                            // What is open may have become, or stopped
                            // being, the teaching itself.
                            let again = me.path.borrow().clone();
                            if let Some(path) = again.filter(|p| passage::is_main(p) != me.writing.get()) {
                                me.open(&path);
                            }
                        }
                        _ => {}
                    }
                    me.sync_details_bar();
                }
                Err(e) => {
                    eprintln!("omaverse: could not save {}: {e}", dir.display());
                    me.toasts
                        .add_toast(adw::Toast::new(&format!("Could not save the details — {e}")));
                }
            }
        });
        dlg.present(Some(&self.window));
    }

    /// Ask before a whole passage goes: it takes every document in it.
    fn confirm_trash_passage(self: &Rc<Self>, dir: &Path) {
        let Some(found) = Passage::load(dir) else { return };
        let holds: Vec<String> = std::fs::read_dir(dir)
            .map(|rd| {
                let mut names: Vec<String> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| library::kind_of(p).is_some())
                    .map(|p| passage::piece_label(&p))
                    .collect();
                names.sort();
                names
            })
            .unwrap_or_default();
        let body = if holds.is_empty() {
            "Nothing has been made for it yet.".to_string()
        } else {
            format!("Everything made for it goes too: {}.", holds.join(", "))
        };
        let dlg = adw::AlertDialog::new(
            Some(&format!("Move {} to the trash?", found.reference)),
            Some(&format!(
                "{body}\n\n{}\n\nThe folder can be put back from your file manager.",
                self.pretty(dir)
            )),
        );
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("trash", "Move to Trash");
        dlg.set_response_appearance("trash", adw::ResponseAppearance::Destructive);
        dlg.set_default_response(Some("cancel"));
        dlg.set_close_response("cancel");
        let me = self.clone();
        let dir = dir.to_path_buf();
        dlg.connect_response(None, move |_, answer| {
            if answer == "trash" {
                me.trash_passage(&dir, &found.reference);
            }
        });
        dlg.present(Some(&self.window));
    }

    fn trash_passage(self: &Rc<Self>, dir: &Path, reference: &str) {
        // Only ever a passage's own folder: this takes a whole directory, so
        // it must be one that says it is a passage.
        if !dir.join(passage::MANIFEST).is_file() {
            return;
        }
        let open_here = self.path.borrow().as_deref().is_some_and(|p| p.starts_with(dir));
        if open_here {
            // What is open goes to disk first, so the copy in the trash is
            // the latest one rather than whatever autosave last caught.
            self.save_doc();
            self.dirty_doc.set(false);
            self.dirty_state.set(false);
            self.dismiss_removal_offer();
        }
        if let Err(e) = gio::File::for_path(dir).trash(gio::Cancellable::NONE) {
            // Unlike a single document there is no offer to delete outright:
            // a folder of work with no way back is not worth one more button.
            eprintln!("omaverse: could not trash {}: {e}", dir.display());
            self.toasts.add_toast(adw::Toast::new(&format!(
                "Could not move {reference} to the trash — {e}"
            )));
            return;
        }
        self.recent.borrow_mut().retain(|p| !p.starts_with(dir));
        if open_here {
            self.close_document();
        }
        self.refresh_library();
        self.save_window_state();
        self.toasts
            .add_toast(adw::Toast::new(&format!("Moved {reference} to the trash")));
    }

    /// The document the sidebar's own menu is about.
    fn trash_from_sidebar(self: &Rc<Self>) {
        let Some(path) = self.menu_target.borrow().clone() else { return };
        self.confirm_trash(&path);
    }

    fn trash_open_document(self: &Rc<Self>) {
        let Some(path) = self.path.borrow().clone() else {
            self.wtitle.set_subtitle("Nothing open to delete");
            return;
        };
        self.confirm_trash(&path);
    }

    // ---- searching the library ---------------------------------------------

    /// Open a document and put the cursor on a line. Used by search, where the
    /// answer is not the document but the place in it.
    fn open_at(self: &Rc<Self>, path: &PathBuf, line: Option<usize>) {
        self.open(path);
        let Some(line) = line else { return };
        // After opening, the buffer is rebuilt on an idle pass; wait for it.
        let me = self.clone();
        glib::idle_add_local_once(move || {
            let buffer = &me.buffer;
            let at = buffer
                .iter_at_line(line as i32)
                .unwrap_or_else(|| buffer.end_iter());
            buffer.place_cursor(&at);
            me.view.scroll_to_iter(&mut at.clone(), 0.1, true, 0.0, 0.35);
            me.view.grab_focus();
            me.dirty_cursor.set(true);
        });
    }

    fn show_search(self: &Rc<Self>) {
        let dialog = adw::Dialog::new();
        dialog.set_title("Search");
        dialog.set_content_width(560);
        dialog.set_content_height(520);

        let header = adw::HeaderBar::new();
        let entry = gtk::SearchEntry::new();
        entry.set_placeholder_text(Some("Find in every document"));
        entry.set_hexpand(true);
        header.set_title_widget(Some(&entry));

        let results = gtk::ListBox::new();
        results.add_css_class("boxed-list");
        results.set_margin_top(10);
        results.set_margin_bottom(10);
        results.set_margin_start(10);
        results.set_margin_end(10);
        results.set_valign(gtk::Align::Start);

        let empty = adw::StatusPage::builder()
            .icon_name("edit-find-symbolic")
            .title("Search your library")
            .description("Prose, glosses and the words on a diagram.")
            .build();

        let stack = gtk::Stack::new();
        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&results)
            .build();
        stack.add_named(&empty, Some("empty"));
        stack.add_named(&scroller, Some("results"));
        stack.set_visible_child_name("empty");

        let shell = adw::ToolbarView::new();
        shell.add_top_bar(&header);
        shell.set_content(Some(&stack));
        dialog.set_child(Some(&shell));

        {
            let me = self.clone();
            let results = results.clone();
            let stack = stack.clone();
            let empty = empty.clone();
            let dialog = dialog.clone();
            entry.connect_search_changed(move |e| {
                while let Some(row) = results.row_at_index(0) {
                    results.remove(&row);
                }
                let query = e.text().to_string();
                if query.trim().is_empty() {
                    empty.set_title("Search your library");
                    empty.set_description(Some("Prose, glosses and the words on a diagram."));
                    stack.set_visible_child_name("empty");
                    return;
                }
                let hits = library::search(&me.cfg.borrow().outline_dir, &query);
                if hits.is_empty() {
                    empty.set_title("Nothing found");
                    empty.set_description(Some(&format!("No document contains “{query}”.")));
                    stack.set_visible_child_name("empty");
                    return;
                }
                // Enough to answer the question; more than this is a list to
                // scroll rather than an answer.
                for hit in hits.iter().take(200) {
                    let row = adw::ActionRow::builder()
                        .title(glib::markup_escape_text(&hit.context))
                        .subtitle(match hit.kind {
                            library::Kind::Outline => hit.title.clone(),
                            library::Kind::Interlinear => format!("{} — interlinear", hit.title),
                            library::Kind::Diagram => format!("{} — diagram", hit.title),
                        })
                        .activatable(true)
                        .build();
                    let me = me.clone();
                    let dialog = dialog.clone();
                    let path = hit.path.clone();
                    let line = hit.line;
                    row.connect_activated(move |_| {
                        dialog.close();
                        me.open_at(&path, line);
                    });
                    results.append(&row);
                }
                let shown = hits.len().min(200);
                empty.set_title("Nothing found");
                stack.set_visible_child_name("results");
                let _ = shown;
            });
        }
        {
            let shut = dialog.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    shut.close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            dialog.add_controller(keys);
        }

        dialog.present(Some(&self.window));
        entry.grab_focus();
    }

    // ---- what else covers this passage -------------------------------------

    /// The line of the heading the cursor sits under, if any.
    fn section_heading_line(&self) -> Option<usize> {
        let text = self.full_text();
        let kinds = docview::classify(&text);
        let at = (self.cursor_line() as usize).min(kinds.len().saturating_sub(1));
        kinds[..=at]
            .iter()
            .rposition(|k| matches!(k, docview::Line::Heading { .. }))
    }

    /// The passage this section names, exactly as it is written. A reference is
    /// shown back as it was typed: `3-4` in a one-chapter letter is how it is
    /// cited, and normalising it to `1:3-4` would be correcting the user.
    fn section_reference_text(&self) -> Option<String> {
        let text = self.full_text();
        let heading = self.section_heading_line()?;
        // The line beneath the heading if there is one, and otherwise the
        // verses the heading itself ends with.
        match Self::section_ref_line(&text, heading) {
            Some(at) => docview::ref_marker(text.lines().nth(at)?).map(|r| r.to_string()),
            None => {
                let (reference, _) = crate::reference::in_title(&self.section_title()?)?;
                Some(reference.range())
            }
        }
    }

    /// The title of the section the cursor is in, as it reads.
    fn section_title(&self) -> Option<String> {
        let text = self.full_text();
        let heading = self.section_heading_line()?;
        let line = text.lines().nth(heading)?;
        match docview::classify(&text).get(heading) {
            Some(docview::Line::Heading { marker, .. }) => {
                Some(line.chars().skip(*marker).collect::<String>().trim().to_string())
            }
            _ => None,
        }
    }

    /// The line carrying a section's reference marker, if it has one. The
    /// marker belongs to the section it sits in, so the search stops at the
    /// next heading rather than running on into the one below.
    fn section_ref_line(text: &str, heading: usize) -> Option<usize> {
        let kinds = docview::classify(text);
        text.lines()
            .enumerate()
            .skip(heading + 1)
            .take_while(|(i, _)| !matches!(kinds.get(*i), Some(docview::Line::Heading { .. })))
            .find(|(_, line)| docview::ref_marker(line).is_some())
            .map(|(i, _)| i)
    }

    /// The passage the cursor is in, or that the open sheet or diagram is about.
    fn current_reference(&self) -> Option<Reference> {
        if let Some(sheet) = self.sheet.borrow().as_ref() {
            return Reference::parse(&sheet.reference);
        }
        if let Some(diagram) = self.canvas.take() {
            return Reference::parse(&diagram.reference);
        }
        let mut reference = Reference::parse(&self.section_reference_text()?)?;
        if reference.book.is_none() {
            reference.book = self.doc.borrow().title.clone();
        }
        Some(reference)
    }

    /// Write the passage this section is about under its heading, replacing one
    /// already there. Stored as an HTML comment so every other Markdown reader
    /// passes over it.
    fn set_section_reference(&self, text: &str) {
        let Some(heading) = self.section_heading_line() else { return };
        let full = self.full_text();
        let existing = Self::section_ref_line(&full, heading);

        let text = text.trim();
        let buffer = &self.buffer;
        match existing {
            Some(i) => {
                let mut start = buffer.iter_at_line(i as i32).unwrap_or_else(|| buffer.start_iter());
                let mut end = buffer
                    .iter_at_line(i as i32 + 1)
                    .unwrap_or_else(|| buffer.end_iter());
                if text.is_empty() {
                    buffer.delete(&mut start, &mut end);
                } else {
                    buffer.delete(&mut start, &mut end);
                    buffer.insert(&mut start, &format!("<!-- ref: {text} -->\n"));
                }
            }
            None => {
                if text.is_empty() {
                    return;
                }
                let mut at = buffer
                    .iter_at_line(heading as i32 + 1)
                    .unwrap_or_else(|| buffer.end_iter());
                buffer.insert(&mut at, &format!("<!-- ref: {text} -->\n"));
            }
        }
        self.dirty_doc.set(true);
        self.dirty_style.set(true);
    }

    fn show_related(self: &Rc<Self>, anchor: &gtk::Widget) {
        let popover = gtk::Popover::new();
        popover.set_parent(anchor);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
        column.set_margin_top(10);
        column.set_margin_bottom(10);
        column.set_margin_start(10);
        column.set_margin_end(10);
        column.set_size_request(320, -1);

        let here = self.current_reference();
        match &here {
            Some(reference) => {
                let caption = gtk::Label::new(Some(&format!("Also on {reference}")));
                caption.add_css_class("oma-group");
                caption.set_halign(gtk::Align::Start);
                column.append(&caption);

                let all = library::covered(&self.cfg.borrow().outline_dir);
                let mine = self.path.borrow().clone().unwrap_or_default();
                let found = library::related(&all, reference, &mine);
                if found.is_empty() {
                    let none = gtk::Label::new(Some("Nothing else covers it yet."));
                    none.add_css_class("dim-label");
                    none.set_halign(gtk::Align::Start);
                    none.set_wrap(true);
                    column.append(&none);
                } else {
                    let list = gtk::ListBox::new();
                    list.add_css_class("boxed-list");
                    for c in found {
                        let row = adw::ActionRow::builder()
                            .title(c.label())
                            .subtitle(match c.kind {
                                library::Kind::Outline => "outline",
                                library::Kind::Interlinear => "interlinear",
                                library::Kind::Diagram => "diagram",
                            })
                            .activatable(true)
                            .build();
                        let me = self.clone();
                        let popover = popover.clone();
                        let path = c.path.clone();
                        row.connect_activated(move |_| {
                            popover.popdown();
                            me.open(&path);
                        });
                        list.append(&row);
                    }
                    column.append(&list);
                }
            }
            None => {
                let none = gtk::Label::new(Some(
                    "This section does not say which passage it is about.",
                ));
                none.add_css_class("dim-label");
                none.set_halign(gtk::Align::Start);
                none.set_wrap(true);
                column.append(&none);
            }
        }

        // Only an outline section can be named here; a sheet and a diagram are
        // named by their own reference field.
        if self.sheet.borrow().is_none() && self.canvas.take().is_none() && self.path.borrow().is_some()
        {
            column.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
            let caption = gtk::Label::new(Some("This section is about"));
            caption.add_css_class("oma-group");
            caption.set_halign(gtk::Align::Start);
            column.append(&caption);

            let entry = gtk::Entry::builder()
                .placeholder_text("1:1-17, or Jude 4")
                .text(self.section_reference_text().unwrap_or_default())
                .build();
            column.append(&entry);
            let hint = gtk::Label::new(Some(
                "Kept as an HTML comment, so other Markdown readers ignore it. \
                 Leave it empty to remove.",
            ));
            hint.add_css_class("dim-label");
            hint.set_wrap(true);
            hint.set_xalign(0.0);
            hint.set_max_width_chars(40);
            column.append(&hint);

            let me = self.clone();
            let popover_for_entry = popover.clone();
            entry.connect_activate(move |e| {
                me.set_section_reference(&e.text());
                popover_for_entry.popdown();
            });
        }

        popover.set_child(Some(&column));
        popover.connect_closed(|p| p.unparent());
        popover.popup();
    }

    // ---- printing ----------------------------------------------------------

    /// Ask for paper and orientation, then where to put it. Every kind of
    /// document can be printed; what differs is how it is laid out.
    /// Ask what paper, and then either write a PDF or print.
    fn export_pdf(self: &Rc<Self>, print: bool) {
        if self.path.borrow().is_none() {
            self.wtitle.set_subtitle(if print { "Nothing open to print" } else { "Nothing open to export" });
            return;
        }
        let dlg = adw::AlertDialog::new(Some(if print { "Print" } else { "Export as PDF" }), None);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 10);
        column.set_margin_top(6);

        let papers: Vec<&str> = pdfout::Paper::all().iter().map(|p| p.label()).collect();
        let paper = gtk::DropDown::from_strings(&papers);
        paper.set_selected(self.last_paper.get() as u32);
        let turns: Vec<&str> = pdfout::Orientation::all().iter().map(|o| o.label()).collect();
        let turn = gtk::DropDown::from_strings(&turns);
        // A diagram wants the page on its side; prose does not.
        let wide = self.canvas.take().is_some();
        turn.set_selected(if wide { 1 } else { 0 });

        for (caption, widget) in [
            ("Paper", paper.clone().upcast::<gtk::Widget>()),
            ("Orientation", turn.clone().upcast::<gtk::Widget>()),
        ] {
            let label = gtk::Label::new(Some(caption));
            label.add_css_class("oma-group");
            label.set_halign(gtk::Align::Start);
            column.append(&label);
            column.append(&widget);
        }
        dlg.set_extra_child(Some(&column));
        dlg.add_response("cancel", "Cancel");
        dlg.add_response("export", if print { "Print…" } else { "Export" });
        dlg.set_response_appearance("export", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("export"));
        dlg.set_close_response("cancel");

        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer != "export" {
                return;
            }
            let paper = pdfout::Paper::all()[paper.selected() as usize];
            let turn = pdfout::Orientation::all()[turn.selected() as usize];
            me.last_paper.set(paper as u8 as usize);
            match print {
                true => me.print(pdfout::Sheet::new(paper, turn)),
                false => me.choose_pdf_path(pdfout::Sheet::new(paper, turn)),
            }
        });
        dlg.present(Some(&self.window));
    }

    /// Print what is open: it is set on paper as it would be exported, and
    /// that is handed to the printer the print dialog is told to use.
    fn print(self: &Rc<Self>, sheet: pdfout::Sheet) {
        let set = state::state_dir().join("print.pdf");
        if let Some(dir) = set.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = self.set_on_paper(&set, sheet) {
            eprintln!("omaverse: could not set the page for printing: {e}");
            self.toasts.add_toast(adw::Toast::new(&format!("Could not print — {e}")));
            return;
        }
        // On a Mac the Mac's own print panel is shown, not GTK's.
        #[cfg(target_os = "macos")]
        {
            let title = self
                .path
                .borrow()
                .as_ref()
                .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
                .unwrap_or_else(|| "Omaverse".to_string());
            let me = self.clone();
            // After this turn of the loop, so that the dialog that asked for
            // the paper has gone before the panel, which waits, comes up.
            glib::idle_add_local_once(move || match crate::macprint::print(&set, &title) {
                Ok(true) => me.toasts.add_toast(adw::Toast::new("Sent to the printer")),
                // Closing the panel is not a failure, and says nothing.
                Ok(false) => {}
                Err(e) => {
                    eprintln!("omaverse: could not print: {e}");
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not print — {e}")));
                }
            });
        }
        #[cfg(not(target_os = "macos"))]
        self.print_through_gtk(&set);
    }

    /// GTK's print dialog, which on Linux is the desktop's own.
    #[cfg(not(target_os = "macos"))]
    fn print_through_gtk(self: &Rc<Self>, set: &Path) {
        let dialog = gtk::PrintDialog::new();
        dialog.set_title("Print");
        dialog.set_modal(true);
        let me = self.clone();
        dialog.print_file(Some(&self.window), None, &gio::File::for_path(set), gio::Cancellable::NONE, move |done| {
            match done {
                Ok(()) => me.toasts.add_toast(adw::Toast::new("Sent to the printer")),
                // Closing the dialog is not a failure, and says nothing.
                Err(e) if e.matches(gtk::DialogError::Dismissed) || e.matches(gtk::DialogError::Cancelled) => {}
                Err(e) => {
                    eprintln!("omaverse: could not print: {e}");
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not print — {e}")));
                }
            }
        });
    }

    /// Write a sermon out for a word processor: as RTF, or as Word's `.docx`.
    fn export_words(self: &Rc<Self>, kind: &'static str) {
        if !self.writing.get() {
            self.toasts.add_toast(adw::Toast::new("Only a sermon can be exported for a word processor"));
            return;
        }
        let stem = self
            .path
            .borrow()
            .as_ref()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| "sermon".to_string());
        let named = if kind == "docx" { "Word document" } else { "Rich Text" };
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        let filter = gtk::FileFilter::new();
        filter.set_name(Some(named));
        filter.add_suffix(kind);
        filters.append(&filter);
        let dialog = gtk::FileDialog::builder()
            .title(format!("Export as {named}"))
            .accept_label("Export")
            .initial_folder(&self.chooser_start_dir())
            .initial_name(format!("{stem}.{kind}"))
            .filters(&filters)
            .default_filter(&filter)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            let Some(chosen) = res.ok().and_then(|f| f.path()) else { return };
            let path = match chosen.extension().is_some_and(|e| e == kind) {
                true => chosen,
                false => PathBuf::from(format!("{}.{kind}", chosen.to_string_lossy())),
            };
            let full = me.full_text();
            let (title, about) = me.sermon_head(&full);
            let sermon = crate::wordout::read(&full, &title, &about);
            let bytes = match kind {
                "docx" => crate::wordout::docx(&sermon),
                _ => crate::wordout::rtf(&sermon).into_bytes(),
            };
            match crate::atomic_write(&path, &bytes) {
                Ok(()) => me.toasts.add_toast(adw::Toast::new(&format!("Exported {}", me.pretty(&path)))),
                Err(e) => {
                    eprintln!("omaverse: could not export {}: {e}", path.display());
                    me.toasts.add_toast(adw::Toast::new(&format!("Could not export — {e}")));
                }
            }
        });
    }

    /// What goes at the head of a sermon on paper: its name, and what is
    /// recorded of it.
    fn sermon_head(&self, full: &str) -> (String, Vec<String>) {
        let title = crate::parse::parse(full).title.unwrap_or_default();
        let passage = self.path.borrow().as_deref().and_then(passage::folder_of).and_then(|dir| Passage::load(&dir));
        let about = match &passage {
            Some(p) => vec![p.reference.clone(), p.details()],
            None => Vec::new(),
        };
        (title, about)
    }

    fn choose_pdf_path(self: &Rc<Self>, sheet: pdfout::Sheet) {
        let stem = self
            .path
            .borrow()
            .as_ref()
            .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
            .unwrap_or_else(|| "document".to_string());
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        let pdf = gtk::FileFilter::new();
        pdf.set_name(Some("PDF"));
        pdf.add_suffix("pdf");
        filters.append(&pdf);

        let dialog = gtk::FileDialog::builder()
            .title("Export as PDF")
            .accept_label("Export")
            .initial_folder(&self.chooser_start_dir())
            .initial_name(format!("{stem}.pdf"))
            .filters(&filters)
            .default_filter(&pdf)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                me.write_pdf(&path, sheet);
            }
        });
    }

    fn write_pdf(&self, chosen: &Path, sheet: pdfout::Sheet) {
        let text = chosen.to_string_lossy();
        let path = if text.ends_with(".pdf") {
            chosen.to_path_buf()
        } else {
            PathBuf::from(format!("{text}.pdf"))
        };

        let written = self.set_on_paper(&path, sheet);
        self.say_written(&path, written);
    }

    /// Set whatever is open on paper, as a PDF, and say how many pages.
    fn set_on_paper(&self, path: &Path, sheet: pdfout::Sheet) -> Result<usize, gtk::cairo::Error> {
        let path = path.to_path_buf();
        if let Some(doc) = self.sheet.borrow().as_ref() {
            pdfout::export_interlinear(&path, doc, sheet)
        } else if let Some(doc) = self.canvas.take() {
            pdfout::export_diagram(&path, &doc, sheet)
        } else if self.writing.get() {
            // A sermon is set to be preached from, with what is recorded of
            // it at the head of its first page.
            let full = self.full_text();
            let (title, about) = self.sermon_head(&full);
            pdfout::export_sermon(&path, &full, &title, &about, sheet)
        } else {
            // Folding is for reading, not for printing: the whole outline goes.
            let full = self.full_text();
            let title = crate::parse::parse(&full).title.unwrap_or_default();
            pdfout::export_outline(&path, &full, &title, sheet)
        }
    }

    fn say_written(&self, path: &Path, written: Result<usize, gtk::cairo::Error>) {
        match written {
            Ok(pages) => {
                let leaves = if pages == 1 { "page" } else { "pages" };
                self.wtitle
                    .set_subtitle(&format!("{} — {pages} {leaves}", self.pretty(&path)));
                self.wtitle.remove_css_class("oma-error");
                let toast = adw::Toast::new(&format!("Exported {}", self.pretty(&path)));
                self.toasts.add_toast(toast);
            }
            Err(e) => {
                eprintln!("omaverse: could not export {}: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Could not export — {e}"));
                self.wtitle.add_css_class("oma-error");
            }
        }
    }

    // ---- diagrams ----------------------------------------------------------

    /// Start a diagram from the sheet that is open: the same passage, every
    /// word already to hand in the bank.
    fn make_diagram(self: &Rc<Self>) {
        let Some(sheet) = self.sheet.borrow().clone() else {
            self.wtitle
                .set_subtitle("Open an interlinear first — a diagram starts from its words");
            return;
        };
        let source = self
            .path
            .borrow()
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().to_string());
        let reference = sheet.reference.clone();
        let diagram = Diagram::from_interlinear(&sheet, source);

        // In a passage the diagram goes beside its sheet under the same
        // language, so there is nothing to ask.
        let home = self.path.borrow().as_deref().and_then(passage::folder_of);
        if let Some(dir) = home {
            self.create_diagram_at(&dir.join(Piece::Diagram(sheet.language).file_name()), diagram);
            return;
        }

        let safe: String = reference
            .chars()
            .map(|c| if std::path::is_separator(c) || c == ':' { '-' } else { c })
            .collect();
        let filters = gio::ListStore::new::<gtk::FileFilter>();
        let toml = gtk::FileFilter::new();
        toml.set_name(Some("Diagram"));
        toml.add_suffix("toml");
        filters.append(&toml);

        let dialog = gtk::FileDialog::builder()
            .title("New diagram")
            .accept_label("Create")
            .initial_folder(&self.chooser_start_dir())
            .initial_name(format!("{safe} diagram.toml"))
            .filters(&filters)
            .default_filter(&toml)
            .modal(true)
            .build();
        let me = self.clone();
        dialog.save(Some(&self.window), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                me.create_diagram_at(&path, diagram);
            }
        });
    }

    fn create_diagram_at(&self, chosen: &Path, diagram: Diagram) {
        let text = chosen.to_string_lossy();
        let path = if text.ends_with(".toml") {
            chosen.to_path_buf()
        } else {
            PathBuf::from(format!("{text}.toml"))
        };
        // The same rule as everywhere: never write over something already there.
        if std::fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false) {
            self.refresh_library();
            self.open(&path);
            self.wtitle
                .set_subtitle(&format!("{} — opened the existing diagram", self.pretty(&path)));
            return;
        }
        if let Err(e) = crate::atomic_write(&path, diagram.to_toml().as_bytes()) {
            eprintln!("omaverse: could not create {}: {e}", path.display());
            self.wtitle.set_subtitle(&format!("Could not create — {e}"));
            self.wtitle.add_css_class("oma-error");
            return;
        }
        self.refresh_library();
        self.open(&path);
    }

    /// Open a file named relative to the open document's own folder. The link
    /// from a diagram back to its sheet is stored as a bare file name so the
    /// pair can be moved or copied together.
    fn open_beside(&self, name: &str) {
        let Some(dir) = self.path.borrow().as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()))
        else {
            return;
        };
        let target = dir.join(name);
        if target.exists() {
            self.open(&target);
        } else {
            self.wtitle
                .set_subtitle(&format!("{name} is not beside this diagram"));
        }
    }

    /// Re-read the sheet a diagram came from. A diagram is made once and then
    /// worked on for a long time, while the sheet underneath it keeps being
    /// corrected; without this the two drift apart silently.
    fn resync_diagram(&self, name: &str) {
        let Some(dir) = self.path.borrow().as_ref().and_then(|p| p.parent().map(|d| d.to_path_buf()))
        else {
            return;
        };
        let target = dir.join(name);
        let Ok(text) = std::fs::read_to_string(&target) else {
            self.wtitle.set_subtitle(&format!("{name} is not beside this diagram"));
            return;
        };
        let sheet = match Interlinear::parse(&text) {
            Ok(s) => s,
            Err(e) => {
                self.wtitle.set_subtitle(&format!("Could not read {name} — {e}"));
                self.wtitle.add_css_class("oma-error");
                return;
            }
        };
        let Some(mut diagram) = self.canvas.take() else { return };
        let report = diagram.sync_from(&sheet);
        if !report.is_nothing() {
            self.canvas.apply(diagram);
        }
        self.toasts.add_toast(adw::Toast::new(&report.summary()));
    }

    fn open_diagram(&self, path: &PathBuf) {
        let src = std::fs::read_to_string(path).unwrap_or_default();
        let diagram = match Diagram::parse(&src) {
            Ok(d) => d,
            Err(e) => {
                eprintln!("omaverse: {} is not a readable diagram: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Could not read — {e}"));
                self.wtitle.add_css_class("oma-error");
                return;
            }
        };
        *self.sheet.borrow_mut() = None;
        self.to_diagram.set_visible(false);
        self.to_sheet.set_visible(diagram.source.is_some());
        self.rows_btn.set_visible(false);
        self.step_btn.set_active(false);
        self.step_btn.set_visible(false);
        self.related_btn.set_visible(true);
        self.fold_btn.set_visible(false);
        *self.path.borrow_mut() = Some(path.clone());
        self.record_stamp(path);
        self.conflict.set(false);

        let reference = diagram.reference.clone();
        self.wtitle.set_title(&reference);
        self.wtitle.set_subtitle(&self.pretty(path));
        self.wtitle.remove_css_class("oma-error");
        self.window
            .set_title(Some(&format!("{reference} — Omaverse")));

        // The bank reads in the passage's own direction.
        let rtl = diagram
            .words
            .first()
            .map(|w| w.text.chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c)))
            .unwrap_or(false);
        self.canvas.show(diagram, rtl);
        self.stack.set_visible_child_name("diagram");
        self.split.set_show_sidebar(true);

        state::push_recent(&mut self.recent.borrow_mut(), path);
        self.save_window_state();
    }

    fn save_diagram(&self, path: &Path, diagram: &Diagram) {
        match crate::atomic_write(path, diagram.to_toml().as_bytes()) {
            Ok(()) => {
                self.record_stamp(path);
                self.wtitle.set_subtitle(&self.pretty(path));
                self.wtitle.remove_css_class("oma-error");
            }
            Err(e) => {
                eprintln!("omaverse: could not save {}: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Not saved — {e}"));
                self.wtitle.add_css_class("oma-error");
            }
        }
    }

    /// Open a sheet. It has no outline and no folding; the whole window is the
    /// passage.
    fn open_interlinear(&self, path: &PathBuf) {
        let src = std::fs::read_to_string(path).unwrap_or_default();
        let sheet = match Interlinear::parse(&src) {
            Ok(sheet) => sheet,
            Err(e) => {
                eprintln!("omaverse: {} is not a readable sheet: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Could not read — {e}"));
                self.wtitle.add_css_class("oma-error");
                return;
            }
        };
        *self.path.borrow_mut() = Some(path.clone());
        self.record_stamp(path);
        self.conflict.set(false);

        self.wtitle.set_title(&sheet.reference);
        self.wtitle.set_subtitle(&self.pretty(path));
        self.wtitle.remove_css_class("oma-error");
        self.window
            .set_title(Some(&format!("{} — Omaverse", sheet.reference)));

        self.canvas.clear();
        *self.sheet.borrow_mut() = None;
        self.sheet_history.borrow_mut().clear();
        self.step_btn.set_active(false);
        self.step_btn.set_visible(true);
        self.grid.show(&sheet);
        *self.sheet.borrow_mut() = Some(sheet);
        self.to_diagram.set_visible(true);
        self.to_sheet.set_visible(false);
        self.rows_btn.set_visible(true);
        self.related_btn.set_visible(true);
        self.fold_btn.set_visible(false);
        self.stack.set_visible_child_name("interlinear");
        self.split.set_show_sidebar(true);

        state::push_recent(&mut self.recent.borrow_mut(), path);
        self.save_window_state();
    }

    /// Tell the reader which of the sitting's passages it has been given.
    fn tell_reader_its_place(&self, passage: &str) {
        let place = self.planner.sitting().and_then(|(_, _, _, next)| {
            let at = next.iter().position(|(name, _, _)| name == passage)?;
            Some((at + 1, next.len()))
        });
        self.reader.set_plan_place(place);
    }

    /// Where the window is, as a trail: the folders a document is in under
    /// the Library and then what it is, or the page and what it shows.
    fn trail(&self, page: &str) -> Vec<String> {
        let title = self.wtitle.title().to_string();
        let Some(path) = self.path.borrow().clone() else {
            return match page {
                "reader" => vec!["Read".to_string(), title],
                "bible" => vec!["Bible".to_string(), title],
                _ => vec![title],
            };
        };
        let root = self.cfg.borrow().outline_dir.clone();
        let mut parts: Vec<String> = path
            .parent()
            .and_then(|folder| folder.strip_prefix(&root).ok())
            .map(|rest| rest.iter().map(|part| part.to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        // A passage's own sermon or study is that, whatever its file is called.
        let last = if passage::is_main(&path) {
            passage::folder_of(&path)
                .and_then(|folder| passage::Passage::load(&folder))
                .map(|p| p.form().to_string())
                .unwrap_or_else(|| "Sermon".to_string())
        } else {
            let stem = passage::piece_label(&path);
            match parts.last() {
                Some(folder) if *folder == stem || *folder == title => "Outline".to_string(),
                _ if parts.is_empty() => title,
                _ => stem,
            }
        };
        parts.push(last);
        parts
    }

    fn pretty(&self, path: &Path) -> String {
        match path.strip_prefix(state::home()) {
            Ok(rest) => format!("~/{}", rest.display()),
            Err(_) => path.display().to_string(),
        }
    }

    // ---- library -----------------------------------------------------------

    fn refresh_library(&self) {
        // Rows only: the list also holds its context menu as a child, and a
        // ListBox refuses to remove anything that is not a row — so clearing by
        // first_child never terminates.
        while let Some(row) = self.libbox.row_at_index(0) {
            self.libbox.remove(&row);
        }
        let mut paths: Vec<Option<PathBuf>> = Vec::new();
        let mut passages: Vec<(i32, PathBuf)> = Vec::new();
        let mut heads: Vec<(i32, String)> = Vec::new();
        let mut under: Vec<Vec<String>> = Vec::new();
        let mut arrows: Vec<(String, gtk::Image)> = Vec::new();
        let groups = library::scan(&self.cfg.borrow().outline_dir);

        if groups.is_empty() {
            paths.push(None);
            under.push(Vec::new());
            self.libbox.append(&plain_row(
                &format!(
                    "No documents in\n{}\n\nPick another folder from the document menu.",
                    self.pretty(&self.cfg.borrow().outline_dir)
                ),
                &["dim-label"],
                true,
            ));
        }
        for g in groups {
            // What a book holds sits under its name, a step in; what is in no
            // book starts at the edge.
            let mut above: Vec<String> = Vec::new();
            if let Some(name) = &g.name {
                let key = format!("book:{name}");
                let (row, arrow) = group_row(&name.to_uppercase());
                heads.push((paths.len() as i32, key.clone()));
                arrows.push((key.clone(), arrow));
                paths.push(None);
                under.push(Vec::new());
                self.libbox.append(&row);
                above.push(key);
            }
            let level = above.len() as i32;
            for e in &g.entries {
                paths.push(Some(e.path.clone()));
                under.push(above.clone());
                self.libbox.append(&entry_row(&e.title, Some(e.kind), level));
            }
            for worked in &g.passages {
                let key = worked.dir.to_string_lossy().to_string();
                passages.push((paths.len() as i32, worked.dir.clone()));
                heads.push((paths.len() as i32, key.clone()));
                paths.push(None);
                under.push(above.clone());
                // Under a book the verses are enough; a passage in no book
                // has to say which book it means.
                let label = match &g.name {
                    Some(_) => worked.passage.label(),
                    None if worked.passage.reference.trim().is_empty() => worked.passage.label(),
                    None => {
                        let named = match &worked.passage.title {
                            Some(t) => format!("{} — {t}", worked.passage.reference),
                            None => worked.passage.reference.clone(),
                        };
                        match &worked.passage.form {
                            Some(form) => format!("{named} · {form}"),
                            None => named,
                        }
                    }
                };
                let (row, arrow) =
                    passage_row(&label, &worked.dir, &worked.passage.details(), worked.passage.form(), level);
                arrows.push((key.clone(), arrow));
                self.libbox.append(&row);
                let mut within = above.clone();
                within.push(key);
                for e in &worked.entries {
                    paths.push(Some(e.path.clone()));
                    under.push(within.clone());
                    // By what it is, not by its own title: that is the
                    // passage's reference, which the heading above already says.
                    let piece = passage::piece_label(&e.path);
                    let row = entry_row(&piece, None, level + 1);
                    row.add_css_class("oma-piece");
                    self.libbox.append(&row);
                }
            }
        }
        let outside: Vec<PathBuf> = self
            .recent
            .borrow()
            .iter()
            .filter(|p| !p.starts_with(&self.cfg.borrow().outline_dir) && p.exists())
            .cloned()
            .collect();
        if !outside.is_empty() {
            let key = "recent".to_string();
            let (row, arrow) = group_row("RECENT");
            heads.push((paths.len() as i32, key.clone()));
            arrows.push((key.clone(), arrow));
            paths.push(None);
            under.push(Vec::new());
            self.libbox.append(&row);
            for p in outside {
                let row = entry_row(&library::title_of(&p), library::kind_of(&p), 1);
                row.set_tooltip_text(Some(&self.pretty(&p)));
                paths.push(Some(p));
                under.push(vec![key.clone()]);
                self.libbox.append(&row);
            }
        }
        *self.lib_paths.borrow_mut() = paths;
        *self.lib_passages.borrow_mut() = passages;
        *self.lib_heads.borrow_mut() = heads;
        *self.lib_under.borrow_mut() = under;
        *self.lib_arrows.borrow_mut() = arrows;
        self.fold_library();
        // A sermon's day may be what changed.
        if self.stack.visible_child_name().as_deref() == Some("sermons") {
            self.sermons.refresh();
        }
    }

    /// Show the rows of the sidebar that are under nothing closed, and turn
    /// each heading's arrow the way it now stands.
    fn fold_library(&self) {
        let closed = self.lib_closed.borrow();
        for (index, under) in self.lib_under.borrow().iter().enumerate() {
            if let Some(row) = self.libbox.row_at_index(index as i32) {
                row.set_visible(!under.iter().any(|key| closed.contains(key)));
            }
        }
        for (key, arrow) in self.lib_arrows.borrow().iter() {
            arrow.set_icon_name(Some(if closed.contains(key) { "pan-end-symbolic" } else { "pan-down-symbolic" }));
        }
    }

    fn on_library_activated(self: &Rc<Self>, row: &gtk::ListBoxRow) {
        let idx = row.index();
        if idx < 0 {
            return;
        }
        // A heading opens and closes what is under it.
        let head = self.lib_heads.borrow().iter().find(|(index, _)| *index == idx).map(|(_, key)| key.clone());
        if let Some(key) = head {
            {
                let mut closed = self.lib_closed.borrow_mut();
                if !closed.remove(&key) {
                    closed.insert(key);
                }
            }
            self.fold_library();
            self.save_window_state();
            return;
        }
        let Some(path) = self.lib_paths.borrow().get(idx as usize).cloned().flatten() else {
            return;
        };
        // Opening tears down and rebuilds both panes; the same reasoning as the
        // drop handler applies, so it waits until this signal has returned.
        let me = self.clone();
        glib::idle_add_local_once(move || me.open(&path));
    }

    // ---- watching the file ------------------------------------------------

    /// Notice a write by anything other than omaverse.
    fn check_disk(self: &Rc<Self>) {
        if self.conflict.get() {
            // save_doc already refused to write. Put the question to the user,
            // once.
            if !self.conflict_asked.replace(true) {
                if let Some(path) = self.path.borrow().clone() {
                    self.show_conflict(&path);
                }
            }
            return;
        }
        let Some(path) = self.path.borrow().clone() else { return };
        // A missing file is left alone: Dropbox and editors both replace files
        // by rename, so a brief gap is normal and not something to react to.
        let Some(now) = stamp_of(&path) else { return };
        let known = *self.disk_stamp.borrow();
        match known {
            None => *self.disk_stamp.borrow_mut() = Some(now),
            Some(known) if known == now => {}
            Some(_) => {
                if self.dirty_doc.get() {
                    // Unsaved edits here and a new version there.
                    self.conflict.set(true);
                    self.conflict_asked.set(true);
                    self.show_conflict(&path);
                } else {
                    self.reload_from_disk(&path);
                }
            }
        }
    }

    fn record_stamp(&self, path: &Path) {
        *self.disk_stamp.borrow_mut() = stamp_of(path);
    }

    fn reload_from_disk(&self, path: &Path) {
        let Ok(src) = std::fs::read_to_string(path) else { return };
        let offset = self.buffer.iter_at_mark(&self.buffer.get_insert()).offset();
        // Marks into the old content are about to be invalid.
        self.folds.borrow_mut().clear();
        self.set_text(&src);
        *self.doc.borrow_mut() = parse::parse(&src);
        self.prune_collapsed();
        self.rebuild_tree();
        self.apply_folds();
        let mut at = self.buffer.iter_at_offset(offset.min(self.buffer.char_count()));
        self.buffer.place_cursor(&at);
        self.view.scroll_to_iter(&mut at, 0.0, true, 0.0, 0.3);
        self.record_stamp(path);
        self.wtitle
            .set_subtitle(&format!("{} — reloaded, it changed on disk", self.pretty(path)));
    }

    fn show_conflict(self: &Rc<Self>, path: &Path) {
        let name = path
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "This outline".into());
        let dlg = adw::AlertDialog::new(
            Some(&format!("{name} changed on disk")),
            Some(
                "Something else wrote this file while you were editing it, most likely \
Dropbox syncing a change from another machine. Whichever version you set aside is \
kept, so neither is lost.",
            ),
        );
        dlg.add_response("theirs", "Load theirs");
        dlg.add_response("mine", "Keep mine");
        dlg.set_response_appearance("mine", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("mine"));
        dlg.set_close_response("mine");
        let me = self.clone();
        let path = path.to_path_buf();
        dlg.connect_response(None, move |_, resp| me.resolve_conflict(&path, resp));
        dlg.present(Some(&self.window));
    }

    fn resolve_conflict(&self, path: &Path, choice: &str) {
        self.conflict_asked.set(false);
        self.wtitle.remove_css_class("oma-error");
        if choice == "theirs" {
            let kept = state::conflict_backup(path, "mine");
            let _ = crate::atomic_write(&kept, self.full_text().as_bytes());
            self.conflict.set(false);
            self.dirty_doc.set(false);
            self.reload_from_disk(path);
            self.wtitle
                .set_subtitle(&format!("Loaded from disk — yours kept at {}", self.pretty(&kept)));
        } else {
            if let Ok(theirs) = std::fs::read(path) {
                let kept = state::conflict_backup(path, "theirs");
                let _ = crate::atomic_write(&kept, &theirs);
                self.conflict.set(false);
                self.save_doc();
                self.dirty_doc.set(false);
                self.wtitle
                    .set_subtitle(&format!("Kept yours — theirs at {}", self.pretty(&kept)));
                return;
            }
            self.conflict.set(false);
            self.save_doc();
            self.dirty_doc.set(false);
        }
    }

    // ---- saving ------------------------------------------------------------

    /// Save what is in the buffer, verbatim. Typing is never reformatted
    /// underneath the cursor; only structural commands rewrite the text.
    fn save_doc(&self) {
        let Some(path) = self.path.borrow().clone() else { return };
        // Refuse to write over something written by anything else. This has to
        // live here rather than in the watch timer: autosave runs more often
        // than any sensible watch interval, so a timer always loses the race.
        if let (Some(now), Some(known)) = (stamp_of(&path), *self.disk_stamp.borrow()) {
            if now != known {
                self.conflict.set(true);
                self.wtitle
                    .set_subtitle(&format!("{} — changed on disk, not saved", self.pretty(&path)));
                self.wtitle.add_css_class("oma-error");
                return;
            }
        }
        if self.sheet.borrow().is_some() {
            self.save_sheet(&path);
            return;
        }
        if let Some(diagram) = self.canvas.take() {
            self.save_diagram(&path, &diagram);
            return;
        }
        let mut text = self.full_text();
        if !text.ends_with('\n') && !text.is_empty() {
            text.push('\n');
        }
        match crate::atomic_write(&path, text.as_bytes()) {
            Ok(()) => {
                self.record_stamp(&path);
                self.wtitle.set_subtitle(&self.pretty(&path));
                self.wtitle.remove_css_class("oma-error");
            }
            Err(e) => {
                eprintln!("omaverse: could not save {}: {e}", path.display());
                self.wtitle.set_subtitle(&format!("Not saved — {e}"));
                self.wtitle.add_css_class("oma-error");
            }
        }
    }

    fn save_state(&self) {
        if let Some(path) = self.path.borrow().clone() {
            state::save_doc_state(&path, &self.dstate.borrow());
        }
    }

    fn save_window_state(&self) {
        let (w, h) = self.window.default_size();
        state::save_window_state(&state::WindowState {
            width: Some(w),
            height: Some(h),
            paned: Some(self.paned.position()),
            sidebar_open: Some(self.split.shows_sidebar()),
            last_file: self.path.borrow().clone(),
            recent: self.recent.borrow().clone(),
            write_size: Some(self.write_size.get()),
            grammar: Some(self.grammar_on.get()),
            write_face: Some(if self.write_serif.get() { "serif" } else { "mono" }.to_string()),
            write_width: WRITE_COLUMNS
                .iter()
                .find(|(_, _, wide)| *wide == self.write_column.get())
                .map(|(name, _, _)| name.to_string()),
            beside_open: Some(self.beside_btn.is_active()),
            beside_size: Some(self.beside_size.get()),
            library_closed: {
                let mut closed: Vec<String> = self.lib_closed.borrow().iter().cloned().collect();
                closed.sort();
                closed
            },
            light: Some(LIGHT.load(std::sync::atomic::Ordering::Relaxed)),
            beside_choice: Some(self.beside_choice.borrow().clone()).filter(|c| !c.is_empty()),
        });
    }
}

/// Modification time in nanoseconds plus length: enough to catch a rewrite that
/// happens within the same second, which Dropbox routinely does.
fn stamp_of(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let nanos = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as u64;
    Some((nanos, meta.len()))
}

/// Replace `==words==[^id]` with just the words, leaving the text readable.
fn unwrap_anchor(text: &str, id: &str) -> String {
    text.lines()
        .map(|line| {
            match docview::anchors(line).into_iter().find(|a| a.id == id) {
                None => line.to_string(),
                Some(a) => {
                    let chars: Vec<char> = line.chars().collect();
                    let before: String = chars[..a.span.0].iter().collect();
                    let words: String = chars[a.text.0..a.text.1].iter().collect();
                    let after: String = chars[a.span.1..].iter().collect();
                    format!("{before}{words}{after}")
                }
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// A disclosure triangle: pointing down when open, right when closed.
fn triangle(cr: &gtk4::cairo::Context, x: f64, y: f64, open: bool) {
    let size = 4.0;
    if open {
        cr.move_to(x - size, y - size / 2.0);
        cr.line_to(x + size, y - size / 2.0);
        cr.line_to(x, y + size * 0.9);
    } else {
        cr.move_to(x - size / 2.0, y - size);
        cr.line_to(x + size * 0.9, y);
        cr.line_to(x - size / 2.0, y + size);
    }
    cr.close_path();
}

/// How far each step down the Library is set in, and the room an arrow takes
/// with the gap after it.
const LIB_STEP: i32 = 16;
const LIB_ARROW: i32 = 18;

/// The arrow on a heading of the Library, `level` steps in.
fn lib_arrow(level: i32) -> gtk::Image {
    let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
    arrow.set_pixel_size(12);
    arrow.set_margin_start(4 + level * LIB_STEP);
    arrow.set_margin_end(LIB_ARROW - 12);
    arrow.add_css_class("oma-arrow");
    arrow
}

/// A document in the sidebar, `level` steps in: its name stands under the
/// name of the heading it belongs to. An interlinear and the diagram made from
/// it carry the same reference, so the kind is spelled out beside the title
/// rather than left to be guessed.
fn entry_row(title: &str, kind: Option<library::Kind>, level: i32) -> gtk::ListBoxRow {
    let nested = level > 1;
    let label = gtk::Label::builder()
        .label(title)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(pango::EllipsizeMode::End)
        .margin_start(4 + level * LIB_STEP + LIB_ARROW)
        .margin_top(if nested { 4 } else { 6 })
        .margin_bottom(if nested { 4 } else { 6 })
        .build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.set_margin_end(12);
    line.append(&label);
    if let Some(tag) = match kind {
        Some(library::Kind::Interlinear) => Some("sheet"),
        Some(library::Kind::Diagram) => Some("diagram"),
        _ => None,
    } {
        let badge = gtk::Label::new(Some(tag));
        badge.add_css_class("oma-badge");
        badge.set_valign(gtk::Align::Center);
        line.append(&badge);
    }
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&line));
    row
}

/// A passage in the Library: its verses, an arrow that opens and closes what
/// has been made for it, and a + for starting the next piece of work on it.
fn passage_row(label: &str, dir: &Path, details: &str, form: &str, level: i32) -> (gtk::ListBoxRow, gtk::Image) {
    let name = gtk::Label::builder()
        .label(label)
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(pango::EllipsizeMode::End)
        .build();
    name.add_css_class("oma-passage");
    // Pointing at a passage says what is recorded about its sermon.
    if details.is_empty() {
        name.set_tooltip_text(Some(label));
    } else {
        name.set_tooltip_text(Some(&format!("{label}\n{details}")));
    }

    let target = dir.to_string_lossy().to_string().to_variant();
    let menu = gio::Menu::new();
    for (text, action) in [
        ("New interlinear…", "win.passage-sheet"),
        ("Notes", "win.passage-notes"),
        (form, "win.passage-sermon"),
    ] {
        let item = gio::MenuItem::new(Some(text), None);
        item.set_action_and_target_value(Some(action), Some(&target));
        menu.append_item(&item);
    }
    let about = gio::Menu::new();
    let item = gio::MenuItem::new(Some("Details…"), None);
    item.set_action_and_target_value(Some("win.passage-details"), Some(&target));
    about.append_item(&item);
    menu.append_section(None, &about);
    let add = gtk::MenuButton::builder()
        .icon_name("list-add-symbolic")
        .tooltip_text("Add to this passage")
        .menu_model(&menu)
        .valign(gtk::Align::Center)
        .build();
    add.add_css_class("flat");
    add.add_css_class("oma-passage-add");

    let arrow = lib_arrow(level);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.set_margin_end(6);
    line.set_margin_top(3);
    line.set_margin_bottom(3);
    line.append(&arrow);
    line.append(&name);
    line.append(&add);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&line));
    // Pressing it opens and closes it; it is not itself a document.
    row.set_selectable(false);
    (row, arrow)
}

/// The name of a book, or of another gathering of documents, with an arrow
/// that opens and closes what is under it.
fn group_row(text: &str) -> (gtk::ListBoxRow, gtk::Image) {
    let label = gtk::Label::builder().label(text).xalign(0.0).hexpand(true).build();
    label.add_css_class("oma-group");
    let arrow = lib_arrow(0);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    line.set_margin_end(12);
    line.set_margin_top(8);
    line.set_margin_bottom(4);
    line.append(&arrow);
    line.append(&label);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&line));
    row.set_selectable(false);
    (row, arrow)
}

fn plain_row(text: &str, classes: &[&str], wrap: bool) -> gtk::ListBoxRow {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(wrap)
        .margin_start(12)
        .margin_end(12)
        .margin_top(10)
        .margin_bottom(2)
        .build();
    for c in classes {
        label.add_css_class(c);
    }
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&label));
    row.set_selectable(false);
    row.set_activatable(false);
    row
}

fn count_descendants(n: &crate::model::Node) -> usize {
    n.children.len() + n.children.iter().map(count_descendants).sum::<usize>()
}

/// Put a sermon's column in the middle of the room there is: as many
/// characters wide as was chosen, or as near as the window allows.
fn fit_column(view: &gtk::TextView, scroll: &gtk::ScrolledWindow, wide: i32) {
    let width = scroll.width();
    if width <= 0 {
        return;
    }
    let character = view.create_pango_layout(Some("0")).pixel_size().0.max(1);
    // A narrow column keeps a good margin either side; a wider one was asked
    // for, and may run nearer the edge.
    let spare = if wide <= WRITE_COLUMNS[0].2 { character * 20 } else { character * 4 };
    let column = (character * wide).min((width - spare).max(360)).min((width - 48).max(0));
    let side = ((width - column) / 2).max(12);
    if view.left_margin() != side {
        view.set_left_margin(side);
        view.set_right_margin(side);
    }
}

/// Put a line of an outline into a page for reading: its emphasis drawn, and
/// the marks that made it, and those of a note, left out.
fn insert_marked(buffer: &gtk::TextBuffer, end: &mut gtk::TextIter, line: &str, base: &str) {
    let chars: Vec<char> = line.chars().collect();
    let mut looks: Vec<Vec<&str>> = vec![Vec::new(); chars.len()];
    let mut hidden = vec![false; chars.len()];
    for span in docview::emphasis(line) {
        let tag = match span.kind {
            docview::Emphasis::Strong => "strong",
            docview::Emphasis::Em => "em",
            docview::Emphasis::Code => "code",
            docview::Emphasis::Underline => "underline",
        };
        for look in looks.iter_mut().take(span.text.1).skip(span.text.0) {
            look.push(tag);
        }
        for at in (span.whole.0..span.text.0).chain(span.text.1..span.whole.1) {
            hidden[at] = true;
        }
    }
    for anchor in docview::anchors(line) {
        for at in (anchor.span.0..anchor.text.0).chain(anchor.text.1..anchor.span.1) {
            hidden[at] = true;
        }
    }
    let mut at = 0;
    while at < chars.len() {
        let mut to = at + 1;
        while to < chars.len() && hidden[to] == hidden[at] && looks[to] == looks[at] {
            to += 1;
        }
        if !hidden[at] {
            let run: String = chars[at..to].iter().collect();
            let mut tags = vec![base];
            tags.extend(looks[at].iter());
            buffer.insert_with_tags_by_name(end, &run, &tags);
        }
        at = to;
    }
    buffer.insert_with_tags_by_name(end, "\n", &[base]);
}

/// The text of a line that has just been put into a buffer, without its end.
fn line_put(buffer: &gtk::TextBuffer, from: i32, to: i32) -> Vec<char> {
    let text = buffer.text(&buffer.iter_at_offset(from), &buffer.iter_at_offset(to), false);
    text.trim_end_matches('\n').chars().collect()
}

/// Set the verses a heading ends with back from its name: `— 1:2-2:3`.
fn quiet_reference(buffer: &gtk::TextBuffer, from: i32, to: i32) {
    let line: String = line_put(buffer, from, to).into_iter().collect();
    let Some((_, name)) = crate::reference::in_title(&line) else { return };
    if name.is_empty() || !line.starts_with(&name) {
        return;
    }
    let start = from + name.chars().count() as i32;
    let end = from + line.trim_end().chars().count() as i32;
    buffer.apply_tag_by_name("outline-ref", &buffer.iter_at_offset(start), &buffer.iter_at_offset(end));
}

/// Make the verse numbers in a line of scripture small: a number, or a
/// chapter and verse, tied to the word after it by a space that does not break.
fn quiet_verses(buffer: &gtk::TextBuffer, from: i32, to: i32) {
    let chars = line_put(buffer, from, to);
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].is_ascii_digit() || (at > 0 && chars[at - 1].is_alphanumeric()) {
            at += 1;
            continue;
        }
        let mut end = at;
        while end < chars.len() && (chars[end].is_ascii_digit() || chars[end] == ':') {
            end += 1;
        }
        if chars.get(end) == Some(&'\u{a0}') {
            buffer.apply_tag_by_name(
                "outline-verse",
                &buffer.iter_at_offset(from + at as i32),
                &buffer.iter_at_offset(from + end as i32),
            );
        }
        at = end.max(at + 1);
    }
}
