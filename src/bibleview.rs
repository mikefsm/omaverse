//! The Bible in English on the screen: a chapter or a day's reading set as a
//! page to be read, with what belongs to a verse in a pane beside it.
//!
//! The page is for reading and is kept plain. Click a verse and the pane
//! shows what there is on it: your notes, the translators' notes, where else
//! to look, and its words in Hebrew or Greek. Drag over words and give them
//! a colour.
//!
//! The page is a text view, as the other reader's is: a long chapter has to
//! wrap and scroll as text does.

use crate::bible::{self, Bible, Block, CrossRefs, Kind, Marks, Note, Passage, Span, Version, BOOKS};
use crate::bibleplan::{self, Plan, Ready};
use crate::source::Corpus;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::{AdwDialogExt, AlertDialogExt};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Something that has to be fetched before it can be shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fetch {
    Version(Version),
    CrossRefs,
    Original(Corpus),
}

type OnFetch = RefCell<Option<Box<dyn Fn(Fetch)>>>;

/// Where reading was left, and how the page was set.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Place {
    version: String,
    book: String,
    chapter: u16,
    #[serde(default = "default_size")]
    size: i32,
    /// A verse to a line, in place of paragraphs.
    #[serde(default)]
    by_line: bool,
    #[serde(default = "yes")]
    numbers: bool,
    #[serde(default = "yes")]
    cross: bool,
    #[serde(default = "yes")]
    pane: bool,
}

fn default_size() -> i32 {
    14
}

fn yes() -> bool {
    true
}

impl Default for Place {
    fn default() -> Place {
        Place {
            version: "bsb".into(),
            book: "JHN".into(),
            chapter: 1,
            size: default_size(),
            by_line: false,
            numbers: true,
            cross: true,
            pane: true,
        }
    }
}

/// A word on the page: where it stands in the buffer and in the text.
#[derive(Clone, Copy, Debug)]
struct Word {
    from: i32,
    to: i32,
    book: usize,
    chapter: u16,
    verse: u16,
    word: u16,
}

impl Word {
    fn at(&self) -> bible::At {
        [self.chapter, self.verse, self.word]
    }
}

/// The colours a stretch of words can be given, and how each is laid on.
const COLOURS: [(&str, &str, &str); 5] = [
    ("yellow", "Yellow", "rgba(250,204,21,0.42)"),
    ("green", "Green", "rgba(74,200,120,0.38)"),
    ("blue", "Blue", "rgba(96,165,250,0.40)"),
    ("pink", "Pink", "rgba(244,114,182,0.38)"),
    ("orange", "Orange", "rgba(251,146,60,0.42)"),
];

/// How many verses a search shows at first, and how many more each time
/// more are asked for.
const FIRST_HITS: usize = 120;

/// What was searched for, and the verses that have it.
struct Found {
    typed: String,
    query: bible::Query,
    hits: Vec<(usize, u16, u16)>,
}

/// How many cross references are shown before the rest are asked for.
const FIRST_REFS: usize = 8;

pub struct BibleView {
    pub root: gtk::Box,
    inner: Rc<Inner>,
}

struct Inner {
    library: RefCell<PathBuf>,
    place: RefCell<Place>,
    marks: RefCell<Marks>,
    bible: RefCell<Option<Bible>>,
    cross: RefCell<Option<CrossRefs>>,
    /// A day's reading from the plan, shown in place of one chapter, and
    /// what it is called.
    reading: RefCell<Option<(Vec<Passage>, String)>>,
    /// The plan, where there is one, and which of its tracks is being read.
    plan: RefCell<Option<Plan>>,
    track: Cell<Option<usize>>,
    strip: gtk::Box,
    /// The last search; whether the pane is showing it and not a verse; how
    /// much of the Bible it was made in, and the book that was open then.
    found: RefCell<Option<Found>>,
    searching: Cell<bool>,
    scope: Cell<u32>,
    scope_book: Cell<usize>,
    hits_shown: Cell<usize>,
    search: gtk::SearchEntry,
    words: RefCell<Vec<Word>>,
    /// The verse in hand: book, chapter and verse.
    chosen: Cell<Option<(usize, u16, u16)>>,
    /// Where a cross reference was followed from, to go back to.
    trail: RefCell<Vec<(usize, u16, u16)>>,
    all_refs: Cell<bool>,
    /// Set while the controls are being set rather than used.
    setting: Cell<bool>,
    last_width: Cell<i32>,

    version_dd: gtk::DropDown,
    book_dd: gtk::DropDown,
    chapter_dd: gtk::DropDown,
    go_to: gtk::Entry,
    back: gtk::Button,
    heading: gtk::Label,
    pages: gtk::Stack,
    missing: adw::StatusPage,
    view: gtk::TextView,
    scroll: gtk::ScrolledWindow,
    pane: gtk::Box,
    pane_scroll: gtk::ScrolledWindow,
    by_line: gtk::CheckButton,
    numbers: gtk::CheckButton,
    cross_btn: gtk::CheckButton,
    pane_btn: gtk::CheckButton,
    done: gtk::Button,
    /// The pane and the tabs over it.
    side: gtk::Box,
    /// Which of the pane's three it is showing: where else to look, the
    /// notes, or the original.
    tab: Cell<u8>,
    tabs: Vec<gtk::ToggleButton>,
    /// The counts at the foot.
    counts: gtk::Label,
    size_css: gtk::CssProvider,
    on_fetch: OnFetch,
    on_moved: RefCell<Option<Box<dyn Fn()>>>,
}

fn today() -> String {
    glib::DateTime::now_local()
        .ok()
        .and_then(|now| now.format("%Y-%m-%d").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

fn caption(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("oma-group");
    label.set_halign(gtk::Align::Start);
    label.set_margin_top(14);
    label
}

fn wrapped(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_wrap(true);
    label.set_wrap_mode(pango::WrapMode::WordChar);
    label.set_xalign(0.0);
    label.set_halign(gtk::Align::Fill);
    // Without this a long note asks for the whole window's width.
    label.set_max_width_chars(30);
    label
}

impl BibleView {
    pub fn new() -> BibleView {
        // ---- controls ------------------------------------------------------
        let versions: Vec<&str> = Version::all().iter().map(|v| v.short()).collect();
        let version_dd = gtk::DropDown::from_strings(&versions);
        version_dd.set_tooltip_text(Some("The translation"));
        let books: Vec<&str> = BOOKS.iter().map(|b| b.2).collect();
        let book_dd = gtk::DropDown::from_strings(&books);
        book_dd.set_enable_search(true);
        let chapter_dd = gtk::DropDown::from_strings(&[]);
        let before = gtk::Button::from_icon_name("go-previous-symbolic");
        before.set_tooltip_text(Some("The chapter before"));
        let after = gtk::Button::from_icon_name("go-next-symbolic");
        after.set_tooltip_text(Some("The chapter after"));
        let go_to = // As narrow as six letters when there is no room, so that the bar
        // never asks for more width than the window opens at.
        gtk::Entry::builder().placeholder_text("Go to…  John 3:16").width_chars(6).max_width_chars(16).build();
        go_to.set_tooltip_text(Some("Go to: type a book, chapter and verse, and press Enter (Ctrl+L)"));
        let back = gtk::Button::from_icon_name("edit-undo-symbolic");
        back.set_tooltip_text(Some("Back to where the reference was followed from"));
        back.set_visible(false);
        // At the foot, and it says what it will mark.
        let done = gtk::Button::with_label("Mark read");
        done.set_tooltip_text(Some("Reading done: mark this reading as read and go on to the next"));
        done.add_css_class("oma-secondary");
        done.add_css_class("purple");
        done.set_visible(false);
        for button in [&before, &after] {
            button.add_css_class("oma-narrow");
        }

        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        bar.add_css_class("oma-bar");
        bar.append(&back);
        bar.append(&version_dd);
        bar.append(&book_dd);
        bar.append(&before);
        bar.append(&chapter_dd);
        bar.append(&after);
        bar.append(&go_to);
        let search = gtk::SearchEntry::builder().placeholder_text("Search").width_chars(4).max_width_chars(18).build();
        search.set_tooltip_text(Some(
            "Find every verse with these words (Ctrl+F). \"In quotes\" for words together; love* for loved, loveth…",
        ));
        bar.append(&search);
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        bar.append(&gap);
        let plan_btn = gtk::Button::with_label("Reading plan…");
        plan_btn.set_tooltip_text(Some("Start a reading plan, or change the one you are on"));
        plan_btn.add_css_class("flat");
        let strip = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        strip.set_margin_start(12);
        strip.set_margin_end(12);
        strip.set_margin_top(2);
        strip.set_visible(false);
        let strip_scroll =
            gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).child(&strip).build();
        let bar_scroll =
            gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).child(&bar).build();

        // What is showing, for the window's title; it is not itself shown.
        let heading = gtk::Label::new(None);

        let swatches = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        swatches.add_css_class("oma-group-box");
        let highlight = gtk::Label::new(Some("Highlight"));
        highlight.add_css_class("oma-small");
        highlight.add_css_class("oma-sub");
        highlight.set_margin_start(8);
        highlight.set_margin_end(4);
        swatches.append(&highlight);
        let mut colour_buttons = Vec::new();
        for (key, name, _) in COLOURS {
            let button = gtk::Button::new();
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("oma-swatch");
            dot.add_css_class(&format!("oma-swatch-{key}"));
            button.set_child(Some(&dot));
            button.add_css_class("flat");
            button.add_css_class("oma-swatch-button");
            button.set_tooltip_text(Some(&format!(
                "{name}: colour the words selected, or the verse in hand"
            )));
            button.update_property(&[gtk::accessible::Property::Label(&format!("Highlight {name}"))]);
            swatches.append(&button);
            colour_buttons.push((button, key));
        }
        let erase = gtk::Button::from_icon_name("edit-clear-symbolic");
        erase.add_css_class("flat");
        erase.add_css_class("oma-swatch-button");
        erase.set_tooltip_text(Some("Clear: take the colour off the words selected, or the verse in hand"));
        erase.update_property(&[gtk::accessible::Property::Label("Clear the highlight")]);
        swatches.append(&erase);
        let note_btn = gtk::Button::from_icon_name("document-edit-symbolic");
        note_btn.add_css_class("flat");
        note_btn.add_css_class("oma-swatch-button");
        note_btn.set_tooltip_text(Some("Write a note on the words selected, or on the verse in hand"));
        swatches.append(&note_btn);

        let by_line = gtk::CheckButton::with_label("Verse a line");
        by_line.set_tooltip_text(Some("Begin each verse on a line of its own, in place of paragraphs"));
        let numbers = gtk::CheckButton::with_label("Numbers");
        numbers.set_tooltip_text(Some("Show verse numbers and the marks of the translators' notes"));
        let cross_btn = gtk::CheckButton::with_label("References");
        cross_btn.set_tooltip_text(Some("Show cross references for the verse in hand"));
        let pane_btn = gtk::CheckButton::with_label("Study");
        pane_btn.set_tooltip_text(Some("The pane beside the text: notes, references and the original"));
        let smaller = gtk::Button::with_label("A−");
        smaller.set_tooltip_text(Some("Smaller text"));
        let larger = gtk::Button::with_label("A+");
        larger.set_tooltip_text(Some("Larger text"));
        // Two letters do not need a button as wide as a word's.
        smaller.add_css_class("oma-narrow");
        larger.add_css_class("oma-narrow");
        let sizes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        sizes.add_css_class("linked");
        sizes.append(&smaller);
        sizes.append(&larger);

        // How the page is set, behind one button.
        let view_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        view_box.set_margin_top(8);
        view_box.set_margin_bottom(8);
        view_box.set_margin_start(10);
        view_box.set_margin_end(10);
        view_box.append(&by_line);
        view_box.append(&numbers);
        view_box.append(&cross_btn);
        view_box.append(&pane_btn);
        let size_row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let size_label = gtk::Label::new(Some("Text size"));
        size_label.set_hexpand(true);
        size_label.set_halign(gtk::Align::Start);
        size_row.append(&size_label);
        size_row.append(&sizes);
        view_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        view_box.append(&size_row);
        view_box.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        view_box.append(&plan_btn);
        let view_pop = gtk::Popover::builder().child(&view_box).build();
        let view_btn = gtk::MenuButton::builder().label("View").popover(&view_pop).build();
        view_btn.set_tooltip_text(Some("How the page is set, the pane beside it, and the reading plan"));
        {
            // The plan's window opens over the page, not over this.
            let pop = view_pop.clone();
            plan_btn.connect_clicked(move |_| pop.popdown());
        }
        bar.append(&swatches);
        bar.append(&view_btn);

        // ---- the page ------------------------------------------------------
        let view = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .wrap_mode(gtk::WrapMode::Word)
            .left_margin(28)
            .right_margin(28)
            .top_margin(8)
            .bottom_margin(48)
            .pixels_below_lines(2)
            .pixels_inside_wrap(3)
            .build();
        view.add_css_class("oma-bible");
        let size_css = gtk::CssProvider::new();
        #[allow(deprecated)]
        view.style_context().add_provider(&size_css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        let buffer = view.buffer();
        buffer.create_tag(
            Some("chapter"),
            &[("weight", &700), ("scale", &1.45), ("pixels-above-lines", &22), ("pixels-below-lines", &10)],
        );
        buffer.create_tag(
            Some("division"),
            &[
                ("weight", &700),
                ("scale", &0.9),
                ("justification", &gtk::Justification::Center),
                ("pixels-above-lines", &16),
            ],
        );
        // A translator's heading is not the text, and is quieter than it.
        buffer.create_tag(
            Some("heading"),
            &[("weight", &600), ("scale", &0.86), ("pixels-above-lines", &18), ("pixels-below-lines", &4)],
        );
        buffer.create_tag(
            Some("subheading"),
            &[("weight", &700), ("style", &pango::Style::Italic), ("scale", &0.92), ("pixels-above-lines", &12)],
        );
        buffer.create_tag(
            Some("parallel"),
            &[("style", &pango::Style::Italic), ("scale", &0.8), ("foreground", &"#888888"), ("pixels-below-lines", &4)],
        );
        buffer.create_tag(Some("title"), &[("style", &pango::Style::Italic), ("pixels-below-lines", &6)]);
        buffer.create_tag(Some("para"), &[("indent", &22), ("pixels-above-lines", &2)]);
        buffer.create_tag(Some("flush"), &[("pixels-above-lines", &2)]);
        for (name, margin) in [("q1", 26), ("q2", 52), ("q3", 78), ("l1", 26), ("l2", 52)] {
            // A line of poetry that wraps is set further in than it began.
            buffer.create_tag(Some(name), &[("left-margin", &(28 + margin + 26)), ("indent", &-26)]);
        }
        buffer.create_tag(Some("right"), &[("justification", &gtk::Justification::Right), ("style", &pango::Style::Italic)]);
        buffer.create_tag(Some("centre"), &[("justification", &gtk::Justification::Center)]);
        buffer.create_tag(Some("gap"), &[("scale", &0.45)]);
        buffer.create_tag(Some("line"), &[("left-margin", &(28 + 30)), ("indent", &-30), ("pixels-above-lines", &3)]);
        // Small and in the colour of the English, which is given it when the
        // page is tinted.
        buffer.create_tag(
            Some("number"),
            &[("scale", &0.55), ("rise", &(6 * pango::SCALE)), ("family", &"IBM Plex Mono")],
        );
        buffer.create_tag(Some("mark"), &[("scale", &0.7), ("rise", &(4 * pango::SCALE)), ("foreground", &"#8a8a8a")]);
        buffer.create_tag(Some("mine"), &[("scale", &0.7), ("rise", &(4 * pango::SCALE))]);
        buffer.create_tag(Some("italic"), &[("style", &pango::Style::Italic)]);
        buffer.create_tag(Some("jesus"), &[]);
        buffer.create_tag(Some("lord"), &[("variant", &pango::Variant::SmallCaps)]);
        buffer.create_tag(Some("credit"), &[("scale", &0.72), ("foreground", &"#8a8a8a"), ("pixels-above-lines", &30)]);
        for (key, _, colour) in COLOURS {
            buffer.create_tag(Some(&format!("hl-{key}")), &[("background", &colour)]);
        }
        buffer.create_tag(Some("chosen"), &[("underline", &pango::Underline::Single), ("underline-rgba", &gtk::gdk::RGBA::new(0.4, 0.55, 1.0, 0.8))]);
        // After the verse in hand, so that words with a note are still told
        // from the rest of a verse that is underlined.
        buffer.create_tag(
            Some("noted"),
            &[("underline", &pango::Underline::Double), ("underline-rgba", &gtk::gdk::RGBA::new(0.9, 0.45, 0.1, 1.0))],
        );

        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .hexpand(true)
            .child(&view)
            .build();

        let pane = gtk::Box::new(gtk::Orientation::Vertical, 4);
        pane.set_margin_start(16);
        pane.set_margin_end(16);
        pane.set_margin_top(10);
        pane.set_margin_bottom(24);
        let pane_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .width_request(340)
            .hexpand(false)
            .propagate_natural_width(false)
            .child(&pane)
            .build();
        pane_scroll.set_vexpand(true);
        // The pane's three, one at a time.
        let tab_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        tab_row.add_css_class("linked");
        tab_row.set_margin_top(10);
        tab_row.set_margin_start(14);
        tab_row.set_margin_end(14);
        tab_row.set_homogeneous(true);
        let mut tabs: Vec<gtk::ToggleButton> = Vec::new();
        for (name, tip) in [
            ("References", "Where else to look for the verse in hand"),
            ("Notes", "Your notes on the verse in hand, and the translators'"),
            ("Original", "The verse's words in Hebrew or Greek"),
        ] {
            let tab = gtk::ToggleButton::with_label(name);
            tab.set_tooltip_text(Some(tip));
            tab.add_css_class("oma-tab");
            if let Some(first) = tabs.first() {
                tab.set_group(Some(first));
            }
            tab_row.append(&tab);
            tabs.push(tab);
        }
        tabs[0].set_active(true);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.add_css_class("oma-bible-pane");
        side.append(&tab_row);
        side.append(&pane_scroll);

        let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        body.append(&scroll);
        body.append(&side);

        let missing = adw::StatusPage::builder().icon_name("folder-download-symbolic").build();
        let fetch = gtk::Button::with_label("Fetch it");
        fetch.add_css_class("oma-primary");
        fetch.set_halign(gtk::Align::Center);
        missing.set_child(Some(&fetch));

        let pages = gtk::Stack::new();
        pages.add_named(&body, Some("page"));
        pages.add_named(&missing, Some("missing"));
        pages.set_vexpand(true);

        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let counts = gtk::Label::new(None);
        counts.set_hexpand(true);
        counts.set_halign(gtk::Align::Start);
        counts.set_ellipsize(pango::EllipsizeMode::End);
        let status = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        status.add_css_class("oma-status");
        status.append(&counts);
        status.append(&done);
        root.append(&bar_scroll);
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&strip_scroll);
        root.append(&pages);
        root.append(&status);

        let inner = Rc::new(Inner {
            library: RefCell::new(PathBuf::new()),
            place: RefCell::new(Place::default()),
            marks: RefCell::new(Marks::default()),
            bible: RefCell::new(None),
            cross: RefCell::new(None),
            reading: RefCell::new(None),
            plan: RefCell::new(None),
            track: Cell::new(None),
            strip,
            found: RefCell::new(None),
            searching: Cell::new(false),
            scope: Cell::new(0),
            scope_book: Cell::new(0),
            hits_shown: Cell::new(FIRST_HITS),
            search,
            words: RefCell::new(Vec::new()),
            chosen: Cell::new(None),
            trail: RefCell::new(Vec::new()),
            all_refs: Cell::new(false),
            setting: Cell::new(false),
            last_width: Cell::new(0),
            version_dd,
            book_dd,
            chapter_dd,
            go_to,
            back,
            heading,
            pages,
            missing,
            view,
            scroll,
            pane,
            pane_scroll,
            by_line,
            numbers,
            cross_btn,
            pane_btn,
            done,
            side,
            tab: Cell::new(0),
            tabs: tabs.clone(),
            counts,
            size_css,
            on_fetch: RefCell::new(None),
            on_moved: RefCell::new(None),
        });

        // ---- what the controls do -----------------------------------------
        for (n, tab) in tabs.iter().enumerate() {
            let me = inner.clone();
            tab.connect_toggled(move |tab| {
                if tab.is_active() && me.tab.get() != n as u8 {
                    me.tab.set(n as u8);
                    me.fill_pane();
                }
            });
        }
        {
            // Light or dark, the page's own colours are worked out again.
            let me = inner.clone();
            adw::StyleManager::default().connect_dark_notify(move |_| {
                let me = me.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || me.tint());
            });
        }
        {
            let me = inner.clone();
            inner.version_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                let version = Version::all()[(dd.selected() as usize).min(2)];
                me.place.borrow_mut().version = version.key().to_string();
                *me.bible.borrow_mut() = None;
                me.load(true);
                // What was found was found in the other translation.
                let typed = me.found.borrow().as_ref().map(|f| f.typed.clone());
                if let Some(typed) = typed {
                    me.run_search(&typed);
                }
            });
        }
        {
            let me = inner.clone();
            inner.book_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                me.go(dd.selected() as usize, 1, None);
            });
        }
        {
            let me = inner.clone();
            inner.chapter_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                let book = me.book();
                me.go(book, dd.selected() as u16 + 1, None);
            });
        }
        for (button, by) in [(&before, -1i32), (&after, 1)] {
            let me = inner.clone();
            button.connect_clicked(move |_| me.step(by));
        }
        {
            let me = inner.clone();
            inner.go_to.connect_activate(move |entry| match bible::parse_passage(&entry.text()) {
                Some(passage) => {
                    entry.remove_css_class("error");
                    entry.set_text("");
                    let verse = (!passage.whole_chapters()).then_some(passage.from.1);
                    me.go(passage.book, passage.from.0, verse);
                    me.view.grab_focus();
                }
                None => entry.add_css_class("error"),
            });
        }
        {
            let me = inner.clone();
            inner.search.connect_activate(move |entry| {
                me.scope_book.set(me.book());
                me.run_search(&entry.text());
            });
        }
        {
            let me = inner.clone();
            inner.back.connect_clicked(move |_| {
                let last = me.trail.borrow_mut().pop();
                if let Some((book, chapter, verse)) = last {
                    me.show_chapter(book, chapter, Some(verse));
                }
                me.back.set_visible(!me.trail.borrow().is_empty());
            });
        }
        {
            let me = inner.clone();
            inner.done.connect_clicked(move |_| me.reading_done());
        }
        {
            let me = inner.clone();
            plan_btn.connect_clicked(move |_| me.plan_dialog());
        }
        {
            let me = inner.clone();
            fetch.connect_clicked(move |_| {
                let version = me.version();
                me.ask(Fetch::Version(version));
            });
        }
        for (button, key) in colour_buttons {
            let me = inner.clone();
            button.connect_clicked(move |_| me.colour(Some(key)));
        }
        {
            let me = inner.clone();
            erase.connect_clicked(move |_| me.colour(None));
        }
        {
            let me = inner.clone();
            note_btn.connect_clicked(move |_| me.edit_note(None));
        }
        {
            // Resting on words that have a note shows the note.
            inner.view.set_has_tooltip(true);
            let me = inner.clone();
            inner.view.connect_query_tooltip(move |_, x, y, keyboard, tooltip| {
                if keyboard {
                    return false;
                }
                let marks = me.marks.borrow();
                let version = me.version().key();
                // On words that have a note; or on the number of a verse
                // that has one, where its pencil is.
                let notes: Vec<usize> = match me.word_at(x, y) {
                    Some(word) => marks.notes_at(word.book, word.at(), version),
                    None => match me.number_at(x, y) {
                        Some((book, chapter, verse)) => marks
                            .notes_on(book, chapter, verse)
                            .into_iter()
                            .filter(|i| marks.note[*i].stretch(version).is_none())
                            .collect(),
                        None => Vec::new(),
                    },
                };
                if notes.is_empty() {
                    return false;
                }
                let text: Vec<String> = notes
                    .iter()
                    .map(|i| {
                        let note = &marks.note[*i];
                        match note.words.is_empty() {
                            true => format!("{}\n{}", note.at, note.text),
                            false => format!("{} · “{}”\n{}", note.at, note.words, note.text),
                        }
                    })
                    .collect();
                tooltip.set_text(Some(&text.join("\n\n")));
                true
            });
        }
        {
            let me = inner.clone();
            inner.by_line.connect_toggled(move |b| {
                if !me.setting.get() {
                    me.place.borrow_mut().by_line = b.is_active();
                    me.render(false);
                }
            });
        }
        {
            let me = inner.clone();
            inner.numbers.connect_toggled(move |b| {
                if !me.setting.get() {
                    me.place.borrow_mut().numbers = b.is_active();
                    me.render(false);
                }
            });
        }
        {
            let me = inner.clone();
            inner.cross_btn.connect_toggled(move |b| {
                if !me.setting.get() {
                    me.place.borrow_mut().cross = b.is_active();
                    me.fill_pane();
                }
            });
        }
        {
            let me = inner.clone();
            inner.pane_btn.connect_toggled(move |b| {
                if !me.setting.get() {
                    me.place.borrow_mut().pane = b.is_active();
                    me.side.set_visible(b.is_active());
                }
            });
        }
        for (button, by) in [(&smaller, -1), (&larger, 1)] {
            let me = inner.clone();
            button.connect_clicked(move |_| {
                let size = (me.place.borrow().size + by).clamp(9, 32);
                me.place.borrow_mut().size = size;
                me.set_size();
            });
        }
        {
            // A click on a verse takes it in hand. A drag selects words, and
            // is left alone.
            let click = gtk::GestureClick::new();
            click.set_button(1);
            let me = inner.clone();
            click.connect_released(move |_, presses, x, y| {
                if presses != 1 || me.view.buffer().has_selection() {
                    return;
                }
                let (bx, by) = me.view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
                let Some(iter) = me.view.iter_at_location(bx, by) else { return };
                let offset = iter.offset();
                let found = {
                    let words = me.words.borrow();
                    words
                        .iter()
                        .rev()
                        .find(|w| w.from <= offset)
                        .or(words.first())
                        .map(|w| (w.book, w.chapter, w.verse))
                };
                if let Some((book, chapter, verse)) = found {
                    // A verse taken in hand has the pane, whatever was searched.
                    me.searching.set(false);
                    // Words with a note on them are clicked to read it.
                    let noted = me
                        .word_at(x as i32, y as i32)
                        .is_some_and(|w| !me.marks.borrow().notes_at(w.book, w.at(), me.version().key()).is_empty());
                    if noted {
                        if !me.pane_btn.is_active() {
                            me.pane_btn.set_active(true);
                        }
                        me.show_tab(1);
                    }
                    me.choose(Some((book, chapter, verse.max(1))));
                }
            });
            inner.view.add_controller(click);
        }
        {
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let me = inner.clone();
            keys.connect_key_pressed(move |_, key, _, state| {
                let ctrl = state.intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::META_MASK);
                if ctrl && key == gtk::gdk::Key::l {
                    me.go_to.grab_focus();
                    return glib::Propagation::Stop;
                }
                if ctrl && matches!(key, gtk::gdk::Key::f | gtk::gdk::Key::F) {
                    me.search.grab_focus();
                    return glib::Propagation::Stop;
                }
                // In a box that is being typed in, the arrows are its own.
                let typing = me
                    .view
                    .root()
                    .and_then(|root| gtk::prelude::RootExt::focus(&root))
                    .is_some_and(|w| w.is::<gtk::Text>());
                if typing {
                    return glib::Propagation::Proceed;
                }
                let alt = state.contains(gtk::gdk::ModifierType::ALT_MASK);
                match key {
                    gtk::gdk::Key::Left if alt => me.step(-1),
                    gtk::gdk::Key::Right if alt => me.step(1),
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            });
            root.add_controller(keys);
        }
        {
            // The words are kept to a width that reads well, in the middle
            // of whatever room there is.
            let me = inner.clone();
            inner.scroll.add_tick_callback(move |scroll, _| {
                let width = scroll.width();
                if width != me.last_width.get() {
                    me.last_width.set(width);
                    me.set_margins();
                }
                glib::ControlFlow::Continue
            });
        }
        BibleView { root, inner }
    }

    /// Read from this Library: the place, the notes and the colours are kept
    /// in it.
    pub fn set_library(&self, library: &Path) {
        self.save();
        *self.inner.library.borrow_mut() = library.to_path_buf();
        *self.inner.marks.borrow_mut() = Marks::load(library);
        *self.inner.plan.borrow_mut() = Plan::load(library);
        self.inner.track.set(None);
        *self.inner.reading.borrow_mut() = None;
        *self.inner.found.borrow_mut() = None;
        self.inner.searching.set(false);
        let place = std::fs::read_to_string(crate::reading::folder(library).join("bible.toml"))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        *self.inner.place.borrow_mut() = place;
    }

    /// Show the page where reading was left.
    pub fn show(&self) {
        self.inner.load(false);
    }

    /// Show again what was showing, after something has been fetched.
    pub fn refresh(&self) {
        if self.inner.bible.borrow().is_none() {
            self.inner.load(false);
        } else {
            *self.inner.cross.borrow_mut() = None;
            self.inner.fill_pane();
        }
    }

    /// The plan that is being read, as it now stands.
    pub fn plan(&self) -> Option<Plan> {
        self.inner.plan.borrow().clone()
    }

    /// What the translation on the page is called for short.
    pub fn version_short(&self) -> &'static str {
        self.inner.version().short()
    }

    /// Put the day's reading of a track of the plan on the page.
    pub fn open_track(&self, track: usize) {
        self.inner.open_track(track);
    }

    /// Ask what plan to read.
    pub fn choose_plan(&self) {
        self.inner.plan_dialog();
    }

    /// Put the cursor in the box the Bible is searched from.
    pub fn focus_search(&self) {
        self.inner.search.grab_focus();
    }

    /// Write out where reading is and how the page is set.
    pub fn save(&self) {
        self.inner.save_place();
    }

    /// What is showing, for the window's title.
    pub fn title(&self) -> String {
        self.inner.heading.text().to_string()
    }

    pub fn connect_fetch(&self, f: impl Fn(Fetch) + 'static) {
        *self.inner.on_fetch.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_moved(&self, f: impl Fn() + 'static) {
        *self.inner.on_moved.borrow_mut() = Some(Box::new(f));
    }
}

impl Inner {
    fn version(&self) -> Version {
        Version::from_key(&self.place.borrow().version).unwrap_or(Version::Bsb)
    }

    fn book(&self) -> usize {
        let code = self.place.borrow().book.clone();
        BOOKS.iter().position(|b| b.0 == code).unwrap_or(0)
    }

    fn ask(&self, what: Fetch) {
        if let Some(f) = self.on_fetch.borrow().as_ref() {
            f(what);
        }
    }

    fn save_place(&self) {
        let library = self.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        if let Ok(text) = toml::to_string(&*self.place.borrow()) {
            let folder = crate::reading::folder(&library);
            let _ = std::fs::create_dir_all(&folder);
            let _ = crate::atomic_write(&folder.join("bible.toml"), text.as_bytes());
        }
    }

    fn save_marks(&self) {
        let library = self.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        if let Err(e) = self.marks.borrow().save(&library) {
            eprintln!("omaverse: could not save the notes and colours: {e}");
        }
    }

    /// Show one of the pane's three.
    fn show_tab(&self, tab: u8) {
        if let Some(button) = self.tabs.get(tab as usize) {
            button.set_active(true);
        }
    }

    /// Give the page's own marks the theme's colours: verse numbers in the
    /// colour of the English, your own notes' marks, and the words of Jesus.
    fn tint(&self) {
        let table = self.view.buffer().tag_table();
        #[allow(deprecated)]
        let context = self.view.style_context();
        for (tag, colour) in [("number", "oma_purple"), ("mine", "oma_blue"), ("jesus", "oma_red")] {
            #[allow(deprecated)]
            let found = context.lookup_color(colour);
            if let (Some(tag), Some(colour)) = (table.lookup(tag), found) {
                tag.set_foreground_rgba(Some(&colour));
            }
        }
    }

    /// The counts at the foot: how much of the day's reading is done, and
    /// how many places in this chapter are coloured.
    fn say_status(&self) {
        let mut parts = Vec::new();
        if let Some(plan) = self.plan.borrow().as_ref() {
            let today = plan.today();
            let read = today.iter().filter(|(_, _, _, read)| *read).count();
            parts.push(format!("{read} of {} of the day's readings done", today.len()));
        }
        let (book, chapter) = {
            let place = self.place.borrow();
            (BOOKS.iter().find(|b| b.0 == place.book || b.2 == place.book).map(|b| b.0), place.chapter)
        };
        let coloured = self
            .marks
            .borrow()
            .highlight
            .iter()
            .filter(|h| book == Some(h.book.as_str()) && h.from[0] <= chapter && h.to[0] >= chapter)
            .count();
        parts.push(match coloured {
            0 => "no highlights in this chapter".to_string(),
            1 => "1 highlight in this chapter".to_string(),
            n => format!("{n} highlights in this chapter"),
        });
        self.counts.set_text(&parts.join(" · "));
    }

    fn set_size(&self) {
        let size = self.place.borrow().size;
        self.size_css.load_from_string(&format!("textview.oma-bible {{ font-size: {size}pt; }}"));
        self.set_margins();
    }

    fn set_margins(&self) {
        // About seventy characters to the line, however large they are.
        let size = self.place.borrow().size;
        let widest = size * 46;
        let width = self.scroll.width();
        let margin = ((width - widest) / 2).max(28);
        self.view.set_left_margin(margin);
        self.view.set_right_margin(margin);
        let buffer = self.view.buffer();
        let table = buffer.tag_table();
        for (name, extra, hang) in
            [("q1", 26, 26), ("q2", 52, 26), ("q3", 78, 26), ("l1", 26, 26), ("l2", 52, 26), ("line", 0, 30)]
        {
            if let Some(tag) = table.lookup(name) {
                tag.set_left_margin(margin + extra + hang);
            }
        }
    }

    /// Go to a chapter, and to a verse of it, leaving the plan's reading if
    /// that was showing.
    fn go(self: &Rc<Self>, book: usize, chapter: u16, verse: Option<u16>) {
        *self.reading.borrow_mut() = None;
        self.trail.borrow_mut().clear();
        self.back.set_visible(false);
        self.show_chapter(book, chapter, verse);
    }

    fn show_chapter(self: &Rc<Self>, book: usize, chapter: u16, verse: Option<u16>) {
        *self.reading.borrow_mut() = None;
        self.track.set(None);
        {
            let mut place = self.place.borrow_mut();
            place.book = BOOKS[book.min(65)].0.to_string();
            place.chapter = chapter.clamp(1, bible::chapters_in(book).max(1));
        }
        self.chosen.set(verse.map(|v| (book, chapter, v)));
        self.load(verse.is_none());
        self.save_place();
    }

    fn step(self: &Rc<Self>, by: i32) {
        let (mut book, chapter) = (self.book(), self.place.borrow().chapter);
        let mut chapter = i32::from(chapter) + by;
        if chapter < 1 {
            if book == 0 {
                return;
            }
            book -= 1;
            chapter = i32::from(bible::chapters_in(book));
        } else if chapter > i32::from(bible::chapters_in(book)) {
            if book + 1 >= BOOKS.len() {
                return;
            }
            book += 1;
            chapter = 1;
        }
        self.go(book, chapter as u16, None);
    }

    /// Follow a cross reference, remembering where from.
    fn follow(self: &Rc<Self>, to: Passage) {
        let from = self.chosen.get().unwrap_or((self.book(), self.place.borrow().chapter, 1));
        self.trail.borrow_mut().push(from);
        self.back.set_visible(true);
        self.show_chapter(to.book, to.from.0, Some(to.from.1));
    }

    /// Set the controls to the place, read the translation if it has not
    /// been, and show the page.
    fn load(self: &Rc<Self>, to_top: bool) {
        let version = self.version();
        let book = self.book();
        let chapter = self.place.borrow().chapter;
        self.setting.set(true);
        let at = Version::all().iter().position(|v| *v == version).unwrap_or(0);
        self.version_dd.set_selected(at as u32);
        self.book_dd.set_selected(book as u32);
        let chapters: Vec<String> = (1..=bible::chapters_in(book)).map(|c| c.to_string()).collect();
        let chapters: Vec<&str> = chapters.iter().map(String::as_str).collect();
        self.chapter_dd.set_model(Some(&gtk::StringList::new(&chapters)));
        self.chapter_dd.set_selected(u32::from(chapter.saturating_sub(1)));
        {
            let place = self.place.borrow();
            self.by_line.set_active(place.by_line);
            self.numbers.set_active(place.numbers);
            self.cross_btn.set_active(place.cross);
            self.pane_btn.set_active(place.pane);
            self.side.set_visible(place.pane);
        }
        self.setting.set(false);
        self.set_size();

        if self.bible.borrow().as_ref().is_none_or(|b| b.version != version) {
            *self.bible.borrow_mut() = Bible::load(version);
        }
        if self.bible.borrow().is_none() {
            self.missing.set_title(&format!("The {} is not on this machine", version.label()));
            self.missing.set_description(Some(&format!(
                "It is fetched once, about 3 MB, and read from this machine after that.\n{}",
                version.credit()
            )));
            self.pages.set_visible_child_name("missing");
            self.heading.set_text(version.label());
            self.done.set_visible(false);
            self.fill_strip();
            self.moved();
            return;
        }
        self.pages.set_visible_child_name("page");
        self.render(to_top);
        self.moved();
    }

    fn moved(&self) {
        if let Some(f) = self.on_moved.borrow().as_ref() {
            f();
        }
    }

    /// What is on the page: the plan's reading, or the chapter of the place.
    fn sections(&self) -> Vec<Passage> {
        match self.reading.borrow().as_ref() {
            Some((passages, _)) => passages.clone(),
            None => vec![Passage::chapter(self.book(), self.place.borrow().chapter)],
        }
    }

    /// Set the page again from the text.
    fn render(self: &Rc<Self>, to_top: bool) {
        let bible = self.bible.borrow();
        let Some(bible) = bible.as_ref() else { return };
        let sections = self.sections();
        let (by_line, numbers) = {
            let place = self.place.borrow();
            (place.by_line, place.numbers)
        };
        let buffer = self.view.buffer();
        buffer.set_text("");
        let mut words = Vec::new();
        {
            let marks = self.marks.borrow();
            let version = bible.version.key();
            let mut page = Page { buffer: &buffer, words: &mut words, marks: &marks, version, numbers, by_line };
            for passage in &sections {
                for chapter in passage.from.0..=passage.to.0 {
                    page.chapter(bible.chapter(passage.book, chapter), passage, chapter);
                }
            }
            let mut end = buffer.end_iter();
            buffer.insert_with_tags_by_name(&mut end, bible.version.credit(), &["credit"]);
        }
        *self.words.borrow_mut() = words;
        let heading = match self.reading.borrow().as_ref() {
            Some((passages, name)) => format!("{name} — {}", bible::labels(passages)),
            None => sections[0].label(),
        };
        self.heading.set_text(&heading);
        self.done.set_visible(self.track.get().is_some());
        if let Some((passages, _)) = self.reading.borrow().as_ref() {
            self.done.set_label(&format!("Mark {} read", bible::labels(passages)));
        }
        self.tint();
        self.fill_strip();
        self.paint_marks();
        self.paint_notes();
        self.paint_chosen();
        self.fill_pane();
        if to_top {
            let scroll = self.scroll.clone();
            glib::idle_add_local_once(move || scroll.vadjustment().set_value(0.0));
        } else if let Some((book, chapter, verse)) = self.chosen.get() {
            let first = self
                .words
                .borrow()
                .iter()
                .find(|w| w.book == book && w.chapter == chapter && w.verse == verse)
                .map(|w| w.from);
            if let Some(offset) = first {
                let mark = buffer.create_mark(None, &buffer.iter_at_offset(offset), true);
                let view = self.view.clone();
                glib::idle_add_local_once(move || {
                    view.scroll_to_mark(&mark, 0.0, true, 0.0, 0.25);
                    view.buffer().delete_mark(&mark);
                });
            }
        }
    }

    /// Lay the colours on the words.
    fn paint_marks(&self) {
        self.say_status();
        let buffer = self.view.buffer();
        let (start, end) = buffer.bounds();
        for (key, _, _) in COLOURS {
            buffer.remove_tag_by_name(&format!("hl-{key}"), &start, &end);
        }
        let version = self.version().key();
        let words = self.words.borrow();
        for h in &self.marks.borrow().highlight {
            let Some(book) = BOOKS.iter().position(|b| b.0 == h.book) else { continue };
            let same = h.version == version;
            // In another translation the words are other words: the verses
            // the colour touched are coloured whole.
            let within = |w: &&Word| {
                w.book == book
                    && match same {
                        true => w.at() >= h.from && w.at() <= h.to,
                        false => [w.chapter, w.verse] >= [h.from[0], h.from[1]] && [w.chapter, w.verse] <= [h.to[0], h.to[1]],
                    }
            };
            let (Some(first), Some(last)) = (words.iter().find(within), words.iter().rev().find(within)) else {
                continue;
            };
            buffer.apply_tag_by_name(
                &format!("hl-{}", h.colour),
                &buffer.iter_at_offset(first.from),
                &buffer.iter_at_offset(last.to),
            );
        }
    }

    /// Underline the words that have notes on them.
    fn paint_notes(&self) {
        let buffer = self.view.buffer();
        let (start, end) = buffer.bounds();
        buffer.remove_tag_by_name("noted", &start, &end);
        let version = self.version().key();
        let words = self.words.borrow();
        for note in &self.marks.borrow().note {
            let (Some((from, to)), Some(passage)) = (note.stretch(version), bible::parse_passage(&note.at)) else {
                continue;
            };
            let within = |w: &&Word| w.book == passage.book && w.at() >= from && w.at() <= to;
            if let (Some(first), Some(last)) = (words.iter().find(within), words.iter().rev().find(within)) {
                buffer.apply_tag_by_name("noted", &buffer.iter_at_offset(first.from), &buffer.iter_at_offset(last.to));
            }
        }
    }

    /// The word under a point of the page, if one is.
    fn word_at(&self, x: i32, y: i32) -> Option<Word> {
        let (bx, by) = self.view.window_to_buffer_coords(gtk::TextWindowType::Widget, x, y);
        let offset = self.view.iter_at_location(bx, by)?.offset();
        self.words.borrow().iter().find(|w| w.from <= offset && offset < w.to).copied()
    }

    /// The verse whose number, or the pencil beside it, is under a point of
    /// the page: what stands just before the verse's first word.
    fn number_at(&self, x: i32, y: i32) -> Option<(usize, u16, u16)> {
        let (bx, by) = self.view.window_to_buffer_coords(gtk::TextWindowType::Widget, x, y);
        let offset = self.view.iter_at_location(bx, by)?.offset();
        let words = self.words.borrow();
        let next = words.iter().position(|w| w.from > offset)?;
        let word = words[next];
        let first = next == 0 || {
            let before = words[next - 1];
            (before.book, before.chapter, before.verse) != (word.book, word.chapter, word.verse)
        };
        // Close before it, and not a heading some way above.
        (first && word.from - offset <= 6).then_some((word.book, word.chapter, word.verse.max(1)))
    }

    fn paint_chosen(&self) {
        let buffer = self.view.buffer();
        let (start, end) = buffer.bounds();
        buffer.remove_tag_by_name("chosen", &start, &end);
        let Some((book, chapter, verse)) = self.chosen.get() else { return };
        let words = self.words.borrow();
        let within = |w: &&Word| w.book == book && w.chapter == chapter && w.verse == verse;
        if let (Some(first), Some(last)) = (words.iter().find(within), words.iter().rev().find(within)) {
            buffer.apply_tag_by_name("chosen", &buffer.iter_at_offset(first.from), &buffer.iter_at_offset(last.to));
        }
    }

    fn choose(self: &Rc<Self>, verse: Option<(usize, u16, u16)>) {
        self.chosen.set(verse);
        self.all_refs.set(false);
        self.paint_chosen();
        self.fill_pane();
    }

    /// The words selected, as places in the list of words: the first and the
    /// last. With nothing selected, the words of the verse in hand.
    fn stretch(&self) -> Option<(usize, usize)> {
        let words = self.words.borrow();
        let buffer = self.view.buffer();
        if let Some((start, end)) = buffer.selection_bounds() {
            let (start, end) = (start.offset(), end.offset());
            let first = words.iter().position(|w| w.to > start)?;
            let last = words.iter().rposition(|w| w.from < end)?;
            return (first <= last && words[first].book == words[last].book).then_some((first, last));
        }
        let (book, chapter, verse) = self.chosen.get()?;
        let within = |w: &Word| w.book == book && w.chapter == chapter && w.verse == verse;
        Some((words.iter().position(within)?, words.iter().rposition(within)?))
    }

    /// Give the words selected a colour, or with none take theirs away.
    fn colour(self: &Rc<Self>, colour: Option<&str>) {
        let Some((first, last)) = self.stretch() else { return };
        {
            let words = self.words.borrow();
            let book = words[first].book;
            let before = first.checked_sub(1).map(|i| words[i]).filter(|w| w.book == book).map(|w| w.at());
            let after = words.get(last + 1).filter(|w| w.book == book).map(|w| w.at());
            let version = self.version().key();
            let mut marks = self.marks.borrow_mut();
            let (from, to) = (words[first].at(), words[last].at());
            match colour {
                Some(colour) => marks.colour(version, BOOKS[book].0, from, to, before, after, colour),
                None => marks.clear(version, BOOKS[book].0, from, to, before, after),
            }
        }
        self.save_marks();
        let buffer = self.view.buffer();
        let at = buffer.iter_at_mark(&buffer.get_insert());
        buffer.select_range(&at, &at);
        self.paint_marks();
    }

    /// A note not yet written, on what it would be written against: the
    /// words selected, or with nothing selected the verse in hand.
    fn note_draft(&self) -> Option<Note> {
        let (first, last) = self.stretch()?;
        let words = self.words.borrow();
        let (a, b) = (words[first], words[last]);
        let at = Passage { book: a.book, from: (a.chapter, a.verse.max(1)), to: (b.chapter, b.verse.max(1)) }.label();
        let buffer = self.view.buffer();
        if !buffer.has_selection() {
            return Some(Note { at, ..Note::default() });
        }
        // The words as they read, without the numbers that stand among them.
        let read: Vec<String> = words[first..=last]
            .iter()
            .map(|w| buffer.text(&buffer.iter_at_offset(w.from), &buffer.iter_at_offset(w.to), false).to_string())
            .collect();
        Some(Note {
            at,
            version: Some(self.version().key().to_string()),
            words: read.join(" ").trim_matches(|c: char| ",;:.—–-“”‘'\"()".contains(c)).to_string(),
            from: Some(a.at()),
            to: Some(b.at()),
            ..Note::default()
        })
    }

    /// Write a note, or change one that is there.
    fn edit_note(self: &Rc<Self>, existing: Option<usize>) {
        let draft = match existing {
            Some(i) => self.marks.borrow().note.get(i).cloned(),
            None => self.note_draft(),
        };
        let Some(draft) = draft else { return };
        let dialog = adw::AlertDialog::new(Some(&format!("Note on {}", draft.at)), None);
        if !draft.words.is_empty() {
            let quoted: String = draft.words.chars().take(140).collect();
            let more = if draft.words.chars().count() > 140 { "…" } else { "" };
            dialog.set_body(&format!("“{quoted}{more}”"));
        }
        let text = gtk::TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .top_margin(8)
            .bottom_margin(8)
            .left_margin(8)
            .right_margin(8)
            .build();
        if let Some(i) = existing {
            if let Some(note) = self.marks.borrow().note.get(i) {
                text.buffer().set_text(&note.text);
            }
        }
        let frame = gtk::ScrolledWindow::builder().min_content_height(150).min_content_width(360).child(&text).build();
        frame.add_css_class("card");
        dialog.set_extra_child(Some(&frame));
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("save", "Save");
        dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("save"));
        dialog.set_close_response("cancel");
        let me = self.clone();
        let typed = text.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "save" {
                return;
            }
            let buffer = typed.buffer();
            let (start, end) = buffer.bounds();
            let written = buffer.text(&start, &end, false).trim().to_string();
            {
                let mut marks = me.marks.borrow_mut();
                match existing {
                    Some(i) if written.is_empty() => {
                        if i < marks.note.len() {
                            marks.note.remove(i);
                        }
                    }
                    Some(i) => {
                        if let Some(note) = marks.note.get_mut(i) {
                            note.text = written;
                        }
                    }
                    None if written.is_empty() => {}
                    None => marks.note.push(Note { text: written, written: today(), ..draft.clone() }),
                }
            }
            me.save_marks();
            me.render(false);
        });
        dialog.present(Some(&self.view));
        text.grab_focus();
    }

    /// Fill the pane with what there is on the verse in hand.
    fn fill_pane(self: &Rc<Self>) {
        // What a search found stays where it is while its verses are gone
        // to, so the place in the list is not lost.
        if self.searching.get() {
            return;
        }
        while let Some(child) = self.pane.first_child() {
            self.pane.remove(&child);
        }
        if let Some(found) = self.found.borrow().as_ref() {
            let back = gtk::Button::with_label(&format!("‹ Search: {}", found.typed));
            back.add_css_class("flat");
            back.set_halign(gtk::Align::Start);
            back.set_tooltip_text(Some("Back to what the search found"));
            let me = self.clone();
            back.connect_clicked(move |_| {
                me.searching.set(true);
                me.fill_search();
            });
            self.pane.append(&back);
        }
        let Some((book, chapter, verse)) = self.chosen.get() else {
            let hint = wrapped(
                "Click a verse for your notes on it, the translators' notes, where else to look, and its \
                 words in the original.\n\nDrag over words and choose a colour above to mark them.",
            );
            hint.add_css_class("oma-sub");
            hint.set_margin_top(12);
            self.pane.append(&hint);
            return;
        };
        let at = Passage::verse(book, chapter, verse);
        let title = gtk::Label::new(Some(&at.label()));
        title.add_css_class("title-3");
        title.set_halign(gtk::Align::Start);
        self.pane.append(&title);

        let tab = self.tab.get();
        // ---- your notes ----------------------------------------------------
        if tab == 1 {
        self.pane.append(&caption("Your notes"));
        let mine = self.marks.borrow().notes_on(book, chapter, verse);
        for i in mine {
            let Some(note) = self.marks.borrow().note.get(i).cloned() else { continue };
            let card = gtk::Box::new(gtk::Orientation::Vertical, 2);
            card.add_css_class("oma-bible-note");
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let whence = gtk::Label::new(Some(&match note.written.is_empty() {
                true => note.at.clone(),
                false => format!("{} · {}", note.at, note.written),
            }));
            whence.add_css_class("dim-label");
            whence.add_css_class("caption");
            whence.set_halign(gtk::Align::Start);
            whence.set_hexpand(true);
            whence.set_ellipsize(pango::EllipsizeMode::End);
            head.append(&whence);
            let edit = gtk::Button::from_icon_name("document-edit-symbolic");
            edit.add_css_class("flat");
            edit.set_tooltip_text(Some("Change this note"));
            let me = self.clone();
            edit.connect_clicked(move |_| me.edit_note(Some(i)));
            head.append(&edit);
            let remove = gtk::Button::from_icon_name("user-trash-symbolic");
            remove.add_css_class("flat");
            remove.set_tooltip_text(Some("Delete this note"));
            let me = self.clone();
            remove.connect_clicked(move |_| me.remove_note(i));
            head.append(&remove);
            card.append(&head);
            if !note.words.is_empty() {
                // The words it is on, and whose words they are where that
                // is not the translation on the page.
                let theirs = note.version.as_deref().filter(|v| *v != self.version().key());
                let quoted = wrapped(&match theirs.and_then(Version::from_key) {
                    Some(version) => format!("“{}” ({})", note.words, version.short()),
                    None => format!("“{}”", note.words),
                });
                quoted.add_css_class("oma-bible-quoted");
                card.append(&quoted);
            }
            let body = wrapped(&note.text);
            body.set_selectable(true);
            card.append(&body);
            self.pane.append(&card);
        }
        let add = gtk::Button::with_label("Write a note…");
        add.set_halign(gtk::Align::Start);
        add.set_margin_top(4);
        add.set_tooltip_text(Some("On the words selected, or with nothing selected on this verse"));
        let me = self.clone();
        add.connect_clicked(move |_| me.edit_note(None));
        self.pane.append(&add);

        // ---- the translators' notes -----------------------------------------
        let theirs = self.bible.borrow().as_ref().map(|b| b.notes(book, chapter, verse)).unwrap_or_default();
        if !theirs.is_empty() {
            self.pane.append(&caption("Translators' notes"));
            for note in theirs {
                self.pane.append(&wrapped(&note));
            }
        }

        }

        // ---- where else to look ---------------------------------------------
        if tab == 0 && !self.place.borrow().cross {
            let off = wrapped("Cross references are turned off. Turn on References under View to see them.");
            off.add_css_class("oma-sub");
            off.set_margin_top(12);
            self.pane.append(&off);
        }
        if tab == 0 && self.place.borrow().cross {
            self.pane.append(&caption("Cross references"));
            if self.cross.borrow().is_none() {
                *self.cross.borrow_mut() = CrossRefs::load();
            }
            match self.cross.borrow().as_ref() {
                None => {
                    let fetch = gtk::Button::with_label("Fetch the cross references (2 MB)");
                    fetch.set_halign(gtk::Align::Start);
                    let me = self.clone();
                    fetch.connect_clicked(move |_| me.ask(Fetch::CrossRefs));
                    self.pane.append(&fetch);
                }
                Some(cross) => {
                    let found = cross.of(book, chapter, verse);
                    if found.is_empty() {
                        let none = gtk::Label::new(Some("None for this verse"));
                        none.add_css_class("dim-label");
                        none.set_halign(gtk::Align::Start);
                        self.pane.append(&none);
                    }
                    let shown = if self.all_refs.get() { found.len() } else { found.len().min(FIRST_REFS) };
                    for (to, _) in &found[..shown] {
                        let row = gtk::Button::new();
                        row.add_css_class("flat");
                        row.add_css_class("oma-bible-ref");
                        let inside = gtk::Box::new(gtk::Orientation::Vertical, 0);
                        let name = gtk::Label::new(Some(&to.label()));
                        name.add_css_class("oma-bible-refname");
                        name.set_halign(gtk::Align::Start);
                        inside.append(&name);
                        let said = self
                            .bible
                            .borrow()
                            .as_ref()
                            .map(|b| b.verse(to.book, to.from.0, to.from.1))
                            .unwrap_or_default();
                        let said = wrapped(&said);
                        said.set_lines(3);
                        said.set_ellipsize(pango::EllipsizeMode::End);
                        said.add_css_class("oma-bible-said");
                        inside.append(&said);
                        row.set_child(Some(&inside));
                        let (me, to) = (self.clone(), *to);
                        row.connect_clicked(move |_| me.follow(to));
                        self.pane.append(&row);
                    }
                    if shown < found.len() {
                        let more = gtk::Button::with_label(&format!("Show all {}", found.len()));
                        more.add_css_class("flat");
                        more.set_halign(gtk::Align::Start);
                        let me = self.clone();
                        more.connect_clicked(move |_| {
                            me.all_refs.set(true);
                            me.fill_pane();
                        });
                        self.pane.append(&more);
                    }
                    let credit = wrapped(bible::CROSS_CREDIT);
                    credit.add_css_class("dim-label");
                    credit.add_css_class("caption");
                    self.pane.append(&credit);
                }
            }
        }

        // ---- the original ---------------------------------------------------
        if tab != 2 {
            return;
        }
        let corpus = if book < bible::MATTHEW { Corpus::Hebrew } else { Corpus::GreekNt };
        self.pane.append(&caption(if book < bible::MATTHEW { "Hebrew" } else { "Greek" }));
        if !corpus.missing().is_empty() {
            let fetch = gtk::Button::with_label(&format!("Fetch the {}", corpus.label()));
            fetch.set_halign(gtk::Align::Start);
            let me = self.clone();
            fetch.connect_clicked(move |_| me.ask(Fetch::Original(corpus)));
            self.pane.append(&fetch);
            return;
        }
        match corpus.read(&format!("{} {chapter}:{verse}", BOOKS[book].2)) {
            Ok(words) if !words.is_empty() => {
                let grid = gtk::Grid::builder().column_spacing(12).row_spacing(6).build();
                for (row, word) in words.iter().enumerate() {
                    let original = gtk::Label::new(Some(&word.text));
                    original.add_css_class("oma-bible-original");
                    original.set_halign(if book < bible::MATTHEW { gtk::Align::End } else { gtk::Align::Start });
                    original.set_valign(gtk::Align::Start);
                    original.set_selectable(true);
                    grid.attach(&original, 0, row as i32, 1, 1);
                    let about = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    about.set_hexpand(true);
                    about.append(&wrapped(&word.gloss));
                    let parse = wrapped(&match word.lemma.is_empty() {
                        true => word.parse.clone(),
                        false => format!("{} · {}", word.lemma, word.parse),
                    });
                    parse.add_css_class("dim-label");
                    parse.add_css_class("caption");
                    about.append(&parse);
                    grid.attach(&about, 1, row as i32, 1, 1);
                }
                self.pane.append(&grid);
                let credit = wrapped(crate::source::CREDIT);
                credit.add_css_class("dim-label");
                credit.add_css_class("caption");
                credit.set_margin_top(8);
                self.pane.append(&credit);
            }
            Ok(_) => {
                let none = gtk::Label::new(Some("This verse is not in the text"));
                none.add_css_class("dim-label");
                none.set_halign(gtk::Align::Start);
                self.pane.append(&none);
            }
            Err(why) => {
                let none = wrapped(&why);
                none.add_css_class("dim-label");
                self.pane.append(&none);
            }
        }
    }

    fn remove_note(self: &Rc<Self>, i: usize) {
        {
            let mut marks = self.marks.borrow_mut();
            if i < marks.note.len() {
                marks.note.remove(i);
            }
        }
        self.save_marks();
        self.render(false);
    }

    // ---- searching ---------------------------------------------------------

    /// The books a search is made in.
    fn scope_books(&self) -> std::ops::Range<usize> {
        match self.scope.get() {
            1 => 0..bible::MATTHEW,
            2 => bible::MATTHEW..BOOKS.len(),
            3 => self.scope_book.get()..self.scope_book.get() + 1,
            _ => 0..BOOKS.len(),
        }
    }

    /// Look for what was typed and show what has it in the pane.
    fn run_search(self: &Rc<Self>, typed: &str) {
        let typed = typed.trim();
        let Some(query) = bible::Query::parse(typed) else {
            *self.found.borrow_mut() = None;
            self.searching.set(false);
            self.fill_pane();
            return;
        };
        let hits = match self.bible.borrow().as_ref() {
            Some(bible) => bible.search(&query, self.scope_books()),
            None => return,
        };
        *self.found.borrow_mut() = Some(Found { typed: typed.to_string(), query, hits });
        self.hits_shown.set(FIRST_HITS);
        self.searching.set(true);
        // The pane is where it is shown, so the pane is shown.
        if !self.pane_btn.is_active() {
            self.pane_btn.set_active(true);
        }
        self.fill_search();
    }

    /// Set out what the search found.
    fn fill_search(self: &Rc<Self>) {
        while let Some(child) = self.pane.first_child() {
            self.pane.remove(&child);
        }
        let found = self.found.borrow();
        let Some(found) = found.as_ref() else { return };
        let bible = self.bible.borrow();
        let Some(bible) = bible.as_ref() else { return };

        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let title = gtk::Label::new(Some(&found.typed));
        title.add_css_class("title-3");
        title.set_halign(gtk::Align::Start);
        title.set_hexpand(true);
        title.set_ellipsize(pango::EllipsizeMode::End);
        head.append(&title);
        let close = gtk::Button::from_icon_name("window-close-symbolic");
        close.add_css_class("flat");
        close.set_tooltip_text(Some("Put the search away"));
        let me = self.clone();
        close.connect_clicked(move |_| {
            me.search.set_text("");
            *me.found.borrow_mut() = None;
            me.searching.set(false);
            me.fill_pane();
        });
        head.append(&close);
        self.pane.append(&head);

        let this_book = format!("{} only", BOOKS[self.scope_book.get().min(65)].2);
        let scope = gtk::DropDown::from_strings(&["The whole Bible", "The Old Testament", "The New Testament", &this_book]);
        scope.set_selected(self.scope.get());
        scope.set_halign(gtk::Align::Start);
        let me = self.clone();
        let typed = found.typed.clone();
        scope.connect_selected_notify(move |dd| {
            me.scope.set(dd.selected());
            let (me, typed) = (me.clone(), typed.clone());
            // Not from inside the list that is about to be taken down.
            glib::idle_add_local_once(move || me.run_search(&typed));
        });
        self.pane.append(&scope);

        let count = match found.hits.len() {
            0 => "No verse has it".to_string(),
            1 => "1 verse".to_string(),
            n => format!("{n} verses"),
        };
        let count = gtk::Label::new(Some(&format!("{count} · {}", bible.version.short())));
        count.add_css_class("heading");
        count.set_halign(gtk::Align::Start);
        count.set_margin_top(6);
        self.pane.append(&count);

        // How many in each book, in the order of the books.
        let mut by_book: Vec<(usize, usize)> = Vec::new();
        for (book, _, _) in &found.hits {
            match by_book.last_mut() {
                Some((b, n)) if b == book => *n += 1,
                _ => by_book.push((*book, 1)),
            }
        }
        if by_book.len() > 1 {
            let spread: Vec<String> = by_book.iter().map(|(b, n)| format!("{} {n}", BOOKS[*b].2)).collect();
            let spread = wrapped(&spread.join(" · "));
            spread.add_css_class("dim-label");
            spread.add_css_class("caption");
            self.pane.append(&spread);
        }

        let shown = found.hits.len().min(self.hits_shown.get());
        for &(book, chapter, verse) in &found.hits[..shown] {
            let row = gtk::Button::new();
            row.add_css_class("flat");
            row.add_css_class("oma-bible-ref");
            let inside = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let name = gtk::Label::new(Some(&Passage::verse(book, chapter, verse).label()));
            name.add_css_class("heading");
            name.set_halign(gtk::Align::Start);
            inside.append(&name);
            // The verse, with the words looked for in bold.
            let text = bible.verse(book, chapter, verse);
            let mut marked = String::new();
            let mut at = 0;
            for (from, to) in found.query.marks(&text) {
                marked.push_str(&glib::markup_escape_text(&text[at..from]));
                marked.push_str("<b>");
                marked.push_str(&glib::markup_escape_text(&text[from..to]));
                marked.push_str("</b>");
                at = to;
            }
            marked.push_str(&glib::markup_escape_text(&text[at..]));
            let said = wrapped("");
            said.set_markup(&marked);
            said.add_css_class("oma-bible-said");
            inside.append(&said);
            row.set_child(Some(&inside));
            let me = self.clone();
            row.connect_clicked(move |_| {
                me.trail.borrow_mut().clear();
                me.back.set_visible(false);
                me.show_chapter(book, chapter, Some(verse));
            });
            self.pane.append(&row);
        }
        if shown < found.hits.len() {
            let more = gtk::Button::with_label(&format!("Show more ({} left)", found.hits.len() - shown));
            more.set_halign(gtk::Align::Start);
            more.set_margin_top(6);
            let me = self.clone();
            more.connect_clicked(move |_| {
                // Kept where it was: only what is new is added below.
                let at = me.pane_scroll.vadjustment().value();
                me.hits_shown.set(me.hits_shown.get() + FIRST_HITS);
                me.fill_search();
                let scroll = me.pane_scroll.clone();
                glib::idle_add_local_once(move || scroll.vadjustment().set_value(at));
            });
            self.pane.append(&more);
        }
    }

    // ---- the plan ----------------------------------------------------------

    fn save_plan(&self) {
        let library = self.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        match self.plan.borrow().as_ref() {
            Some(plan) => {
                if let Err(e) = plan.save(&library) {
                    eprintln!("omaverse: could not save the reading plan: {e}");
                }
            }
            None => {
                let _ = std::fs::remove_file(Plan::file(&library));
            }
        }
    }

    /// Set out the day's readings above the page.
    fn fill_strip(self: &Rc<Self>) {
        while let Some(child) = self.strip.first_child() {
            self.strip.remove(&child);
        }
        let plan = self.plan.borrow();
        let Some(plan) = plan.as_ref() else {
            self.strip.set_visible(false);
            return;
        };
        self.strip.set_visible(true);
        let mut standing = plan.standing();
        if let Some(pace) = plan.pace(&today()) {
            standing.push_str(&format!(" · {pace}"));
        }
        if !plan.done() && plan.finished.last().is_some_and(|d| *d == today()) && plan.read.is_empty() {
            standing.push_str(" · today's is read, and next is");
        }
        // What the plan is and where it stands, and which of the day's this is.
        if let Some(track) = self.track.get() {
            let today = plan.today();
            if let Some((_, at, _, _)) = today.iter().find(|(i, _, _, _)| *i == track) {
                standing.push_str(&format!(" · {} · {} of {}", at.name, track + 1, today.len()));
            }
        }
        let label = gtk::Label::new(Some(&standing.to_uppercase()));
        label.add_css_class("oma-eyebrow");
        label.add_css_class("purple");
        self.strip.append(&label);
        for (i, track, reading, read) in plan.today() {
            let button = gtk::Button::with_label(&match read {
                true => format!("✓ {reading}"),
                false => reading.to_string(),
            });
            button.set_tooltip_text(Some(&match read {
                true => format!("{}: read. Click to read it again", track.name),
                false => format!("{}: click to read it", track.name),
            }));
            if self.track.get() == Some(i) {
                button.add_css_class("oma-secondary");
                button.add_css_class("purple");
            } else if read {
                button.add_css_class("flat");
            }
            let me = self.clone();
            button.connect_clicked(move |_| me.open_track(i));
            self.strip.append(&button);
        }
    }

    /// Put a track's reading for the day on the page.
    fn open_track(self: &Rc<Self>, track: usize) {
        let found = self.plan.borrow().as_ref().and_then(|plan| {
            let (_, t, reading, _) = plan.today().into_iter().find(|(i, ..)| *i == track)?;
            Some((bible::parse_passages(reading)?, t.name.clone()))
        });
        let Some((passages, name)) = found else { return };
        if let Some(first) = passages.first() {
            let mut place = self.place.borrow_mut();
            place.book = BOOKS[first.book].0.to_string();
            place.chapter = first.from.0;
        }
        *self.reading.borrow_mut() = Some((passages, name));
        self.track.set(Some(track));
        self.trail.borrow_mut().clear();
        self.back.set_visible(false);
        self.chosen.set(None);
        self.load(true);
    }

    /// The reading on the page has been read: tick it, and go on to the
    /// next of the day's that has not been.
    fn reading_done(self: &Rc<Self>) {
        let Some(track) = self.track.take() else { return };
        let next = {
            let mut plan = self.plan.borrow_mut();
            let Some(plan) = plan.as_mut() else { return };
            match plan.mark(track, &today()) {
                true => None,
                false => plan.today().into_iter().find(|(_, _, _, read)| !read).map(|(i, ..)| i),
            }
        };
        self.save_plan();
        match next {
            Some(next) => self.open_track(next),
            None => {
                self.done.set_visible(false);
                self.fill_strip();
            }
        }
    }

    /// Start a plan, or change the one that is being read.
    #[allow(clippy::type_complexity)]
    fn plan_dialog(self: &Rc<Self>) {
        let dialog = adw::AlertDialog::new(Some("Reading plan"), None);
        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
        column.set_width_request(460);

        // ---- the plan there is ---------------------------------------------
        let existing = self.plan.borrow().clone();
        if let Some(plan) = &existing {
            let standing = wrapped(&match plan.pace(&today()) {
                Some(pace) => format!("{} · {pace}", plan.standing()),
                None => plan.standing(),
            });
            standing.add_css_class("heading");
            column.append(&standing);
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let back = gtk::Button::with_label("Take back the last day");
            back.set_sensitive(plan.day > 0);
            row.append(&back);
            let length = plan.length().unwrap_or(plan.day + 3650).max(1);
            let to = gtk::SpinButton::with_range(1.0, length as f64, 1.0);
            to.set_value((plan.day + 1) as f64);
            let move_it = gtk::Button::with_label("Move to day");
            row.append(&move_it);
            row.append(&to);
            column.append(&row);
            let end = gtk::Button::with_label("End this plan");
            end.add_css_class("destructive-action");
            end.set_halign(gtk::Align::Start);
            end.set_tooltip_text(Some("Give the plan up. What has been read of it is forgotten."));
            column.append(&end);
            let (me, d) = (self.clone(), dialog.clone());
            back.connect_clicked(move |_| {
                if let Some(plan) = me.plan.borrow_mut().as_mut() {
                    plan.take_back();
                }
                me.changed_plan();
                d.close();
            });
            let (me, d) = (self.clone(), dialog.clone());
            move_it.connect_clicked(move |_| {
                if let Some(plan) = me.plan.borrow_mut().as_mut() {
                    plan.move_to(to.value() as usize);
                }
                me.changed_plan();
                d.close();
            });
            let (me, d) = (self.clone(), dialog.clone());
            end.connect_clicked(move |_| {
                d.close();
                let sure = adw::AlertDialog::new(
                    Some("End this plan?"),
                    Some("The plan and how far you have read in it are forgotten. Notes and colours are kept."),
                );
                sure.add_response("keep", "Keep it");
                sure.add_response("end", "End the plan");
                sure.set_response_appearance("end", adw::ResponseAppearance::Destructive);
                sure.set_close_response("keep");
                let me2 = me.clone();
                sure.connect_response(None, move |_, response| {
                    if response == "end" {
                        *me2.plan.borrow_mut() = None;
                        me2.changed_plan();
                    }
                });
                sure.present(Some(&me.view));
            });
            column.append(&caption("Start another in its place"));
        }

        // ---- a plan to start -----------------------------------------------
        let mut kinds: Vec<&str> = Ready::all().iter().map(|r| r.label()).collect();
        kinds.push("One of my own");
        let kind = gtk::DropDown::from_strings(&kinds);
        let years = gtk::DropDown::from_strings(&["Over one year", "Over two years", "Between two dates"]);
        let pick = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        pick.append(&kind);
        pick.append(&years);
        column.append(&pick);

        // Between two dates: each a button that opens a calendar.
        let dates = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let dates_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let span = wrapped("");
        span.set_max_width_chars(56);
        span.add_css_class("dim-label");
        let changed_dates: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let date_button = |days_on: i32| -> (gtk::MenuButton, Rc<RefCell<String>>) {
            let start = glib::DateTime::now_local().ok().and_then(|now| now.add_days(days_on).ok());
            let written = |d: &glib::DateTime| d.format("%Y-%m-%d").map(|s| s.to_string()).unwrap_or_default();
            let date = Rc::new(RefCell::new(start.as_ref().map(written).unwrap_or_default()));
            let button = gtk::MenuButton::builder().label(bibleplan::date_read(&date.borrow())).build();
            let calendar = gtk::Calendar::new();
            if let Some(start) = &start {
                calendar.select_day(start);
            }
            let popover = gtk::Popover::builder().child(&calendar).build();
            button.set_popover(Some(&popover));
            let (date2, button2, changed) = (date.clone(), button.clone(), changed_dates.clone());
            calendar.connect_day_selected(move |calendar| {
                *date2.borrow_mut() = written(&calendar.date());
                button2.set_label(&bibleplan::date_read(&date2.borrow()));
                let changed = changed.borrow().clone();
                if let Some(changed) = changed {
                    changed();
                }
            });
            (button, date)
        };
        let (from_btn, from) = date_button(0);
        let (to_btn, to) = date_button(364);
        dates_row.append(&gtk::Label::new(Some("From")));
        dates_row.append(&from_btn);
        dates_row.append(&gtk::Label::new(Some("to")));
        dates_row.append(&to_btn);
        dates.append(&dates_row);
        dates.append(&span);
        column.append(&dates);
        let about = wrapped("");
        about.set_max_width_chars(56);
        about.add_css_class("dim-label");
        column.append(&about);

        // One of one's own: a name, and a row for each track.
        let own = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let name = gtk::Entry::builder().placeholder_text("What to call it").text("My plan").build();
        own.append(&name);
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 4);
        own.append(&rows);
        let add = gtk::Button::with_label("Add a track");
        add.set_halign(gtk::Align::Start);
        own.append(&add);
        let summary = wrapped("");
        summary.set_max_width_chars(56);
        own.append(&summary);
        column.append(&own);

        type Row = (gtk::Box, gtk::Entry, gtk::SpinButton, gtk::CheckButton);
        let tracks: Rc<RefCell<Vec<Row>>> = Rc::new(RefCell::new(Vec::new()));
        // What the rows come to, and whether a plan can be made of them.
        let reckon: Rc<dyn Fn()> = {
            let (tracks, summary, dialog, kind) = (tracks.clone(), summary.clone(), dialog.clone(), kind.clone());
            let (years, from, to, span) = (years.clone(), from.clone(), to.clone(), span.clone());
            Rc::new(move || {
                let custom = kind.selected() as usize == Ready::all().len();
                // Between dates: how long that is, and whether it can be.
                let mut dated = true;
                if !custom && years.selected() == 2 {
                    let ready = Ready::all()[kind.selected() as usize];
                    let days = bibleplan::days_between(&from.borrow(), &to.borrow());
                    let (text, good) = match days {
                        None => ("The last day is before the first".to_string(), false),
                        Some(n) if n > bibleplan::MOST_DAYS => ("Ten years at the most".to_string(), false),
                        Some(n) if ready == Ready::MCheyne && n != 365 && n != 730 => {
                            (format!("{n} days: M'Cheyne's calendar is 365 days, or 730"), false)
                        }
                        Some(1) => ("1 day".to_string(), true),
                        Some(n) => (format!("{n} days"), true),
                    };
                    span.set_text(&text);
                    if good {
                        span.remove_css_class("error");
                    } else {
                        span.add_css_class("error");
                    }
                    dated = good;
                }
                let mut lines = Vec::new();
                let mut sound = !tracks.borrow().is_empty();
                for (_, what, a_day, again) in tracks.borrow().iter() {
                    match bibleplan::chapters_named(&what.text()) {
                        Some(chapters) => {
                            let days = chapters.len().div_ceil(a_day.value() as usize);
                            lines.push(format!(
                                "{}: {} chapters, {days} days{}",
                                what.text().trim(),
                                chapters.len(),
                                if again.is_active() { ", then again" } else { "" }
                            ));
                            what.remove_css_class("error");
                        }
                        None => {
                            sound = false;
                            if !what.text().trim().is_empty() {
                                what.add_css_class("error");
                            }
                        }
                    }
                }
                summary.set_text(&lines.join("\n"));
                dialog.set_response_enabled("start", if custom { sound } else { dated });
            })
        };
        let add_row: Rc<dyn Fn(&str, f64)> = {
            let (tracks, rows, reckon) = (tracks.clone(), rows.clone(), reckon.clone());
            Rc::new(move |what: &str, a_day: f64| {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                let entry = gtk::Entry::builder()
                    .placeholder_text("Psalms · Matthew-John · Isaiah 40-66 · NT · Tanakh")
                    .text(what)
                    .hexpand(true)
                    .build();
                entry.set_tooltip_text(Some(
                    "Books, runs of books or chapters, set apart by commas. OT, NT and Bible stand for those.",
                ));
                let spin = gtk::SpinButton::with_range(1.0, 30.0, 1.0);
                spin.set_value(a_day);
                spin.set_tooltip_text(Some("Chapters a day"));
                let again = gtk::CheckButton::with_label("again");
                again.set_tooltip_text(Some("Begin it again when it has been read through, while the plan lasts"));
                let remove = gtk::Button::from_icon_name("list-remove-symbolic");
                remove.add_css_class("flat");
                row.append(&entry);
                row.append(&spin);
                row.append(&gtk::Label::new(Some("a day")));
                row.append(&again);
                row.append(&remove);
                rows.append(&row);
                let r = reckon.clone();
                entry.connect_changed(move |_| r());
                let r = reckon.clone();
                spin.connect_value_changed(move |_| r());
                let r = reckon.clone();
                again.connect_toggled(move |_| r());
                let (tracks2, rows2, row2, r) = (tracks.clone(), rows.clone(), row.clone(), reckon.clone());
                remove.connect_clicked(move |_| {
                    tracks2.borrow_mut().retain(|(b, ..)| *b != row2);
                    rows2.remove(&row2);
                    r();
                });
                tracks.borrow_mut().push((row, entry, spin, again));
            })
        };
        add_row("Psalms", 1.0);
        add_row("Matthew-John", 2.0);
        {
            let add_row = add_row.clone();
            let reckon = reckon.clone();
            add.connect_clicked(move |_| {
                add_row("", 1.0);
                reckon();
            });
        }
        let show: Rc<dyn Fn()> = {
            let (kind, years, about, own, reckon, dates) =
                (kind.clone(), years.clone(), about.clone(), own.clone(), reckon.clone(), dates.clone());
            Rc::new(move || {
                let at = kind.selected() as usize;
                let ready = Ready::all().get(at).copied();
                years.set_visible(ready.is_some());
                dates.set_visible(ready.is_some() && years.selected() == 2);
                own.set_visible(ready.is_none());
                about.set_text(match ready {
                    Some(ready) => ready.about(),
                    None => {
                        "One track or several, read side by side: each is what to read and how many chapters \
                         of it a day. The plan lasts as long as its longest track that is read once."
                    }
                });
                reckon();
            })
        };
        {
            let show = show.clone();
            kind.connect_selected_notify(move |_| show());
        }
        {
            let show = show.clone();
            years.connect_selected_notify(move |_| show());
        }
        *changed_dates.borrow_mut() = Some(reckon.clone());

        dialog.set_extra_child(Some(&column));
        dialog.add_response("close", "Close");
        dialog.add_response("start", if existing.is_some() { "Start this one instead" } else { "Start this plan" });
        dialog.set_response_appearance("start", adw::ResponseAppearance::Suggested);
        dialog.set_close_response("close");
        show();
        let me = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "start" {
                return;
            }
            let plan = match Ready::all().get(kind.selected() as usize) {
                Some(ready) if years.selected() == 2 => match ready.make_between(&from.borrow(), &to.borrow()) {
                    Some(plan) => plan,
                    None => return,
                },
                Some(ready) => ready.make(years.selected() as usize + 1),
                None => {
                    let made: Vec<bibleplan::Track> = tracks
                        .borrow()
                        .iter()
                        .filter_map(|(_, what, a_day, again)| {
                            let chapters = bibleplan::chapters_named(&what.text())?;
                            Some(bibleplan::track_of(
                                what.text().trim(),
                                &chapters,
                                a_day.value() as usize,
                                again.is_active(),
                            ))
                        })
                        .collect();
                    if made.is_empty() {
                        return;
                    }
                    let called = name.text().trim().to_string();
                    Plan {
                        name: if called.is_empty() { "My plan".to_string() } else { called },
                        tracks: made,
                        ..Plan::default()
                    }
                }
            };
            *me.plan.borrow_mut() = Some(plan);
            me.changed_plan();
        });
        dialog.present(Some(&self.view));
    }

    /// The plan is another plan, or at another day: save it, and let go of
    /// whatever reading of the old one was on the page.
    fn changed_plan(self: &Rc<Self>) {
        self.save_plan();
        self.track.set(None);
        self.done.set_visible(false);
        self.fill_strip();
    }
}

/// The page as it is being set.
struct Page<'a> {
    buffer: &'a gtk::TextBuffer,
    words: &'a mut Vec<Word>,
    marks: &'a Marks,
    version: &'a str,
    numbers: bool,
    by_line: bool,
}

impl Page<'_> {
    fn put(&self, text: &str, tags: &[&str]) {
        let mut end = self.buffer.end_iter();
        self.buffer.insert_with_tags_by_name(&mut end, text, tags);
    }

    fn at(&self) -> i32 {
        self.buffer.end_iter().offset()
    }

    /// Whether the last thing on the page ends a line.
    fn at_line_start(&self) -> bool {
        let mut end = self.buffer.end_iter();
        !end.backward_char() || end.char() == '\n'
    }

    /// Set the part of a chapter that a passage takes in.
    fn chapter(&mut self, blocks: &[Block], passage: &Passage, chapter: u16) {
        let book = passage.book;
        let name = match book == bible::PSALMS {
            true => format!("Psalm {chapter}"),
            false => format!("{} {chapter}", BOOKS[book].2),
        };
        self.put(&format!("{name}\n"), &["chapter"]);
        // Headings wait for the words they stand over: where a passage
        // leaves those out, their heading goes with them.
        let mut waiting: Vec<&Block> = Vec::new();
        let mut verse: u16 = 0;
        let mut word: u16 = 0;
        let mut last_was_gap = true;
        for block in blocks {
            if !block.kind.is_text() {
                waiting.push(block);
                continue;
            }
            let para = match block.kind {
                Kind::Title => "title",
                Kind::Para => "para",
                Kind::Poetry(1) => "q1",
                Kind::Poetry(2) => "q2",
                Kind::Poetry(_) => "q3",
                Kind::List(1) => "l1",
                Kind::List(_) => "l2",
                Kind::Right => "right",
                Kind::Centre => "centre",
                _ => "flush",
            };
            let mut start = self.at();
            let mut begun = false;
            // A space is not wanted at the head of a line or after a number.
            let mut trim = true;
            for (n, span) in block.spans.iter().enumerate() {
                let inside = |v: u16| passage.holds(chapter, v.max(1));
                // A note's mark stands against the word before it.
                let noted = self.numbers && matches!(block.spans.get(n + 1), Some(Span::Note(_)));
                match span {
                    Span::Verse(n) => {
                        verse = *n;
                        word = 0;
                        if !inside(verse) {
                            continue;
                        }
                        if !begun {
                            self.headings(&mut waiting, &mut last_was_gap);
                            start = self.at();
                            begun = true;
                        }
                        if self.by_line && !self.at_line_start() {
                            self.put("\n", &[]);
                        }
                        if self.numbers {
                            self.put(&format!("{verse}\u{a0}"), &["number"]);
                        }
                        if self.marks.noted_whole(book, chapter, verse, self.version) {
                            self.put("✎\u{a0}", &["mine"]);
                        }
                        trim = true;
                    }
                    Span::Text(text, style) => {
                        if !inside(verse) {
                            continue;
                        }
                        // Two runs that meet at a space have one between them.
                        let spaced_already = {
                            let mut end = self.buffer.end_iter();
                            end.backward_char() && end.char() == ' '
                        };
                        let text = if trim || spaced_already { text.trim_start() } else { text.as_str() };
                        let spaced = noted && text.ends_with(' ');
                        let text = if noted { text.trim_end() } else { text };
                        if text.is_empty() {
                            continue;
                        }
                        if !begun {
                            self.headings(&mut waiting, &mut last_was_gap);
                            start = self.at();
                            begun = true;
                        }
                        // A verse to a line runs its lines of poetry together.
                        if self.by_line && trim && !self.at_line_start() {
                            let mut end = self.buffer.end_iter();
                            if end.backward_char() && !end.char().is_whitespace() {
                                self.put(" ", &[]);
                            }
                        }
                        trim = false;
                        let from = self.at();
                        let mut tags: Vec<&str> = Vec::new();
                        if style.italic || (self.by_line && block.kind == Kind::Title) {
                            tags.push("italic");
                        }
                        if style.jesus {
                            tags.push("jesus");
                        }
                        if style.lord {
                            tags.push("lord");
                        }
                        self.put(text, &tags);
                        if noted {
                            self.put("*", &["mark"]);
                            if spaced {
                                self.put(" ", &[]);
                                trim = true;
                            }
                        }
                        let mut begins: Option<i32> = None;
                        for (i, c) in text.chars().chain(std::iter::once(' ')).enumerate() {
                            match (c.is_whitespace(), begins) {
                                (false, None) => begins = Some(from + i as i32),
                                (true, Some(b)) => {
                                    self.words.push(Word { from: b, to: from + i as i32, book, chapter, verse, word });
                                    word += 1;
                                    begins = None;
                                }
                                _ => {}
                            }
                        }
                    }
                    // Its mark went in with the words before it.
                    Span::Note(_) => {}
                }
            }
            if !begun {
                // Nothing of this block is in the passage; what waited for
                // it waits no longer.
                if !passage.holds(chapter, verse.max(1)) {
                    waiting.clear();
                }
                continue;
            }
            last_was_gap = false;
            if !self.by_line {
                self.put("\n", &[]);
                self.buffer.apply_tag_by_name(para, &self.buffer.iter_at_offset(start), &self.buffer.end_iter());
            }
        }
        if self.by_line {
            if !self.at_line_start() {
                self.put("\n", &[]);
            }
            // Every line of the chapter hangs from its number.
            let mut from = self.buffer.start_iter();
            if let Some((found, _)) = from.forward_search(&format!("{name}\n"), gtk::TextSearchFlags::TEXT_ONLY, None) {
                from = found;
            }
            self.buffer.apply_tag_by_name("line", &from, &self.buffer.end_iter());
        }
    }

    /// Set the headings that were waiting for words.
    fn headings(&self, waiting: &mut Vec<&Block>, last_was_gap: &mut bool) {
        for block in waiting.drain(..) {
            let tag = match block.kind {
                Kind::Blank => {
                    // One gap at most, and none under a heading.
                    if !*last_was_gap && !self.by_line {
                        self.put("\n", &["gap"]);
                        *last_was_gap = true;
                    }
                    continue;
                }
                Kind::Heading(0) => "division",
                Kind::Heading(1) => "heading",
                Kind::Heading(_) => "subheading",
                _ => "parallel",
            };
            if self.by_line && !self.at_line_start() {
                self.put("\n", &[]);
            }
            let text: String = block
                .spans
                .iter()
                .filter_map(|s| match s {
                    Span::Text(t, _) => Some(t.as_str()),
                    _ => None,
                })
                .collect();
            self.put(&format!("{}\n", text.trim()), &[tag]);
            *last_was_gap = true;
        }
    }
}
