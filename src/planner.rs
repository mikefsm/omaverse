//! The reading plan on the screen: making one, and the sitting that is next.
//!
//! Making a plan is choosing a text, putting its books in an order, and
//! saying how long a passage should be. That writes a list of passages, one
//! to a line, and the list is the plan: it can be changed by hand before the
//! plan is begun and at any time after.
//!
//! Once there is a plan, the screen is the next sitting: the passages to
//! read again, then the new ones, and a button for when they are done.

use crate::reading::{self, Plan};
use crate::reference::Reference;
use crate::source::{self, Corpus};
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::ActionRowExt;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// How far along the plan is, as a line and as a fraction, and the next
/// sitting's passages with whether each has been read.
pub type Summary = (String, f64, Vec<(String, bool)>);

type OnOpen = RefCell<Option<Box<dyn Fn(Corpus, String)>>>;
type OnFetch = RefCell<Option<Box<dyn Fn(Corpus)>>>;

/// The paces offered: sittings in a week, and how each is said.
const WEEKS: [(u8, &str); 5] = [
    (7, "Every day"),
    (6, "Six days a week"),
    (5, "Five days a week"),
    (3, "Three days a week"),
    (0, "Self-paced"),
];

pub struct Planner {
    pub root: gtk::Stack,
    inner: Rc<Inner>,
}

struct Inner {
    library: RefCell<PathBuf>,
    plan: RefCell<Option<Plan>>,
    /// The books of the text being planned, in the order chosen, and whether
    /// each is to be read.
    order: RefCell<Vec<(String, bool)>>,
    /// Whether the list being edited is a plan under way and not a new one.
    editing: Cell<bool>,
    setting: Cell<bool>,

    pages: gtk::Stack,
    // Making a plan.
    corpus_dd: gtk::DropDown,
    books: gtk::ListBox,
    easier: gtk::Button,
    size: gtk::SpinButton,
    per_day: gtk::SpinButton,
    week_dd: gtk::DropDown,
    start_at: gtk::Entry,
    list: gtk::TextView,
    summary: gtk::Label,
    problem: gtk::Label,
    settings: gtk::Box,
    begin: gtk::Button,
    cancel: gtk::Button,
    build_title: gtk::Label,
    missing: adw::StatusPage,
    // The sitting.
    title: gtk::Label,
    progress: gtk::ProgressBar,
    progress_label: gtk::Label,
    sitting: gtk::ListBox,
    note: gtk::Label,
    sitting_title: gtk::Label,
    undo: gtk::Button,
    now_per_day: gtk::SpinButton,
    now_week: gtk::DropDown,
    on_open: OnOpen,
    on_fetch: OnFetch,
}

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("heading");
    label.set_halign(gtk::Align::Start);
    label.set_margin_top(10);
    label
}

fn today() -> String {
    glib::DateTime::now_local()
        .ok()
        .and_then(|now| now.format("%Y-%m-%d").ok())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

impl Planner {
    pub fn new() -> Planner {
        // ---- making a plan -------------------------------------------------
        let labels: Vec<&str> = Corpus::all().iter().map(|c| c.label()).collect();
        let corpus_dd = gtk::DropDown::from_strings(&labels);
        let books = gtk::ListBox::new();
        books.set_selection_mode(gtk::SelectionMode::None);
        books.add_css_class("boxed-list");
        let books_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .min_content_height(160)
            .child(&books)
            .build();
        let bible = gtk::Button::with_label("Bible order");
        let easier = gtk::Button::with_label("Easier Greek first");
        easier.set_tooltip_text(Some("John's writings first, Hebrews last: a place to begin, yours to rearrange"));
        let every = gtk::Button::with_label("All");
        let none = gtk::Button::with_label("None");
        let orders = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        orders.append(&bible);
        orders.append(&easier);
        orders.append(&every);
        orders.append(&none);

        let size = gtk::SpinButton::with_range(1.0, 60.0, 1.0);
        size.set_value(10.0);
        let per_day = gtk::SpinButton::with_range(1.0, 12.0, 1.0);
        let weeks: Vec<&str> = WEEKS.iter().map(|(_, label)| *label).collect();
        let week_dd = gtk::DropDown::from_strings(&weeks);
        let start_at = gtk::Entry::new();
        start_at.set_width_chars(26);
        start_at.set_placeholder_text(Some("the beginning, or as Mark 4:1"));

        let row = |label: &str, widget: &gtk::Widget| {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let name = gtk::Label::new(Some(label));
            name.set_halign(gtk::Align::Start);
            name.set_hexpand(true);
            line.append(&name);
            line.append(widget);
            line
        };
        let settings = gtk::Box::new(gtk::Orientation::Vertical, 6);
        settings.set_width_request(330);
        settings.append(&heading("Text"));
        settings.append(&corpus_dd);
        settings.append(&heading("Books, in the order to read them"));
        settings.append(&orders);
        settings.append(&books_scroll);
        settings.append(&heading("Passages"));
        settings.append(&row("Verses in a passage, about", size.upcast_ref()));
        settings.append(&row("Start at", start_at.upcast_ref()));

        let list = gtk::TextView::builder().monospace(true).left_margin(10).top_margin(8).bottom_margin(8).build();
        let list_scroll = gtk::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&list).build();
        list_scroll.add_css_class("card");
        let summary = gtk::Label::new(None);
        summary.set_halign(gtk::Align::Start);
        summary.add_css_class("dim-label");
        let problem = gtk::Label::new(None);
        problem.set_halign(gtk::Align::Start);
        problem.set_wrap(true);
        problem.set_xalign(0.0);
        problem.add_css_class("error");
        problem.set_visible(false);
        let begin = gtk::Button::with_label("Begin the plan");
        begin.add_css_class("suggested-action");
        let cancel = gtk::Button::with_label("Cancel");
        let ends = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        ends.set_halign(gtk::Align::End);
        ends.append(&cancel);
        ends.append(&begin);
        let schedule = gtk::Box::new(gtk::Orientation::Vertical, 6);
        schedule.append(&heading("The schedule — one passage to a line, yours to edit"));
        schedule.append(&list_scroll);
        schedule.append(&heading("Pace"));
        schedule.append(&row("New passages a day", per_day.upcast_ref()));
        schedule.append(&row("How often", week_dd.upcast_ref()));
        schedule.append(&summary);
        schedule.append(&problem);
        schedule.append(&ends);

        let columns = gtk::Box::new(gtk::Orientation::Horizontal, 24);
        columns.append(&settings);
        columns.append(&schedule);
        let build_title = gtk::Label::new(Some("A reading plan"));
        build_title.add_css_class("title-1");
        build_title.set_halign(gtk::Align::Start);
        let build = gtk::Box::new(gtk::Orientation::Vertical, 6);
        build.set_margin_top(18);
        build.set_margin_bottom(18);
        build.set_margin_start(24);
        build.set_margin_end(24);
        build.append(&build_title);
        build.append(&columns);

        let missing = adw::StatusPage::builder().icon_name("folder-download-symbolic").build();
        let fetch = gtk::Button::with_label("Fetch the text");
        fetch.add_css_class("suggested-action");
        fetch.add_css_class("pill");
        fetch.set_halign(gtk::Align::Center);
        let other = gtk::Button::with_label("Plan another text");
        other.set_halign(gtk::Align::Center);
        let missing_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        missing_box.append(&fetch);
        missing_box.append(&other);
        missing.set_child(Some(&missing_box));

        // ---- the sitting ---------------------------------------------------
        let title = gtk::Label::new(None);
        title.add_css_class("title-1");
        title.set_halign(gtk::Align::Start);
        let progress = gtk::ProgressBar::new();
        let progress_label = gtk::Label::new(None);
        progress_label.set_halign(gtk::Align::Start);
        progress_label.add_css_class("dim-label");
        let sitting = gtk::ListBox::new();
        sitting.set_selection_mode(gtk::SelectionMode::None);
        sitting.add_css_class("boxed-list");
        let note = gtk::Label::new(None);
        note.set_halign(gtk::Align::Start);
        note.set_wrap(true);
        note.set_xalign(0.0);
        note.add_css_class("dim-label");
        let undo = gtk::Button::with_label("Take back the last day's reading");
        let done = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        done.set_margin_top(6);
        done.append(&undo);

        let now_per_day = gtk::SpinButton::with_range(1.0, 12.0, 1.0);
        let now_week = gtk::DropDown::from_strings(&weeks);
        let move_to = gtk::Entry::new();
        move_to.set_width_chars(22);
        move_to.set_placeholder_text(Some("a passage, as Mark 4:1"));
        move_to.set_tooltip_text(Some("Move your place to the reading this passage is in, and press Enter"));
        let edit = gtk::Button::with_label("Edit the schedule…");
        let anew = gtk::Button::with_label("Make a new plan…");
        let changes = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        changes.set_margin_top(6);
        changes.append(&edit);
        changes.append(&anew);

        let now = gtk::Box::new(gtk::Orientation::Vertical, 6);
        now.append(&title);
        now.append(&progress);
        now.append(&progress_label);
        let sitting_title = heading("Today");
        now.append(&sitting_title);
        now.append(&sitting);
        now.append(&note);
        now.append(&done);
        now.append(&heading("Pace"));
        now.append(&row("New passages a day", now_per_day.upcast_ref()));
        now.append(&row("How often", now_week.upcast_ref()));
        now.append(&heading("The plan"));
        now.append(&row("Move my place to", move_to.upcast_ref()));
        now.append(&changes);
        let clamp = adw::Clamp::builder().maximum_size(640).child(&now).build();
        clamp.set_margin_top(18);
        clamp.set_margin_bottom(24);
        clamp.set_margin_start(18);
        clamp.set_margin_end(18);
        let now_scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build();

        let pages = gtk::Stack::new();
        pages.add_named(&build, Some("build"));
        pages.add_named(&missing, Some("missing"));
        pages.add_named(&now_scroll, Some("now"));

        let inner = Rc::new(Inner {
            library: RefCell::new(PathBuf::new()),
            plan: RefCell::new(None),
            order: RefCell::new(Vec::new()),
            editing: Cell::new(false),
            setting: Cell::new(false),
            pages: pages.clone(),
            corpus_dd: corpus_dd.clone(),
            books,
            easier: easier.clone(),
            size: size.clone(),
            per_day: per_day.clone(),
            week_dd: week_dd.clone(),
            start_at,
            list,
            summary,
            problem,
            settings,
            begin: begin.clone(),
            cancel: cancel.clone(),
            build_title,
            missing,
            title,
            progress,
            progress_label,
            sitting,
            note,
            sitting_title: sitting_title.clone(),
            undo: undo.clone(),
            now_per_day: now_per_day.clone(),
            now_week: now_week.clone(),
            on_open: RefCell::new(None),
            on_fetch: RefCell::new(None),
        });

        // ---- wiring --------------------------------------------------------
        {
            let me = inner.clone();
            corpus_dd.connect_selected_notify(move |_| {
                if !me.setting.get() {
                    me.take_corpus();
                }
            });
        }
        {
            let me = inner.clone();
            bible.connect_clicked(move |_| {
                let chosen: Vec<(String, bool)> = me.order.borrow().clone();
                let order = me
                    .corpus()
                    .books()
                    .iter()
                    .map(|b| (b.to_string(), chosen.iter().any(|(name, on)| name == b && *on)))
                    .collect();
                *me.order.borrow_mut() = order;
                me.fill_books();
                me.write_list();
            });
        }
        {
            let me = inner.clone();
            easier.connect_clicked(move |_| {
                let chosen: Vec<(String, bool)> = me.order.borrow().clone();
                let order = reading::EASIER_FIRST
                    .iter()
                    .map(|b| (b.to_string(), chosen.iter().any(|(name, on)| name == b && *on)))
                    .collect();
                *me.order.borrow_mut() = order;
                me.fill_books();
                me.write_list();
            });
        }
        for (button, on) in [(&every, true), (&none, false)] {
            let me = inner.clone();
            button.connect_clicked(move |_| {
                for book in me.order.borrow_mut().iter_mut() {
                    book.1 = on;
                }
                me.fill_books();
                me.write_list();
            });
        }
        {
            let me = inner.clone();
            size.connect_value_changed(move |_| {
                if !me.setting.get() {
                    me.write_list();
                }
            });
        }
        {
            let me = inner.clone();
            per_day.connect_value_changed(move |_| me.sum_up());
        }
        {
            let me = inner.clone();
            week_dd.connect_selected_notify(move |_| me.sum_up());
        }
        {
            let me = inner.clone();
            inner.list.buffer().connect_changed(move |_| me.sum_up());
        }
        {
            let me = inner.clone();
            begin.connect_clicked(move |_| me.begin());
        }
        {
            let me = inner.clone();
            cancel.connect_clicked(move |_| me.show());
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
            let me = inner.clone();
            other.connect_clicked(move |_| me.pages.set_visible_child_name("build"));
        }
        {
            let me = inner.clone();
            undo.connect_clicked(move |_| {
                if let Some(plan) = me.plan.borrow_mut().as_mut() {
                    plan.undo();
                }
                me.keep();
                me.show();
            });
        }
        {
            let me = inner.clone();
            now_per_day.connect_value_changed(move |spin| {
                if me.setting.get() {
                    return;
                }
                if let Some(plan) = me.plan.borrow_mut().as_mut() {
                    plan.per_day = spin.value() as u8;
                }
                me.keep();
                me.show();
            });
        }
        {
            let me = inner.clone();
            now_week.connect_selected_notify(move |dd| {
                if me.setting.get() {
                    return;
                }
                if let Some(plan) = me.plan.borrow_mut().as_mut() {
                    plan.days_per_week = WEEKS[(dd.selected() as usize).min(WEEKS.len() - 1)].0;
                }
                me.keep();
                me.show();
            });
        }
        {
            let me = inner.clone();
            move_to.connect_activate(move |entry| {
                let wanted = entry.text().to_string();
                let found = me.plan.borrow().as_ref().and_then(|p| reading::find_place(&p.readings, &wanted));
                match found {
                    Some(at) => {
                        if let Some(plan) = me.plan.borrow_mut().as_mut() {
                            plan.place = at;
                        }
                        entry.set_text("");
                        entry.remove_css_class("error");
                        me.keep();
                        me.show();
                    }
                    None => entry.add_css_class("error"),
                }
            });
        }
        {
            let me = inner.clone();
            edit.connect_clicked(move |_| me.edit_list());
        }
        {
            let me = inner.clone();
            anew.connect_clicked(move |_| me.build(true));
        }

        Planner { root: pages, inner }
    }

    pub fn set_library(&self, library: &Path) {
        *self.inner.library.borrow_mut() = library.to_path_buf();
        *self.inner.plan.borrow_mut() = Plan::load(library);
    }

    /// Show the sitting that is next, or the making of a plan if there is
    /// none.
    pub fn show(&self) {
        self.inner.show();
    }

    /// The text the plan is of, if there is a plan.
    pub fn corpus(&self) -> Option<Corpus> {
        self.inner.plan.borrow().as_ref().and_then(|p| Corpus::from_key(&p.corpus))
    }

    /// A passage of the sitting has been read through.
    pub fn mark_read(&self, reading: &str) {
        if let Some(plan) = self.inner.plan.borrow_mut().as_mut() {
            plan.mark_read(reading, &today());
            // Yesterday's read again and today's read: the day is done, and
            // the place moves on without being told to.
            if plan.all_read() {
                plan.finish(&today());
            }
        }
        self.inner.keep();
    }

    /// What the plan has to say for itself in a line or two, for the home
    /// page: how far along it is, and what the next sitting holds.
    pub fn summary(&self) -> Option<Summary> {
        let plan = self.inner.plan.borrow();
        let plan = plan.as_ref()?;
        let corpus = Corpus::from_key(&plan.corpus).unwrap_or(Corpus::GreekNt);
        let (at, of) = (plan.place.min(plan.readings.len()), plan.readings.len());
        let today = plan.today();
        let next = today.review.iter().chain(&today.new).map(|r| (r.clone(), plan.done.contains(r))).collect();
        Some((
            format!("{}  ·  {at} of {of} passages read", corpus.label()),
            if of == 0 { 0.0 } else { at as f64 / of as f64 },
            next,
        ))
    }

    /// What has been read and when, for the home page: the verses of each
    /// day, how many days running the reading has been done, the longest
    /// such run, and whether today's is done.
    pub fn record(&self) -> Option<(std::collections::HashMap<String, u32>, u32, u32, bool)> {
        let plan = self.inner.plan.borrow();
        let plan = plan.as_ref()?;
        let today = today();
        Some((plan.verses_by_day(), plan.streak(&today), plan.longest_streak(), plan.read_on(&today)))
    }

    /// The text that was wanted has been fetched.
    pub fn refresh(&self) {
        if self.inner.pages.visible_child_name().as_deref() == Some("missing") {
            self.inner.take_corpus();
        }
    }

    pub fn connect_open(&self, f: impl Fn(Corpus, String) + 'static) {
        *self.inner.on_open.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_fetch(&self, f: impl Fn(Corpus) + 'static) {
        *self.inner.on_fetch.borrow_mut() = Some(Box::new(f));
    }
}

impl Inner {
    /// The text being planned.
    fn corpus(&self) -> Corpus {
        Corpus::all()[(self.corpus_dd.selected() as usize).min(2)]
    }

    fn keep(&self) {
        let library = self.library.borrow().clone();
        if let Some(plan) = self.plan.borrow().as_ref() {
            if let Err(e) = plan.save(&library) {
                eprintln!("omaverse: could not save the plan: {e}");
            }
        }
    }

    fn show(self: &Rc<Self>) {
        if self.plan.borrow().is_none() {
            return self.build(false);
        }
        self.pages.set_visible_child_name("now");
        let plan = self.plan.borrow().clone().expect("just looked");
        let corpus = Corpus::from_key(&plan.corpus).unwrap_or(Corpus::GreekNt);
        self.title.set_text(&format!("Reading the {}", corpus.label()));
        let (at, of) = (plan.place.min(plan.readings.len()), plan.readings.len());
        self.progress.set_fraction(if of == 0 { 0.0 } else { at as f64 / of as f64 });
        let left = match plan.weeks_left() {
            _ if plan.finished() => "all of it read".to_string(),
            Some(weeks) if weeks > 104 => format!("about {:.1} years left at this pace", weeks as f64 / 52.0),
            Some(weeks) => format!("about {weeks} weeks left at this pace"),
            None => "at your own pace".to_string(),
        };
        self.progress_label.set_text(&format!("{at} of {of} passages read  ·  {left}"));

        self.setting.set(true);
        self.now_per_day.set_value(plan.per_day as f64);
        self.now_week.set_selected(WEEKS.iter().position(|(n, _)| *n == plan.days_per_week).unwrap_or(0) as u32);
        self.setting.set(false);

        while let Some(row) = self.sitting.row_at_index(0) {
            self.sitting.remove(&row);
        }
        let sitting = plan.today();
        // With today's reading done, what is listed is tomorrow's.
        let ahead = plan.read_on(&today()) && !plan.finished();
        self.sitting_title.set_text(if ahead { "Tomorrow" } else { "Today" });
        let again = sitting.review.iter().map(|r| (r, true));
        for (reading, review) in again.chain(sitting.new.iter().map(|r| (r, false))) {
            let row = adw::ActionRow::builder().title(reading.as_str()).activatable(true).build();
            row.set_subtitle(match (review, ahead) {
                (true, false) => "Yesterday's passage — read it again",
                (false, false) => "Today's passage",
                (true, true) => "Today's passage — to be read again tomorrow",
                (false, true) => "Tomorrow's passage",
            });
            if plan.done.contains(reading) {
                row.add_prefix(&gtk::Image::from_icon_name("object-select-symbolic"));
            }
            row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
            let me = self.clone();
            let (reading, corpus) = (reading.clone(), corpus);
            row.connect_activated(move |_| {
                if let Some(f) = me.on_open.borrow().as_ref() {
                    f(corpus, reading.clone());
                }
            });
            self.sitting.append(&row);
        }
        self.sitting.set_visible(!sitting.review.is_empty() || !sitting.new.is_empty());
        self.undo.set_sensitive(!plan.sittings.is_empty());
        self.note.set_text(&match (plan.finished(), plan.read_on(&today())) {
            (true, _) => "Every passage of the plan has been read. What is listed is the last of the reviewing.".to_string(),
            (false, true) => "Today's reading is done. This is tomorrow's, if you want to read ahead.".to_string(),
            (false, false) if sitting.review.is_empty() => "Read today's passage. Tomorrow begins with reading it again.".to_string(),
            (false, false) => "First read yesterday's passage again, then read today's. The day is done when both are read.".to_string(),
        });
    }

    // ---- making a plan -----------------------------------------------------

    /// Set out the making of a plan. With one under way it can be cancelled.
    fn build(self: &Rc<Self>, replacing: bool) {
        self.editing.set(false);
        self.settings.set_visible(true);
        self.cancel.set_visible(replacing);
        self.begin.set_label("Begin the plan");
        self.build_title.set_text(if replacing { "A new reading plan" } else { "A reading plan" });
        self.setting.set(true);
        self.per_day.set_value(1.0);
        self.week_dd.set_selected(0);
        self.setting.set(false);
        self.take_corpus();
    }

    /// The text has been chosen: set out its books, or ask for it.
    fn take_corpus(self: &Rc<Self>) {
        let corpus = self.corpus();
        let missing = corpus.missing();
        if !missing.is_empty() {
            let megabytes: u32 = missing.iter().map(|p| p.megabytes).sum();
            self.missing.set_title(&format!("The {} is not on this machine", corpus.label()));
            self.missing.set_description(Some(&format!(
                "A plan is cut from the text itself. It is fetched once, {megabytes} MB.{}",
                missing[0].asks()
            )));
            self.pages.set_visible_child_name("missing");
            return;
        }
        self.pages.set_visible_child_name("build");
        self.easier.set_visible(corpus == Corpus::GreekNt);
        let order: Vec<(String, bool)> = match corpus {
            Corpus::GreekNt => reading::EASIER_FIRST.iter().map(|b| (b.to_string(), true)).collect(),
            _ => corpus.books().iter().map(|b| (b.to_string(), true)).collect(),
        };
        *self.order.borrow_mut() = order;
        self.fill_books();
        self.write_list();
    }

    fn fill_books(self: &Rc<Self>) {
        while let Some(row) = self.books.row_at_index(0) {
            self.books.remove(&row);
        }
        let order = self.order.borrow().clone();
        for (at, (book, on)) in order.iter().enumerate() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            line.set_margin_start(8);
            line.set_margin_end(4);
            let check = gtk::CheckButton::with_label(book);
            check.set_active(*on);
            check.set_hexpand(true);
            check.set_tooltip_text(Some("Leave a book out if it has been read already"));
            let up = gtk::Button::from_icon_name("go-up-symbolic");
            let down = gtk::Button::from_icon_name("go-down-symbolic");
            up.add_css_class("flat");
            down.add_css_class("flat");
            up.set_sensitive(at > 0);
            down.set_sensitive(at + 1 < order.len());
            line.append(&check);
            line.append(&up);
            line.append(&down);
            {
                let me = self.clone();
                check.connect_toggled(move |c| {
                    if let Some(book) = me.order.borrow_mut().get_mut(at) {
                        book.1 = c.is_active();
                    }
                    me.write_list();
                });
            }
            for (button, to) in [(&up, at.wrapping_sub(1)), (&down, at + 1)] {
                let me = self.clone();
                button.connect_clicked(move |_| {
                    if to < me.order.borrow().len() {
                        me.order.borrow_mut().swap(at, to);
                        // Rebuilding the rows from inside one of their own
                        // handlers pulls the button out from under the click.
                        let me = me.clone();
                        glib::idle_add_local_once(move || {
                            me.fill_books();
                            me.write_list();
                        });
                    }
                });
            }
            self.books.append(&line);
        }
    }

    /// Cut the chosen books into passages and write them out as the list.
    fn write_list(&self) {
        let corpus = self.corpus();
        let index = match corpus.index() {
            Ok(index) => index,
            Err(e) => {
                eprintln!("omaverse: could not read the {}: {e}", corpus.label());
                return;
            }
        };
        let size = self.size.value() as u16;
        let mut readings = Vec::new();
        for (book, on) in self.order.borrow().iter() {
            if *on {
                readings.extend(reading::cut(book, index.chapters_of(book), size));
            }
        }
        self.list.buffer().set_text(&readings.join("\n"));
    }

    /// The list as it stands, and the lines of it that cannot be read.
    fn listed(&self) -> (Vec<String>, Vec<String>) {
        let buffer = self.list.buffer();
        let (start, end) = buffer.bounds();
        let text = buffer.text(&start, &end, false).to_string();
        let language = self.list_corpus().language();
        let (mut good, mut bad) = (Vec::new(), Vec::new());
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let known = Reference::parse(line).is_some_and(|r| r.book.is_some())
                && source::lookup(line, language).is_ok();
            if known {
                good.push(line.to_string());
            } else {
                bad.push(line.to_string());
            }
        }
        (good, bad)
    }

    /// The text the list on the screen is of.
    fn list_corpus(&self) -> Corpus {
        if self.editing.get() {
            if let Some(corpus) = self.plan.borrow().as_ref().and_then(|p| Corpus::from_key(&p.corpus)) {
                return corpus;
            }
        }
        self.corpus()
    }

    /// Say how long the list is and how long it would take.
    fn sum_up(&self) {
        let (good, bad) = self.listed();
        let per_day = self.per_day.value() as usize;
        let week = WEEKS[(self.week_dd.selected() as usize).min(WEEKS.len() - 1)].0 as usize;
        let long = match week {
            0 => "at your own pace".to_string(),
            week => {
                let weeks = good.len().div_ceil(per_day.max(1) * week);
                if weeks > 104 {
                    format!("about {:.1} years", weeks as f64 / 52.0)
                } else {
                    format!("about {weeks} weeks")
                }
            }
        };
        self.summary.set_text(&format!("{} passages  ·  {long}", good.len()));
        self.problem.set_visible(!bad.is_empty());
        if !bad.is_empty() {
            let shown: Vec<&str> = bad.iter().take(3).map(String::as_str).collect();
            self.problem.set_text(&format!(
                "{} not understood as {}: {}{}",
                bad.len(),
                if bad.len() == 1 { "a passage" } else { "passages" },
                shown.join(" · "),
                if bad.len() > 3 { " …" } else { "" }
            ));
        }
        self.begin.set_sensitive(bad.is_empty() && !good.is_empty());
    }

    /// Begin the plan the screen describes, or keep the list that was edited.
    fn begin(self: &Rc<Self>) {
        let (readings, bad) = self.listed();
        if !bad.is_empty() || readings.is_empty() {
            return;
        }
        let library = self.library.borrow().clone();
        if self.editing.get() {
            if let Some(plan) = self.plan.borrow_mut().as_mut() {
                // The place stays on the passage it was on, where the list
                // still has it.
                let next = plan.readings.get(plan.place).cloned();
                plan.place = next
                    .and_then(|next| readings.iter().position(|r| *r == next))
                    .unwrap_or(plan.place.min(readings.len()));
                plan.readings = readings;
                plan.per_day = self.per_day.value() as u8;
                plan.days_per_week = WEEKS[(self.week_dd.selected() as usize).min(WEEKS.len() - 1)].0;
            }
        } else {
            // A plan that is replaced is set aside, not thrown away.
            if self.plan.borrow().is_some() {
                let aside = reading::folder(&library).join(format!("plan before {}.toml", today()));
                let _ = std::fs::rename(Plan::file(&library), aside);
            }
            let wanted = self.start_at.text().to_string();
            let place = match wanted.trim() {
                "" => 0,
                wanted => match reading::find_place(&readings, wanted) {
                    Some(at) => at,
                    None => {
                        self.problem.set_text(&format!("“{wanted}” is not in the schedule to start at"));
                        self.problem.set_visible(true);
                        return;
                    }
                },
            };
            *self.plan.borrow_mut() = Some(Plan {
                corpus: self.corpus().key().to_string(),
                per_day: self.per_day.value() as u8,
                days_per_week: WEEKS[(self.week_dd.selected() as usize).min(WEEKS.len() - 1)].0,
                place,
                readings,
                sittings: Vec::new(),
                done: Vec::new(),
                log: Vec::new(),
            });
            self.start_at.set_text("");
        }
        self.keep();
        self.show();
    }

    /// Change the list of a plan under way.
    fn edit_list(self: &Rc<Self>) {
        let Some(plan) = self.plan.borrow().clone() else { return };
        self.editing.set(true);
        self.settings.set_visible(false);
        self.cancel.set_visible(true);
        self.begin.set_label("Keep this schedule");
        self.build_title.set_text("The schedule");
        self.setting.set(true);
        self.per_day.set_value(plan.per_day as f64);
        self.week_dd.set_selected(WEEKS.iter().position(|(n, _)| *n == plan.days_per_week).unwrap_or(0) as u32);
        self.setting.set(false);
        self.list.buffer().set_text(&plan.readings.join("\n"));
        self.pages.set_visible_child_name("build");
    }
}
