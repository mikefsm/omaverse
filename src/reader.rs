//! Reading a text: a chapter or a passage on the page, every word coloured by
//! how well its form is known.
//!
//! A word that is not known is clicked: its dictionary form, parsing and gloss
//! come up below, and it is given a grade there. Grading is the only thing
//! that changes what is known, and it changes it for the form wherever it
//! occurs, so the page grows plainer as the reading goes on. Meeting a word
//! marks its form as seen and nothing more.
//!
//! The page is a text view, not a flow of widgets: a long chapter is a
//! couple of thousand words, and it has to wrap and scroll as text does.

use crate::interlinear::Language;
use crate::reading::{self, Knowledge};
use crate::reference::Reference;
use crate::source::{Corpus, Index, Sourced};
use gtk4 as gtk;
use gtk4::gdk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::{AdwDialogExt, AlertDialogExt, BreakpointBinExt};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

type OnDone = RefCell<Option<Box<dyn Fn(String)>>>;

/// Called with a text that has to be fetched before it can be read.
type OnFetch = RefCell<Option<Box<dyn Fn(Corpus)>>>;

/// Where reading was left, and how the page was set.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct Place {
    corpus: String,
    book: String,
    chapter: u16,
    #[serde(default = "default_size")]
    size: i32,
    /// Forms of words at least this common are left uncoloured. Nought
    /// colours them all.
    #[serde(default)]
    rarer_than: u32,
}

fn default_size() -> i32 {
    22
}

impl Default for Place {
    fn default() -> Place {
        Place { corpus: "greek-nt".into(), book: "John".into(), chapter: 1, size: default_size(), rarer_than: 0 }
    }
}

/// A word on the page: what the text says of it, where it stands in the
/// buffer, and the name its form goes by.
struct Shown {
    word: Sourced,
    key: String,
    from: i32,
    to: i32,
}

/// The thresholds offered for leaving common words uncoloured.
const RARER: [(u32, &str); 5] =
    [(0, "All words"), (50, "Under 50×"), (30, "Under 30×"), (10, "Under 10×"), (5, "Under 5×")];

pub struct Reader {
    pub root: gtk::Box,
    inner: Rc<Inner>,
}

struct Inner {
    library: RefCell<PathBuf>,
    known: RefCell<Knowledge>,
    place: RefCell<Place>,
    index: RefCell<Option<(Corpus, Index)>>,
    /// A passage from the plan, read in place of a whole chapter.
    passage: RefCell<Option<String>>,
    /// Every word of the chapter or passage, and those of them on the page.
    all: RefCell<Vec<Sourced>>,
    shown: RefCell<Vec<Shown>>,
    selected: Cell<Option<usize>>,
    /// One verse at a time, and which.
    by_verse: Cell<bool>,
    verse_at: Cell<usize>,
    /// Set while the controls are being set rather than used.
    setting: Cell<bool>,

    corpus_dd: gtk::DropDown,
    book_dd: gtk::DropDown,
    chapter_dd: gtk::DropDown,
    rarer_dd: gtk::DropDown,
    heading: gtk::Label,
    eyebrow: gtk::Label,
    /// The page's words by grade, at the foot.
    counts: gtk::Label,
    /// The ladder's swatches, which the page takes its colours from.
    chips: Vec<gtk::Box>,
    /// What the side says when no word is in hand.
    nothing: gtk::Label,
    /// Which of the sitting's passages this is, and of how many.
    plan_place: Cell<Option<(usize, usize)>>,
    pages: gtk::Stack,
    missing: adw::StatusPage,
    view: gtk::TextView,
    verse_bar: gtk::Box,
    verse_label: gtk::Label,
    panel: gtk::Box,
    word: gtk::Label,
    about: gtk::Label,
    gloss: gtk::Label,
    grades: Vec<gtk::ToggleButton>,
    on_fetch: OnFetch,
    to_plan: gtk::Button,
    on_back: RefCell<Option<Box<dyn Fn()>>>,
    on_moved: RefCell<Option<Box<dyn Fn()>>>,
    read_it: gtk::Button,
    /// Called with a passage from the plan that has been read through.
    on_done: OnDone,
}

impl Reader {
    pub fn new() -> Reader {
        // ---- controls ------------------------------------------------------
        let labels: Vec<&str> = Corpus::all().iter().map(|c| c.label()).collect();
        let corpus_dd = gtk::DropDown::from_strings(&labels);
        let book_dd = gtk::DropDown::from_strings(&[]);
        let chapter_dd = gtk::DropDown::from_strings(&[]);
        let back = gtk::Button::from_icon_name("go-previous-symbolic");
        back.set_tooltip_text(Some("The chapter before"));
        let on = gtk::Button::from_icon_name("go-next-symbolic");
        on.set_tooltip_text(Some("The chapter after"));

        let verse = gtk::ToggleButton::with_label("One verse");
        verse.set_tooltip_text(Some("One verse at a time, with the verse before and after a click away"));
        let whole = gtk::ToggleButton::with_label("Whole");
        whole.set_tooltip_text(Some("The whole chapter or passage, in its paragraphs"));
        whole.set_group(Some(&verse));
        whole.set_active(true);
        let views = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        views.add_css_class("linked");
        views.append(&verse);
        views.append(&whole);

        let rarer: Vec<&str> = RARER.iter().map(|(_, label)| *label).collect();
        let rarer_dd = gtk::DropDown::from_strings(&rarer);
        rarer_dd.set_tooltip_text(Some(
            "Colour only words rarer than this in the whole text, so the common ones stop standing out",
        ));
        let smaller = gtk::Button::with_label("A−");
        smaller.set_tooltip_text(Some("Smaller text"));
        let larger = gtk::Button::with_label("A+");
        larger.set_tooltip_text(Some("Larger text"));

        let to_plan = gtk::Button::with_label("‹ Plan");
        to_plan.add_css_class("oma-ghost");
        to_plan.set_tooltip_text(Some("Back to today's reading"));
        to_plan.set_visible(false);
        // The one filled button of the page, and it says what it will mark.
        let read_it = gtk::Button::with_label("Mark read");
        read_it.set_tooltip_text(Some("Mark this passage as read and go back to the plan"));
        read_it.add_css_class("oma-primary");
        read_it.set_visible(false);
        for button in [&smaller, &larger, &back, &on] {
            button.add_css_class("oma-narrow");
        }
        let sizes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        sizes.add_css_class("linked");
        sizes.append(&smaller);
        sizes.append(&larger);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        bar.add_css_class("oma-bar");
        bar.append(&corpus_dd);
        bar.append(&book_dd);
        bar.append(&back);
        bar.append(&chapter_dd);
        bar.append(&on);
        let bar_gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bar_gap.set_hexpand(true);
        bar.append(&bar_gap);
        bar.append(&views);
        bar.append(&rarer_dd);
        bar.append(&sizes);
        let bar_scroll = gtk::ScrolledWindow::builder()
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&bar)
            .build();

        // What is showing, for the window's title; it is not itself shown.
        let heading = gtk::Label::new(None);
        // Above the text, when the passage is one the plan asked for.
        let eyebrow = gtk::Label::new(None);
        eyebrow.add_css_class("oma-eyebrow");
        eyebrow.set_halign(gtk::Align::Start);
        eyebrow.set_margin_start(28);
        eyebrow.set_margin_top(14);
        eyebrow.set_margin_end(28);
        eyebrow.set_wrap(true);
        eyebrow.set_xalign(0.0);
        eyebrow.set_visible(false);

        // ---- the page ------------------------------------------------------
        let view = gtk::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .wrap_mode(gtk::WrapMode::Word)
            .left_margin(28)
            .right_margin(28)
            .top_margin(14)
            .bottom_margin(40)
            .pixels_below_lines(12)
            .pixels_inside_wrap(12)
            .build();
        view.add_css_class("oma-read");
        let buffer = view.buffer();
        // Red for what is not known, through to nothing at all for what is
        // read without thinking. The colours are the theme's, and are given
        // to these when the page is coloured.
        for n in 0..5 {
            buffer.create_tag(Some(&format!("g{n}")), &[]);
        }
        buffer.create_tag(
            Some("number"),
            &[("scale", &0.5), ("rise", &(7 * pango::SCALE)), ("family", &"IBM Plex Mono")],
        );
        buffer.create_tag(Some("chosen"), &[]);
        let page = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&view)
            .build();

        let missing = adw::StatusPage::builder().icon_name("folder-download-symbolic").build();
        let fetch = gtk::Button::with_label("Fetch the text");
        fetch.add_css_class("oma-primary");
        fetch.set_halign(gtk::Align::Center);
        missing.set_child(Some(&fetch));

        let before = gtk::Button::with_label("← Verse before");
        let after = gtk::Button::with_label("Verse after →");
        let verse_label = gtk::Label::new(None);
        verse_label.set_hexpand(true);
        verse_label.add_css_class("oma-sub");
        let verse_bar = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        verse_bar.set_margin_start(24);
        verse_bar.set_margin_end(24);
        verse_bar.set_margin_bottom(8);
        verse_bar.append(&before);
        verse_bar.append(&verse_label);
        verse_bar.append(&after);
        verse_bar.set_visible(false);

        // The text in a column down the middle, no wider than reads well.
        let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
        column.append(&eyebrow);
        column.append(&page);
        column.append(&verse_bar);
        let clamp = adw::Clamp::builder().maximum_size(700).tightening_threshold(560).child(&column).hexpand(true).build();

                // ---- the word in hand ---------------------------------------------
        let word = gtk::Label::new(None);
        word.add_css_class("oma-read-word");
        word.set_halign(gtk::Align::Start);
        word.set_selectable(true);
        let about = gtk::Label::new(None);
        about.set_halign(gtk::Align::Start);
        about.set_wrap(true);
        about.set_xalign(0.0);
        let gloss = gtk::Label::new(None);
        gloss.add_css_class("oma-read-gloss");
        gloss.set_halign(gtk::Align::Start);
        gloss.set_wrap(true);
        gloss.set_xalign(0.0);
        gloss.set_selectable(true);

        // The dictionary form, the parsing said in words, and how often the
        // word comes.
        about.add_css_class("oma-sub");
        word.set_wrap(true);
        word.set_xalign(0.0);

        // The grades as a ladder, each with its number, its colour and its
        // name, and the word's own marked.
        let ladder = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let mut grades = Vec::new();
        let mut chips = Vec::new();
        for (n, name) in reading::GRADES.iter().enumerate() {
            let number = gtk::Label::new(Some(&n.to_string()));
            number.add_css_class("oma-rung-n");
            let chip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            chip.add_css_class("oma-swab");
            chip.add_css_class(&format!("g{n}"));
            chip.set_valign(gtk::Align::Center);
            let said = gtk::Label::new(Some(name));
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
            row.append(&number);
            row.append(&chip);
            row.append(&said);
            let button = gtk::ToggleButton::builder().child(&row).build();
            button.add_css_class("flat");
            button.add_css_class("oma-rung");
            button.set_focus_on_click(false);
            button.set_tooltip_text(Some(&format!("Grade this word {n}, {name} (press {n})")));
            button.update_property(&[gtk::accessible::Property::Label(&format!("{n}, {name}"))]);
            ladder.append(&button);
            grades.push(button);
            chips.push(chip);
        }
        let verse_grade = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        let mut verse_buttons = Vec::new();
        for n in 0..6u8 {
            let button = gtk::Button::with_label(&n.to_string());
            button.add_css_class("flat");
            button.add_css_class("oma-narrow");
            button.set_focus_on_click(false);
            button.set_tooltip_text(Some(&format!(
                "Grade every word of this verse {n}, {}",
                reading::GRADES[n as usize]
            )));
            verse_grade.append(&button);
            verse_buttons.push(button);
        }
        let small = |text: &str| {
            let label = gtk::Label::new(Some(text));
            label.add_css_class("oma-eyebrow");
            label.set_halign(gtk::Align::Start);
            label.set_margin_top(14);
            label
        };
        let hint = gtk::Label::new(Some("0–5 grades the word and moves on. Tab is the next word, Esc lets go."));
        hint.add_css_class("oma-sub");
        hint.add_css_class("oma-small");
        hint.set_wrap(true);
        hint.set_xalign(0.0);
        hint.set_margin_top(10);

        let panel = gtk::Box::new(gtk::Orientation::Vertical, 4);
        panel.append(&word);
        panel.append(&gloss);
        panel.append(&about);
        panel.append(&small("HOW WELL YOU KNOW IT"));
        panel.append(&ladder);
        panel.append(&small("WHOLE VERSE"));
        panel.append(&verse_grade);
        panel.append(&hint);
        panel.set_visible(false);
        let nothing = gtk::Label::new(Some(
            "Click a word for what it means, its dictionary form and its parsing, and to say how well you know it.",
        ));
        nothing.add_css_class("oma-sub");
        nothing.set_wrap(true);
        nothing.set_xalign(0.0);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.add_css_class("oma-side");
        side.append(&nothing);
        side.append(&panel);
        let side_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&side)
            .build();
        side_scroll.set_size_request(290, -1);

        let middle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        middle.set_vexpand(true);
        middle.append(&clamp);
        middle.append(&side_scroll);

        let pages = gtk::Stack::new();
        pages.add_named(&middle, Some("page"));
        pages.add_named(&missing, Some("missing"));

        // ---- the foot ------------------------------------------------------
        let counts = gtk::Label::new(None);
        counts.set_hexpand(true);
        counts.set_halign(gtk::Align::Start);
        counts.set_ellipsize(pango::EllipsizeMode::End);
        let status = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        status.add_css_class("oma-status");
        status.append(&to_plan);
        status.append(&counts);
        status.append(&read_it);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&bar_scroll);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&pages);
        body.append(&status);
        // In a narrow window the word goes under the text, as it used to be.
        let bin = adw::BreakpointBin::builder().child(&body).vexpand(true).build();
        bin.set_size_request(340, 300);
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            640.0,
            adw::LengthUnit::Px,
        ));
        narrow.add_setter(&middle, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
        narrow.add_setter(&side_scroll, "max-content-height", Some(&260.to_value()));
        bin.add_breakpoint(narrow);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bin);

                let inner = Rc::new(Inner {
            library: RefCell::new(PathBuf::new()),
            known: RefCell::new(Knowledge::default()),
            place: RefCell::new(Place::default()),
            index: RefCell::new(None),
            passage: RefCell::new(None),
            all: RefCell::new(Vec::new()),
            shown: RefCell::new(Vec::new()),
            selected: Cell::new(None),
            by_verse: Cell::new(false),
            verse_at: Cell::new(0),
            setting: Cell::new(false),
            corpus_dd: corpus_dd.clone(),
            book_dd: book_dd.clone(),
            chapter_dd: chapter_dd.clone(),
            rarer_dd: rarer_dd.clone(),
            heading,
            eyebrow,
            counts,
            chips,
            nothing,
            plan_place: Cell::new(None),
            pages,
            missing,
            view: view.clone(),
            verse_bar,
            verse_label,
            panel,
            word,
            about,
            gloss,
            grades: grades.clone(),
            on_fetch: RefCell::new(None),
            to_plan: to_plan.clone(),
            on_back: RefCell::new(None),
            on_moved: RefCell::new(None),
            read_it: read_it.clone(),
            on_done: RefCell::new(None),
        });
        {
            let me = inner.clone();
            read_it.connect_clicked(move |_| me.finish());
        }
        {
            let me = inner.clone();
            to_plan.connect_clicked(move |_| {
                if let Some(f) = me.on_back.borrow().as_ref() {
                    f();
                }
            });
        }

        // ---- wiring --------------------------------------------------------
        {
            let me = inner.clone();
            corpus_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                let corpus = Corpus::all()[(dd.selected() as usize).min(2)];
                let book = corpus.books()[if corpus == Corpus::GreekNt { 3 } else { 0 }];
                me.go(corpus, book, 1);
            });
        }
        {
            let me = inner.clone();
            book_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                let corpus = me.corpus();
                if let Some(book) = corpus.books().get(dd.selected() as usize) {
                    me.go(corpus, book, 1);
                }
            });
        }
        {
            let me = inner.clone();
            chapter_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                let book = me.place.borrow().book.clone();
                me.go(me.corpus(), &book, dd.selected() as u16 + 1);
            });
        }
        for (button, by) in [(&back, -1i32), (&on, 1)] {
            let me = inner.clone();
            button.connect_clicked(move |_| me.turn(by));
        }
        {
            let me = inner.clone();
            whole.connect_toggled(move |b| {
                me.by_verse.set(!b.is_active());
                me.lay_out();
            });
        }
        for (button, by) in [(&before, -1isize), (&after, 1)] {
            let me = inner.clone();
            button.connect_clicked(move |_| {
                let to = me.verse_at.get() as isize + by;
                if to >= 0 {
                    me.verse_at.set(to as usize);
                    me.lay_out();
                }
            });
        }
        {
            let me = inner.clone();
            rarer_dd.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                me.place.borrow_mut().rarer_than = RARER[(dd.selected() as usize).min(RARER.len() - 1)].0;
                me.colour();
                me.keep_place();
            });
        }
        for (button, by) in [(&smaller, -2), (&larger, 2)] {
            let me = inner.clone();
            button.connect_clicked(move |_| {
                let size = (me.place.borrow().size + by).clamp(12, 48);
                me.place.borrow_mut().size = size;
                me.set_size();
                me.keep_place();
            });
        }
        for (n, button) in grades.iter().enumerate() {
            let me = inner.clone();
            button.connect_clicked(move |_| me.grade(n as u8, true));
        }
        for (n, button) in verse_buttons.iter().enumerate() {
            let me = inner.clone();
            button.connect_clicked(move |_| me.grade_verse(n as u8));
        }
        {
            let me = inner.clone();
            fetch.connect_clicked(move |_| {
                if let Some(f) = me.on_fetch.borrow().as_ref() {
                    f(me.corpus());
                }
            });
        }
        {
            // A word is chosen by clicking it.
            let me = inner.clone();
            let click = gtk::GestureClick::new();
            // Before the text has it, which would take the click for the
            // start of a selection.
            click.set_propagation_phase(gtk::PropagationPhase::Capture);
            click.connect_pressed(move |g, _, x, y| {
                let view = &me.view;
                let (bx, by) = view.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
                let Some(iter) = view.iter_at_location(bx, by) else { return };
                let at = iter.offset();
                let found = me.shown.borrow().iter().position(|w| at >= w.from && at < w.to);
                if found.is_some() {
                    g.set_state(gtk::EventSequenceState::Claimed);
                    me.choose(found, true);
                    view.grab_focus();
                }
            });
            view.add_controller(click);
        }
        {
            let me = inner.clone();
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, mods| {
                if mods.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::META_MASK) {
                    return glib::Propagation::Proceed;
                }
                let count = me.shown.borrow().len();
                let at = me.selected.get();
                match key {
                    gdk::Key::Escape => me.choose(None, false),
                    gdk::Key::Tab | gdk::Key::Right if count > 0 => match at {
                        Some(a) if a + 1 >= count => me.past_the_end(),
                        Some(a) => me.choose(Some(a + 1), true),
                        None => me.choose(Some(0), true),
                    },
                    gdk::Key::ISO_Left_Tab | gdk::Key::Left if count > 0 => {
                        me.choose(Some(at.map_or(0, |a| a.saturating_sub(1))), true)
                    }
                    other => match other.to_unicode().and_then(|c| c.to_digit(10)) {
                        Some(n) if n <= 5 && at.is_some() => me.grade(n as u8, true),
                        _ => return glib::Propagation::Proceed,
                    },
                }
                glib::Propagation::Stop
            });
            view.add_controller(keys);
        }

        {
            // Light or dark, the page is coloured again in the colours that
            // go with it, once they have been worked out.
            let me = inner.clone();
            adw::StyleManager::default().connect_dark_notify(move |_| {
                let me = me.clone();
                glib::timeout_add_local_once(std::time::Duration::from_millis(120), move || me.colour());
            });
        }

        Reader { root, inner }
    }

    /// Read from this Library: what is known is kept in it, and so is the
    /// place.
    pub fn set_library(&self, library: &Path) {
        self.save();
        *self.inner.library.borrow_mut() = library.to_path_buf();
        *self.inner.known.borrow_mut() = Knowledge::load(library);
        let place = std::fs::read_to_string(reading::folder(library).join("place.toml"))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default();
        *self.inner.place.borrow_mut() = place;
    }

    /// Go back to where reading was left.
    pub fn resume(&self) {
        *self.inner.passage.borrow_mut() = None;
        self.inner.load();
    }

    /// Read one passage, as the plan asks for it.
    pub fn open_passage(&self, corpus: Corpus, reference: &str) {
        let Some(parsed) = Reference::parse(reference) else { return };
        {
            let mut place = self.inner.place.borrow_mut();
            place.corpus = corpus.key().to_string();
            if let Some(book) = &parsed.book {
                place.book = book.clone();
            }
            place.chapter = parsed.start.chapter.max(1);
        }
        *self.inner.passage.borrow_mut() = Some(reference.to_string());
        self.inner.load();
    }

    /// Show again what was showing, after its text has been fetched.
    pub fn refresh(&self) {
        *self.inner.index.borrow_mut() = None;
        self.inner.load();
    }

    /// Say which of the sitting's passages the one showing is.
    pub fn set_plan_place(&self, place: Option<(usize, usize)>) {
        self.inner.plan_place.set(place);
        self.inner.say_passage();
    }

    /// Write out what is known, if it has changed.
    pub fn save(&self) {
        let library = self.inner.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        let mut known = self.inner.known.borrow_mut();
        if known.dirty {
            if let Err(e) = known.save(&library) {
                eprintln!("omaverse: could not save what is known: {e}");
            }
        }
    }

    /// What is showing, for the window's title.
    pub fn title(&self) -> String {
        self.inner.heading.text().to_string()
    }

    /// Called when something else is showing than was.
    pub fn connect_moved(&self, f: impl Fn() + 'static) {
        *self.inner.on_moved.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_done(&self, f: impl Fn(String) + 'static) {
        *self.inner.on_done.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_back(&self, f: impl Fn() + 'static) {
        *self.inner.on_back.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_fetch(&self, f: impl Fn(Corpus) + 'static) {
        *self.inner.on_fetch.borrow_mut() = Some(Box::new(f));
    }
}

impl Inner {
    fn show_panel(&self, shown: bool) {
        self.panel.set_visible(shown);
        self.nothing.set_visible(!shown);
    }

    /// The line above the text and the button at the foot, when the passage
    /// is one the plan asked for.
    fn say_passage(&self) {
        let passage: Option<String> = self.passage.borrow().clone();
        self.to_plan.set_visible(passage.is_some());
        self.read_it.set_visible(passage.is_some());
        self.eyebrow.set_visible(passage.is_some());
        let Some(passage) = passage else { return };
        let said = passage.replace('-', "–");
        self.read_it.set_label(&format!("Mark {said} read"));
        self.eyebrow.set_text(&match self.plan_place.get() {
            Some((at, of)) => format!("{} · PLAN PASSAGE {at} OF {of}", said.to_uppercase()),
            None => format!("{} · FROM THE PLAN", said.to_uppercase()),
        });
    }

    fn corpus(&self) -> Corpus {
        Corpus::from_key(&self.place.borrow().corpus).unwrap_or(Corpus::GreekNt)
    }

    fn greek(&self) -> bool {
        self.corpus().language() == Language::Greek
    }

    fn go(self: &Rc<Self>, corpus: Corpus, book: &str, chapter: u16) {
        {
            let mut place = self.place.borrow_mut();
            place.corpus = corpus.key().to_string();
            place.book = book.to_string();
            place.chapter = chapter.max(1);
        }
        *self.passage.borrow_mut() = None;
        self.load();
    }

    /// The chapter before or after, into the next book at either end.
    fn turn(self: &Rc<Self>, by: i32) {
        let corpus = self.corpus();
        let (book, chapter) = {
            let place = self.place.borrow();
            (place.book.clone(), place.chapter as i32)
        };
        let chapters = |book: &str| -> i32 {
            self.index.borrow().as_ref().map_or(0, |(_, i)| i.chapters_of(book).len() as i32)
        };
        let to = chapter + by;
        if to >= 1 && to <= chapters(&book) {
            return self.go(corpus, &book, to as u16);
        }
        let books = corpus.books();
        let Some(at) = books.iter().position(|b| *b == book) else { return };
        let next = at as i32 + by;
        if next < 0 || next as usize >= books.len() {
            return;
        }
        let next = books[next as usize];
        self.go(corpus, next, if by < 0 { chapters(next).max(1) as u16 } else { 1 });
    }

    fn keep_place(&self) {
        let library = self.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        let _ = std::fs::create_dir_all(reading::folder(&library));
        if let Ok(text) = toml::to_string(&*self.place.borrow()) {
            let _ = crate::atomic_write(&reading::folder(&library).join("place.toml"), text.as_bytes());
        }
    }

    fn set_size(&self) {
        // One provider per view would pile up; a tag-free way is the view's
        // own font, set through its CSS name.
        let size = self.place.borrow().size;
        let css = gtk::CssProvider::new();
        css.load_from_string(&format!(
            "textview.oma-read {{ font-size: {size}pt; font-family: 'SBL BibLit','SBL Hebrew','SBL Greek',serif; }}"
        ));
        #[allow(deprecated)]
        self.view.style_context().add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    }

    /// Read what the place says and show it.
    fn load(self: &Rc<Self>) {
        let corpus = self.corpus();
        self.set_size();

        // The controls say where we are, without that being taken for a
        // choice.
        self.setting.set(true);
        self.corpus_dd.set_selected(Corpus::all().iter().position(|c| *c == corpus).unwrap_or(0) as u32);
        let books = corpus.books();
        self.book_dd.set_model(Some(&gtk::StringList::new(&books)));
        let book = self.place.borrow().book.clone();
        self.book_dd.set_selected(books.iter().position(|b| *b == book).unwrap_or(0) as u32);
        let rarer = self.place.borrow().rarer_than;
        self.rarer_dd.set_selected(RARER.iter().position(|(n, _)| *n == rarer).unwrap_or(0) as u32);
        self.setting.set(false);

        let missing = corpus.missing();
        if !missing.is_empty() {
            let megabytes: u32 = missing.iter().map(|p| p.megabytes).sum();
            self.missing.set_title(&format!("The {} is not on this machine", corpus.label()));
            self.missing.set_description(Some(&format!(
                "It is fetched once, {megabytes} MB, and kept for reading and for interlinears.{}",
                missing[0].asks()
            )));
            self.pages.set_visible_child_name("missing");
            self.heading.set_text(corpus.label());
            self.eyebrow.set_visible(false);
            self.read_it.set_visible(false);
            self.counts.set_text("");
            self.show_panel(false);
            self.verse_bar.set_visible(false);
            return;
        }
        self.pages.set_visible_child_name("page");

        if self.index.borrow().as_ref().map(|(c, _)| *c) != Some(corpus) {
            match corpus.index() {
                Ok(index) => *self.index.borrow_mut() = Some((corpus, index)),
                Err(e) => {
                    eprintln!("omaverse: could not read the {}: {e}", corpus.label());
                    return;
                }
            }
        }
        let chapters: Vec<u16> =
            self.index.borrow().as_ref().map(|(_, i)| i.chapters_of(&book).to_vec()).unwrap_or_default();
        let chapter = self.place.borrow().chapter.clamp(1, chapters.len().max(1) as u16);
        self.place.borrow_mut().chapter = chapter;

        self.setting.set(true);
        let names: Vec<String> = (1..=chapters.len().max(1)).map(|n| format!("Ch. {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        self.chapter_dd.set_model(Some(&gtk::StringList::new(&names)));
        self.chapter_dd.set_selected(chapter as u32 - 1);
        self.setting.set(false);

        let passage = self.passage.borrow().clone();
        self.say_passage();
        let reference = passage.clone().unwrap_or_else(|| {
            let last = chapters.get(chapter as usize - 1).copied().unwrap_or(200);
            format!("{book} {chapter}:1-{last}")
        });
        self.heading.set_text(&match &passage {
            Some(passage) => passage.clone(),
            None => format!("{book} {chapter}"),
        });
        let words = match corpus.read(&reference) {
            Ok(words) => words,
            Err(why) => {
                eprintln!("omaverse: could not read {reference}: {why}");
                Vec::new()
            }
        };
        // Meeting a word is seeing its form.
        {
            let greek = self.greek();
            let mut known = self.known.borrow_mut();
            for word in &words {
                known.see(&reading::form_key(greek, &word.lemma, &word.parse));
            }
        }
        *self.all.borrow_mut() = words;
        self.verse_at.set(0);
        self.keep_place();
        self.lay_out();
        if let Some(f) = self.on_moved.borrow().as_ref() {
            f();
        }
    }

    /// The verses on hand, in order.
    fn verses(&self) -> Vec<(u16, u16)> {
        let mut out: Vec<(u16, u16)> = Vec::new();
        for word in self.all.borrow().iter() {
            if out.last() != Some(&(word.chapter, word.verse)) {
                out.push((word.chapter, word.verse));
            }
        }
        out
    }

    /// Set the words on the page: all of them, or one verse's.
    fn lay_out(self: &Rc<Self>) {
        let verses = self.verses();
        let by_verse = self.by_verse.get() && !verses.is_empty();
        let at = self.verse_at.get().min(verses.len().saturating_sub(1));
        self.verse_at.set(at);
        self.verse_bar.set_visible(by_verse);
        if by_verse {
            let (chapter, verse) = verses[at];
            self.verse_label.set_text(&format!("{chapter}:{verse}  ·  verse {} of {}", at + 1, verses.len()));
        }

        let greek = self.greek();
        let buffer = self.view.buffer();
        buffer.set_text("");
        self.view.set_direction(if greek { gtk::TextDirection::Ltr } else { gtk::TextDirection::Rtl });
        self.view.set_justification(if greek { gtk::Justification::Left } else { gtk::Justification::Right });
        let mut shown = Vec::new();
        let mut last: Option<(u16, u16)> = None;
        let mut end = buffer.end_iter();
        for word in self.all.borrow().iter() {
            let here = (word.chapter, word.verse);
            if by_verse && here != verses[at] {
                continue;
            }
            if last != Some(here) {
                // The chapter is given where it changes.
                let mark = match last {
                    Some((chapter, _)) if chapter == here.0 => format!("{}", here.1),
                    _ => format!("{}:{}", here.0, here.1),
                };
                buffer.insert_with_tags_by_name(&mut end, &format!("{mark}\u{00a0}"), &["number"]);
                last = Some(here);
            }
            let from = end.offset();
            // The text marks its paragraphs with a pilcrow on the last word.
            let (text, paragraph) = match word.text.strip_suffix('¶') {
                Some(text) => (text.trim_end(), true),
                None => (word.text.as_str(), false),
            };
            buffer.insert(&mut end, text);
            let to = end.offset();
            buffer.insert(&mut end, if paragraph && !by_verse { "\n" } else { " " });
            shown.push(Shown {
                key: reading::form_key(greek, &word.lemma, &word.parse),
                word: word.clone(),
                from,
                to,
            });
        }
        *self.shown.borrow_mut() = shown;
        self.selected.set(None);
        self.show_panel(false);
        self.colour();
    }

    /// Colour every word by how well its form is known.
    fn colour(&self) {
        let buffer = self.view.buffer();
        let (start, end) = buffer.bounds();
        let table = buffer.tag_table();
        for n in 0..5 {
            buffer.remove_tag_by_name(&format!("g{n}"), &start, &end);
            // The theme's colours, as the ladder's swatches wear them.
            if let (Some(tag), Some(chip)) = (table.lookup(&format!("g{n}")), self.chips.get(n)) {
                tag.set_foreground_rgba(Some(&chip.color()));
            }
        }
        let cyan = self.eyebrow.color();
        if let Some(tag) = table.lookup("number") {
            tag.set_foreground_rgba(Some(&cyan));
        }
        if let Some(tag) = table.lookup("chosen") {
            tag.set_background_rgba(Some(&gdk::RGBA::new(cyan.red(), cyan.green(), cyan.blue(), 0.28)));
        }
        let rarer_than = self.place.borrow().rarer_than;
        let known = self.known.borrow();
        let index = self.index.borrow();
        let mut by_grade = [0usize; 6];
        for word in self.shown.borrow().iter() {
            by_grade[known.grade(&word.key).min(5) as usize] += 1;
        }
        let words: usize = by_grade.iter().sum();
        self.counts.set_text(&if words == 0 {
            String::new()
        } else {
            format!(
                "{words} words · unknown or seen {} · recognized {} · effortful {} · recalled {} · confident {}",
                by_grade[0] + by_grade[1],
                by_grade[2],
                by_grade[3],
                by_grade[4],
                by_grade[5]
            )
        });
        for word in self.shown.borrow().iter() {
            let grade = known.grade(&word.key);
            if grade >= 5 {
                continue;
            }
            if rarer_than > 0 {
                let count = index.as_ref().and_then(|(_, i)| i.counts.get(&word.word.lemma)).copied();
                if count.is_some_and(|c| c >= rarer_than) {
                    continue;
                }
            }
            buffer.apply_tag_by_name(
                &format!("g{grade}"),
                &buffer.iter_at_offset(word.from),
                &buffer.iter_at_offset(word.to),
            );
        }
    }

    /// Take a word in hand, or let go of it.
    fn choose(&self, which: Option<usize>, looked: bool) {
        let buffer = self.view.buffer();
        let (start, end) = buffer.bounds();
        buffer.remove_tag_by_name("chosen", &start, &end);
        self.selected.set(which);
        let shown = self.shown.borrow();
        let Some(word) = which.and_then(|at| shown.get(at)) else {
            self.show_panel(false);
            return;
        };
        let (from, to) = (buffer.iter_at_offset(word.from), buffer.iter_at_offset(word.to));
        buffer.apply_tag_by_name("chosen", &from, &to);
        let mut at = from;
        self.view.scroll_to_iter(&mut at, 0.1, false, 0.0, 0.0);

        let count = self.index.borrow().as_ref().and_then(|(_, i)| i.counts.get(&word.word.lemma)).copied();
        let often = match count {
            Some(count) => format!("\n{count}× in the {}", self.corpus().label()),
            None => String::new(),
        };
        self.word.set_text(word.word.text.trim_end_matches('¶').trim_end());
        // The parsing in words where it is one that can be read, and as it
        // comes where it is not.
        let language = self.corpus().language();
        let parsing = crate::parsing::in_words(language, &word.word.parse)
            .unwrap_or_else(|| word.word.parse.clone());
        // The dictionary form is set apart, so that Hebrew does not pull the
        // rest of the line round it.
        self.about.set_text(&format!(
            "\u{200e}Dictionary form \u{2068}{}\u{2069}\n{parsing}{often}",
            word.word.lemma
        ));
        self.gloss.set_text(&word.word.gloss);
        let grade = self.known.borrow().grade(&word.key);
        for (n, button) in self.grades.iter().enumerate() {
            button.set_active(n as u8 == grade);
        }
        self.show_panel(true);
        if looked {
            self.log("look", &word.key, grade);
        }
    }

    /// Grade the word in hand, and go on to the next.
    fn grade(self: &Rc<Self>, grade: u8, onward: bool) {
        let Some(at) = self.selected.get() else { return };
        let Some(key) = self.shown.borrow().get(at).map(|w| w.key.clone()) else { return };
        self.known.borrow_mut().set(&key, grade);
        self.log("grade", &key, grade);
        self.colour();
        let count = self.shown.borrow().len();
        if onward && at + 1 < count {
            self.choose(Some(at + 1), false);
        } else {
            self.choose(Some(at), false);
            if onward {
                self.past_the_end();
            }
        }
    }

    /// The last word on the page has been dealt with: the next verse, if
    /// they are being shown one at a time, and otherwise the end of the
    /// passage, which is asked about.
    fn past_the_end(self: &Rc<Self>) {
        if self.by_verse.get() && self.verse_at.get() + 1 < self.verses().len() {
            self.verse_at.set(self.verse_at.get() + 1);
            self.lay_out();
            if !self.shown.borrow().is_empty() {
                self.choose(Some(0), false);
            }
            return;
        }
        let Some(passage) = self.passage.borrow().clone() else { return };
        let dlg = adw::AlertDialog::new(
            Some(&format!("That is the end of {passage}")),
            Some("Mark it as read and go back to the plan?"),
        );
        dlg.add_response("stay", "Keep reading");
        dlg.add_response("done", "Reading done");
        dlg.set_response_appearance("done", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("done"));
        dlg.set_close_response("stay");
        let me = self.clone();
        dlg.connect_response(None, move |_, response| {
            if response == "done" {
                me.finish();
            }
        });
        dlg.present(Some(&self.view));
    }

    /// The passage from the plan has been read through.
    fn finish(&self) {
        let Some(passage) = self.passage.borrow().clone() else { return };
        if let Some(f) = self.on_done.borrow().as_ref() {
            f(passage);
        }
    }

    /// Grade every word of the verse the word in hand is in.
    fn grade_verse(&self, grade: u8) {
        let Some(at) = self.selected.get() else { return };
        let keys: Vec<String> = {
            let shown = self.shown.borrow();
            let Some(here) = shown.get(at).map(|w| (w.word.chapter, w.word.verse)) else { return };
            shown
                .iter()
                .filter(|w| (w.word.chapter, w.word.verse) == here)
                .map(|w| w.key.clone())
                .collect()
        };
        for key in &keys {
            self.known.borrow_mut().set(key, grade);
            self.log("grade", key, grade);
        }
        self.colour();
        self.choose(Some(at), false);
    }

    /// Keep a line of what was done, for whatever is made of it later: when,
    /// whether a word was looked up or graded, which form, and its grade.
    fn log(&self, what: &str, key: &str, grade: u8) {
        use std::io::Write;
        let library = self.library.borrow().clone();
        if library.as_os_str().is_empty() {
            return;
        }
        let when = glib::DateTime::now_local()
            .ok()
            .and_then(|now| now.format("%Y-%m-%dT%H:%M:%S").ok())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let _ = std::fs::create_dir_all(reading::folder(&library));
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(reading::folder(&library).join("events.tsv"))
        {
            let _ = writeln!(file, "{when}\t{what}\t{grade}\t{key}");
        }
    }
}
