//! The page the program opens on: what there is to do today.
//!
//! A few things are worth saying before anything is opened. What each
//! reading plan has next, the original-language one and the English one, and
//! how many days running each has been kept; which sermons are coming and
//! how far along they are; what was being worked on, so that it can be taken
//! up again; and the year's reading, a square to a day.
//!
//! The page holds nothing of its own. It is filled each time it is shown from
//! what the plans and the Library say then. Its colours are the theme's, by
//! name, and none is written here but as what a name falls back to.

use gtk4 as gtk;
use gtk4::gio;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::BreakpointBinExt;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

/// What can be asked for from the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Open(PathBuf),
    /// A passage of the original-language plan's next sitting.
    Reading(String),
    /// The original-language plan itself.
    Plan,
    /// The day's reading of a track of the English plan, by its place.
    English(usize),
    /// The Bible in English, where it was left.
    Bible,
    /// To choose an English plan.
    EnglishPlan,
    Sermons,
    Search,
}

/// One thing to read in a sitting or a day.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub what: String,
    /// What kind of reading it is: `review`, or the name of its track.
    pub caption: String,
    pub read: bool,
    pub ask: Ask,
}

/// Where the original-language plan stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    /// The language, as a word: `Greek`.
    pub language: String,
    /// The text: `Greek New Testament`.
    pub text: String,
    /// How many passages have been read, of how many.
    pub at: usize,
    pub of: usize,
    pub next: Vec<Tile>,
    /// The verses read on each day, the day written `2026-12-20`.
    pub verses: HashMap<String, u32>,
    /// The days a sitting was finished on.
    pub days: Vec<String>,
    pub streak: u32,
    pub longest: u32,
    pub done_today: bool,
}

/// Where the English plan stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct English {
    pub name: String,
    /// The translation, for short: `BSB`.
    pub version: String,
    /// How many days have been read, and how many there are if it ends.
    pub day: usize,
    pub length: Option<usize>,
    pub next: Vec<Tile>,
    /// The chapters read on each day.
    pub chapters: HashMap<String, u32>,
    pub days: Vec<String>,
    pub streak: u32,
    pub longest: u32,
    pub done_today: bool,
}

/// A sermon that is to be preached.
#[derive(Debug, Clone, PartialEq)]
pub struct Coming {
    /// The day, as `2026-12-20`.
    pub date: String,
    pub what: String,
    /// Where, and in what series, as far as either is known.
    pub detail: String,
    pub open: PathBuf,
    /// How many words have been written, and how many it is to come to.
    pub words: usize,
    pub goal: Option<u32>,
}

/// A document that was worked on lately.
#[derive(Debug, Clone, PartialEq)]
pub struct Recent {
    /// The passage it is of, or its own title.
    pub title: String,
    /// What kind of document it is: `Sermon`, `Notes`.
    pub kind: String,
    /// When it was last changed, in seconds.
    pub edited: Option<i64>,
    pub sermon: bool,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub reading: Option<Reading>,
    pub english: Option<English>,
    pub coming: Vec<Coming>,
    pub recent: Vec<Recent>,
}

type OnAsk = Rc<RefCell<Option<Box<dyn Fn(Ask)>>>>;

pub struct Home {
    pub root: adw::BreakpointBin,
    title: gtk::Label,
    sub: gtk::Label,
    /// The parts of the page, each emptied and filled again.
    hero: gtk::Box,
    streaks: gtk::Box,
    streak_rows: gtk::Box,
    comes: gtk::Box,
    carry: gtk::Box,
    year: gtk::Box,
    on_ask: OnAsk,
}

/// How far off a day is, counted in days from another. Both are written
/// `2026-12-20`.
pub fn days_between(from: &str, to: &str) -> Option<i64> {
    let stamp = |day: &str| -> Option<i64> {
        let mut parts = day.split('-').map(|p| p.parse::<i32>().ok());
        let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
        glib::DateTime::from_utc(year, month, day, 12, 0, 0.0).ok().map(|d| d.to_unix())
    };
    Some((stamp(to)? - stamp(from)?) / 86_400)
}

/// A day said as it would be in passing: today, tomorrow, in five days, and
/// further off by its date.
pub fn say_day(today: &str, day: &str) -> String {
    let dated = || -> Option<String> {
        let mut parts = day.split('-').map(|p| p.parse::<i32>().ok());
        let (year, month, date) = (parts.next()??, parts.next()??, parts.next()??);
        let when = glib::DateTime::from_utc(year, month, date, 12, 0, 0.0).ok()?;
        when.format("%A %-e %B").ok().map(|s| s.to_string())
    };
    let dated = dated().unwrap_or_else(|| day.to_string());
    match days_between(today, day) {
        Some(0) => format!("Today  ·  {dated}"),
        Some(1) => format!("Tomorrow  ·  {dated}"),
        Some(n) if (2..=13).contains(&n) => format!("In {n} days  ·  {dated}"),
        Some(n) if n > 13 => format!("In {} weeks  ·  {dated}", n / 7),
        _ => dated,
    }
}

/// A day as it stands on a sermon that is near: `In 2 days · Thu 24 Dec`.
pub fn near_day(today: &str, day: &str) -> String {
    let dated = short_day(day).map(|(week, date)| format!("{week} {date}")).unwrap_or_else(|| day.to_string());
    match days_between(today, day) {
        Some(0) => format!("Today · {dated}"),
        Some(1) => format!("Tomorrow · {dated}"),
        Some(n) if n > 1 => format!("In {n} days · {dated}"),
        _ => dated,
    }
}

/// A day in two short pieces: `Thu` and `24 Dec`.
fn short_day(day: &str) -> Option<(String, String)> {
    let mut parts = day.split('-').map(|p| p.parse::<i32>().ok());
    let (year, month, date) = (parts.next()??, parts.next()??, parts.next()??);
    let when = glib::DateTime::from_utc(year, month, date, 12, 0, 0.0).ok()?;
    Some((when.format("%a").ok()?.to_string(), when.format("%-e %b").ok()?.to_string()))
}

/// How a thing to read stands among the others of its sitting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Read,
    /// The first that has not been read.
    Next,
    ToRead,
}

fn states(read: &[bool]) -> Vec<State> {
    let next = read.iter().position(|r| !r);
    read.iter()
        .enumerate()
        .map(|(i, r)| match (r, Some(i) == next) {
            (true, _) => State::Read,
            (false, true) => State::Next,
            (false, false) => State::ToRead,
        })
        .collect()
}

/// How long ago something was changed, as it would be said: by the minute
/// and the hour on the day itself, then yesterday, then the day of the week,
/// and after a week the date. `days` is how many days back its day is.
pub fn ago(seconds: i64, days: i64, weekday: &str, date: &str) -> String {
    let count = |n: i64, what: &str| if n == 1 { format!("1 {what} ago") } else { format!("{n} {what}s ago") };
    match (days, seconds) {
        (d, _) if d < 0 => date.to_string(),
        (0, s) if s < 60 => "just now".to_string(),
        (0, s) if s < 3600 => count(s / 60, "minute"),
        (0, s) => count(s / 3600, "hour"),
        (1, _) => "yesterday".to_string(),
        (d, _) if d < 7 => weekday.to_string(),
        _ => date.to_string(),
    }
}

/// How deep a day of the year's reading is shaded, from none to four, by
/// what was read on it beside the most read on any day.
fn depth(count: u32, most: u32) -> usize {
    match count {
        0 => 0,
        n => 1 + ((n as f64 / most.max(1) as f64) * 3.0).round().min(3.0) as usize,
    }
}

/// What the line under the date says: how much of today's reading is done
/// in each plan, and how far off the next sermon is.
fn today_line(page: &Page, today: &str) -> String {
    let mut parts = Vec::new();
    let mut plans = Vec::new();
    let (mut read, mut all) = (0, 0);
    let mut count = |name: &str, tiles: &[Tile], done_today: bool| {
        let (r, n) = (tiles.iter().filter(|t| t.read).count(), tiles.len());
        // A day that was finished today has the next day's on the page.
        if done_today && r == 0 {
            plans.push(format!("{name} done"));
        } else if n > 0 {
            read += r;
            all += n;
            plans.push(format!("{name} {r}/{n}"));
        }
    };
    if let Some(reading) = &page.reading {
        count(&reading.language, &reading.next, reading.done_today);
    }
    if let Some(english) = &page.english {
        count("English", &english.next, english.done_today);
    }
    if all > 0 {
        parts.push(format!("{read} of {all} readings done today"));
    }
    parts.extend(plans);
    if let Some(sermon) = page.coming.first() {
        parts.push(match days_between(today, &sermon.date) {
            Some(0) => "next sermon today".to_string(),
            Some(1) => "next sermon tomorrow".to_string(),
            Some(n) => format!("next sermon in {n} days"),
            None => "a sermon coming".to_string(),
        });
    }
    if parts.is_empty() {
        return "Nothing is set for today.".to_string();
    }
    parts.join(" · ")
}

/// A label that is cut short when there is no room for it, with the whole
/// of it shown when the pointer rests there.
fn cut(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .halign(gtk::Align::Fill)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .tooltip_text(text)
        .build();
    for class in class.split_whitespace() {
        label.add_css_class(class);
    }
    label
}

fn label(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).halign(gtk::Align::Start).build();
    for class in class.split_whitespace() {
        label.add_css_class(class);
    }
    label
}

/// A sentence that runs on to as many lines as it needs.
fn sentence(text: &str, class: &str) -> gtk::Label {
    let label = label(text, class);
    label.set_wrap(true);
    label.set_halign(gtk::Align::Fill);
    label
}

fn meter(part: f64, colour: &str) -> gtk::ProgressBar {
    let bar = gtk::ProgressBar::new();
    bar.set_fraction(part.clamp(0.0, 1.0));
    bar.add_css_class("oma-meter");
    bar.add_css_class(colour);
    bar.set_valign(gtk::Align::Center);
    bar
}

fn empty(of: &gtk::Box) {
    while let Some(child) = of.first_child() {
        of.remove(&child);
    }
}

/// A button's inside: a picture and a word.
fn pictured(icon: &str, text: &str) -> gtk::Box {
    let inside = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    inside.set_halign(gtk::Align::Center);
    inside.append(&gtk::Image::from_icon_name(icon));
    inside.append(&gtk::Label::new(Some(text)));
    inside
}

/// One half of the card of today's reading.
struct Lane {
    eyebrow: String,
    heading: String,
    sub: String,
    tiles: Vec<Tile>,
    /// What the button says, its picture, what it asks for, and what is said
    /// of it when the pointer rests there.
    button: (String, &'static str, Ask, String),
    primary: bool,
    /// How far along the plan is, in figures and as a part.
    progress: Option<(String, f64)>,
}

impl Home {
    /// The page, with the menu that new documents are started from.
    pub fn new(new_menu: &gio::Menu) -> Home {
        let title = label("", "oma-home-title");
        let sub = sentence("", "oma-sub");
        let heads = gtk::Box::new(gtk::Orientation::Vertical, 2);
        heads.set_hexpand(true);
        heads.append(&title);
        heads.append(&sub);
        let new = gtk::MenuButton::builder()
            .menu_model(new_menu)
            .child(&pictured("list-add-symbolic", "New"))
            .tooltip_text("Start a new document")
            .valign(gtk::Align::Center)
            .build();
        new.add_css_class("oma-plain");
        let header = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        header.append(&heads);
        header.append(&new);

        // Today's reading, and beside it how long it has been kept up.
        let hero = gtk::Box::new(gtk::Orientation::Horizontal, 20);
        hero.add_css_class("oma-card");
        hero.add_css_class("oma-hero");
        hero.set_hexpand(true);
        let streak_rows = gtk::Box::new(gtk::Orientation::Vertical, 14);
        let streaks = gtk::Box::new(gtk::Orientation::Vertical, 12);
        streaks.add_css_class("oma-card");
        streaks.set_size_request(280, -1);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        top.append(&hero);
        top.append(&streaks);

        let comes = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let carry = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let low = gtk::Box::new(gtk::Orientation::Horizontal, 18);
        low.set_homogeneous(true);
        low.append(&comes);
        low.append(&carry);

        let year = gtk::Box::new(gtk::Orientation::Horizontal, 24);
        year.add_css_class("oma-card");

        let column = gtk::Box::new(gtk::Orientation::Vertical, 14);
        column.add_css_class("oma-home");
        for part in [&header, &top, &low, &year] {
            part.set_margin_start(32);
            part.set_margin_end(32);
            column.append(part);
        }
        header.set_margin_top(18);
        year.set_margin_bottom(24);
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&column).build();

        // Narrower, the page is stacked: first the run of days goes under
        // the reading, then the two halves of the reading go one above the
        // other, and last the lists and the two years do. Only one of these
        // holds at a time, so each says everything that is so at its width.
        let root = adw::BreakpointBin::builder().child(&scroll).width_request(360).height_request(200).build();
        let stacked = |width: f64, upright: &[&gtk::Box], flat: &[&gtk::Box]| {
            let at = adw::BreakpointCondition::new_length(
                adw::BreakpointConditionLengthType::MaxWidth,
                width,
                adw::LengthUnit::Sp,
            );
            let breakpoint = adw::Breakpoint::new(at);
            for part in upright {
                breakpoint.add_setter(*part, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
            }
            for part in flat {
                breakpoint.add_setter(*part, "orientation", Some(&gtk::Orientation::Horizontal.to_value()));
            }
            // One above the other, the two lists are each as tall as they
            // are and no taller.
            if upright.iter().any(|part| **part == low) {
                breakpoint.add_setter(&low, "homogeneous", Some(&false.to_value()));
            }
            root.add_breakpoint(breakpoint);
        };
        stacked(1010.0, &[&top], &[&streak_rows]);
        stacked(780.0, &[&top, &hero], &[&streak_rows]);
        stacked(660.0, &[&top, &hero, &low, &year], &[]);

        Home { root, title, sub, hero, streaks, streak_rows, comes, carry, year, on_ask: Rc::new(RefCell::new(None)) }
    }

    pub fn connect_ask(&self, f: impl Fn(Ask) + 'static) {
        *self.on_ask.borrow_mut() = Some(Box::new(f));
    }

    /// Ask for something when a button is clicked.
    fn asks(&self, button: &gtk::Button, ask: Ask) {
        let on_ask = self.on_ask.clone();
        button.connect_clicked(move |_| {
            if let Some(f) = on_ask.borrow().as_ref() {
                f(ask.clone());
            }
        });
    }

    fn button(&self, inside: &impl IsA<gtk::Widget>, class: &str, tip: &str, ask: Ask) -> gtk::Button {
        let button = gtk::Button::builder().child(inside).tooltip_text(tip).build();
        for class in class.split_whitespace() {
            button.add_css_class(class);
        }
        self.asks(&button, ask);
        button
    }

    /// A word at the head of a list that goes somewhere.
    fn link(&self, text: &str, tip: &str, ask: Ask) -> gtk::Button {
        let link = self.button(&gtk::Label::new(Some(text)), "flat oma-link", tip, ask);
        link.set_valign(gtk::Align::Center);
        link
    }

    /// Set the page out as things now stand.
    pub fn fill(&self, page: &Page, today: &str) {
        let said = glib::DateTime::now_local().ok().and_then(|now| now.format("%A, %-e %B").ok());
        self.title.set_text(said.as_deref().unwrap_or(today));
        self.sub.set_text(&today_line(page, today));
        self.fill_reading(page);
        self.fill_streaks(page);
        self.fill_coming(page, today);
        self.fill_recent(page);
        self.fill_year(page);
    }

    // ---- today's reading ---------------------------------------------------

    fn fill_reading(&self, page: &Page) {
        empty(&self.hero);
        let first = match &page.reading {
            Some(reading) => {
                let next = reading.next.iter().find(|t| !t.read);
                let read = reading.next.iter().filter(|t| t.read).count();
                self.lane(&Lane {
                    eyebrow: format!("{} · original language", reading.language),
                    heading: match next {
                        Some(tile) => tile.what.clone(),
                        None if reading.at >= reading.of => "Read through".to_string(),
                        None => "Today's is read".to_string(),
                    },
                    sub: format!("{} · {read} of {} read", reading.text, reading.next.len()),
                    tiles: reading.next.clone(),
                    button: (
                        format!("Read in {}", reading.language),
                        "accessories-dictionary-symbolic",
                        next.map(|t| t.ask.clone()).unwrap_or(Ask::Plan),
                        match next {
                            Some(tile) => format!("Open {} in {}", tile.what, reading.language),
                            None => "Open the reading plan".to_string(),
                        },
                    ),
                    primary: true,
                    progress: (reading.of > 0).then(|| {
                        let part = reading.at as f64 / reading.of as f64;
                        (format!("{} / {} · {:.0}%", reading.at, reading.of, part * 100.0), part)
                    }),
                })
            }
            None => self.no_plan(
                "Original language",
                "No reading plan yet. One is made from the books you choose, in the order you put them.",
                Ask::Plan,
            ),
        };
        let second = match &page.english {
            Some(english) => {
                let next = english.next.iter().find(|t| !t.read);
                let read = english.next.iter().filter(|t| t.read).count();
                let done = english.length.is_some_and(|length| english.day >= length);
                self.lane(&Lane {
                    // The translation first: a long name is cut short at its end.
                    eyebrow: format!("English · {} · {}", english.version, english.name),
                    heading: match next {
                        Some(tile) => tile.what.clone(),
                        None if done => "Read through".to_string(),
                        None => "Today's is read".to_string(),
                    },
                    sub: match english.length {
                        _ if english.next.is_empty() => format!("Day {}", english.day + 1),
                        Some(length) => {
                            format!("Day {} of {length} · {read} of {} read", english.day + 1, english.next.len())
                        }
                        None => format!("Day {} · {read} of {} read", english.day + 1, english.next.len()),
                    },
                    tiles: english.next.clone(),
                    button: (
                        "Read in English".to_string(),
                        "user-bookmarks-symbolic",
                        next.map(|t| t.ask.clone()).unwrap_or(Ask::Bible),
                        match next {
                            Some(tile) => format!("Open {} in the Bible", tile.what),
                            None => "Open the Bible where it was left".to_string(),
                        },
                    ),
                    primary: false,
                    progress: english.length.filter(|length| *length > 0).map(|length| {
                        let part = english.day.min(length) as f64 / length as f64;
                        (format!("{} / {length} · {:.0}%", english.day.min(length), part * 100.0), part)
                    }),
                })
            }
            None => self.no_plan(
                "English",
                "No English reading plan yet. M'Cheyne's calendar, straight through, or one of your own.",
                Ask::EnglishPlan,
            ),
        };
        self.hero.append(&first);
        self.hero.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        self.hero.append(&second);
    }

    /// The half of the card for a plan that has not been made.
    fn no_plan(&self, eyebrow: &str, said: &str, ask: Ask) -> gtk::Box {
        let lane = gtk::Box::new(gtk::Orientation::Vertical, 8);
        lane.set_hexpand(true);
        lane.append(&cut(&eyebrow.to_uppercase(), "oma-eyebrow"));
        lane.append(&sentence(said, "oma-sub"));
        let make = self.button(&gtk::Label::new(Some("Make a reading plan")), "oma-secondary", "Choose what to read", ask);
        make.set_halign(gtk::Align::Start);
        make.set_margin_top(4);
        lane.append(&make);
        lane
    }

    fn lane(&self, lane: &Lane) -> gtk::Box {
        let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
        column.set_hexpand(true);
        column.append(&cut(&lane.eyebrow.to_uppercase(), "oma-eyebrow"));
        column.append(&cut(&lane.heading, "oma-lane-title"));
        column.append(&cut(&lane.sub, "oma-sub oma-small"));

        // The sitting, two to a row.
        let tiles = gtk::Grid::builder().column_spacing(6).row_spacing(6).column_homogeneous(true).build();
        tiles.set_margin_top(10);
        tiles.set_margin_bottom(10);
        let read: Vec<bool> = lane.tiles.iter().map(|t| t.read).collect();
        for (i, (tile, state)) in lane.tiles.iter().zip(states(&read)).enumerate() {
            let said = match state {
                State::Read => "✓ Read",
                State::Next => "● Up next",
                State::ToRead => "To read",
            };
            let said = match tile.caption.is_empty() {
                true => said.to_string(),
                false => format!("{said} · {}", tile.caption),
            };
            let inside = gtk::Box::new(gtk::Orientation::Vertical, 1);
            let state_label = cut(&said, "oma-tile-state");
            state_label.set_tooltip_text(None);
            inside.append(&state_label);
            let what = cut(&tile.what, "");
            what.set_tooltip_text(None);
            inside.append(&what);
            let button = self.button(&inside, "oma-tile", &format!("{} — {said}", tile.what), tile.ask.clone());
            match state {
                State::Read => button.add_css_class("done"),
                State::Next => button.add_css_class("now"),
                State::ToRead => {}
            }
            tiles.attach(&button, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        if !lane.tiles.is_empty() {
            column.append(&tiles);
        }

        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        foot.set_margin_top(if lane.tiles.is_empty() { 10 } else { 0 });
        let (text, icon, ask, tip) = &lane.button;
        let class = if lane.primary { "oma-primary" } else { "oma-secondary" };
        foot.append(&self.button(&pictured(icon, text), class, tip, ask.clone()));
        if let Some((figures, part)) = &lane.progress {
            let along = gtk::Box::new(gtk::Orientation::Vertical, 5);
            along.set_hexpand(true);
            along.set_valign(gtk::Align::Center);
            let figures = label(figures, "oma-mono oma-sub oma-figures");
            figures.set_halign(gtk::Align::End);
            along.append(&figures);
            along.append(&meter(*part, "cyan"));
            foot.append(&along);
        }
        column.append(&foot);
        column
    }

    // ---- how long it has been kept up --------------------------------------

    fn fill_streaks(&self, page: &Page) {
        empty(&self.streaks);
        empty(&self.streak_rows);
        self.streaks.set_visible(page.reading.is_some() || page.english.is_some());
        self.streaks.append(&label("READING STREAKS", "oma-eyebrow"));
        let mut waiting = Vec::new();
        let mut begun = false;
        if let Some(reading) = &page.reading {
            self.streak_rows.append(&streak_row(
                "cyan",
                &reading.language,
                reading.streak,
                reading.longest,
                &reading.days,
            ));
            begun |= reading.streak > 0;
            if !reading.done_today {
                waiting.push(reading.language.clone());
            }
        }
        if let Some(english) = &page.english {
            self.streak_rows.append(&streak_row("purple", "English", english.streak, english.longest, &english.days));
            begun |= english.streak > 0;
            if !english.done_today {
                waiting.push("English".to_string());
            }
        }
        self.streaks.append(&self.streak_rows);
        let plans = page.reading.is_some() as usize + page.english.is_some() as usize;
        let (said, class) = match (waiting.len(), plans) {
            (0, _) => ("Today's reading is done".to_string(), "oma-green oma-small"),
            (_, _) if !begun => ("Read today to begin a run".to_string(), "oma-amber oma-small"),
            (2, _) => ("Read today to keep both going".to_string(), "oma-amber oma-small"),
            (_, 1) => ("Read today to keep it going".to_string(), "oma-amber oma-small"),
            _ => (format!("{} is still to read today", waiting[0]), "oma-amber oma-small"),
        };
        // At the foot of the card, however tall the card beside it makes it;
        // but the card is not to ask the page for height on that account.
        let note = sentence(&said, class);
        note.set_vexpand(true);
        note.set_valign(gtk::Align::End);
        self.streaks.set_vexpand(false);
        self.streaks.append(&note);
    }

    // ---- sermons coming ----------------------------------------------------

    fn fill_coming(&self, page: &Page, today: &str) {
        empty(&self.comes);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = label("Coming up", "oma-section");
        name.set_hexpand(true);
        head.append(&name);
        head.append(&self.link("All sermons →", "Every sermon and study, and its day", Ask::Sermons));
        self.comes.append(&head);
        let Some((first, rest)) = page.coming.split_first() else {
            self.comes.append(&sentence(
                "No sermon has a day ahead of it. Give one a day in its details, or from the Sermons page.",
                "oma-sub",
            ));
            return;
        };

        // The soonest has a card to itself.
        let about = gtk::Box::new(gtk::Orientation::Vertical, 4);
        about.set_hexpand(true);
        let pill = gtk::Box::new(gtk::Orientation::Horizontal, 5);
        pill.add_css_class("oma-pill");
        pill.set_halign(gtk::Align::Start);
        pill.append(&gtk::Image::builder().icon_name("alarm-symbolic").pixel_size(12).build());
        pill.append(&gtk::Label::new(Some(&near_day(today, &first.date))));
        about.append(&pill);
        // The one title on the page with room to run to a second line.
        let title = cut(&first.what, "oma-next-title");
        title.set_wrap(true);
        title.set_lines(2);
        about.append(&title);
        let mono = |text: &str| format!("<span font_family='IBM Plex Mono'>{}</span>", glib::markup_escape_text(text));
        let thousands = crate::passage::thousands;
        let mut said: Vec<String> = Vec::new();
        if !first.detail.is_empty() {
            said.push(glib::markup_escape_text(&first.detail).to_string());
        }
        let part = match (first.goal, first.words) {
            (Some(goal), words) => {
                let figures = mono(&format!("{} / {}", thousands(words), thousands(goal as usize)));
                said.push(format!("{figures} words"));
                said.push(match (goal as usize).checked_sub(words) {
                    Some(0) | None => "ready".to_string(),
                    Some(left) => format!("{} to go", thousands(left)),
                });
                Some(words as f64 / goal.max(1) as f64)
            }
            (None, 0) => {
                said.push("not begun".to_string());
                None
            }
            (None, words) => {
                said.push(format!("{} words", mono(&thousands(words))));
                None
            }
        };
        let sub = gtk::Label::builder().use_markup(true).label(said.join(" · ")).xalign(0.0).wrap(true).build();
        sub.add_css_class("oma-sub");
        sub.add_css_class("oma-small");
        about.append(&sub);
        if let Some(part) = part {
            let bar = meter(part, if part >= 1.0 { "green" } else { "amber" });
            bar.set_margin_top(6);
            about.append(&bar);
        }
        let next = gtk::Box::new(gtk::Orientation::Horizontal, 16);
        next.add_css_class("oma-card");
        next.add_css_class("oma-next");
        next.append(&about);
        let write = self.button(
            &pictured("document-edit-symbolic", if first.words > 0 { "Keep writing" } else { "Open" }),
            "oma-plain",
            &format!("Open {}", first.what),
            Ask::Open(first.open.clone()),
        );
        write.set_valign(gtk::Align::Center);
        next.append(&write);
        self.comes.append(&next);

        if rest.is_empty() {
            return;
        }
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.add_css_class("oma-list");
        for sermon in rest {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let when = gtk::Box::new(gtk::Orientation::Vertical, 0);
            when.set_size_request(58, -1);
            when.set_valign(gtk::Align::Center);
            let (week, date) = short_day(&sermon.date).unwrap_or_else(|| (String::new(), sermon.date.clone()));
            when.append(&label(&week, "oma-when"));
            when.append(&label(&date, "oma-sub oma-small oma-when-date"));
            row.append(&when);
            let about = gtk::Box::new(gtk::Orientation::Vertical, 0);
            about.set_hexpand(true);
            about.set_valign(gtk::Align::Center);
            let title = cut(&sermon.what, "oma-li-title");
            title.set_tooltip_text(None);
            about.append(&title);
            if !sermon.detail.is_empty() {
                let detail = cut(&sermon.detail, "oma-sub oma-small");
                detail.set_tooltip_text(None);
                about.append(&detail);
            }
            row.append(&about);

            let along = gtk::Box::new(gtk::Orientation::Vertical, 4);
            along.set_size_request(138, -1);
            along.set_valign(gtk::Align::Center);
            let (figures, class, bar) = match (sermon.goal, sermon.words) {
                (Some(goal), words) if words >= goal as usize => {
                    (format!("✓ Ready · {}", thousands(words)), "oma-green", Some(meter(1.0, "green")))
                }
                (Some(goal), words) => {
                    let part = words as f64 / goal.max(1) as f64;
                    (
                        format!("{} / {} · {:.0}%", thousands(words), thousands(goal as usize), part * 100.0),
                        "oma-sub",
                        Some(meter(part, "blue")),
                    )
                }
                (None, 0) => ("Not begun".to_string(), "oma-sub", None),
                (None, words) => (format!("{} words", thousands(words)), "oma-sub", None),
            };
            let figures_label = label(&figures, &format!("oma-mono oma-figures {class}"));
            figures_label.set_halign(gtk::Align::End);
            along.append(&figures_label);
            if let Some(bar) = bar {
                along.append(&bar);
            }
            row.append(&along);
            row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
            let tip = format!("{} — {} — {figures}", sermon.what, say_day(today, &sermon.date));
            list.append(&self.button(&row, "flat oma-li", &tip, Ask::Open(sermon.open.clone())));
        }
        self.comes.append(&list);
    }

    // ---- what was being worked on ------------------------------------------

    fn fill_recent(&self, page: &Page) {
        empty(&self.carry);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let name = label("Carry on", "oma-section");
        name.set_hexpand(true);
        head.append(&name);
        head.append(&self.link("Search library", "Search every document (Ctrl+F)", Ask::Search));
        self.carry.append(&head);
        if page.recent.is_empty() {
            self.carry.append(&sentence(
                "Nothing has been opened yet. Pick a document from the Library, or start one with New.",
                "oma-sub",
            ));
            return;
        }
        let now = glib::DateTime::now_local().ok();
        let day_number = |when: &glib::DateTime| {
            crate::sermons::day_number(when.year() as i64, when.month() as u32, when.day_of_month() as u32)
        };
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        list.add_css_class("oma-list");
        for document in &page.recent {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            let kind = gtk::Image::from_icon_name(match document.sermon {
                true => "document-edit-symbolic",
                false => "text-x-generic-symbolic",
            });
            kind.add_css_class("oma-kind");
            if !document.sermon {
                kind.add_css_class("purple");
            }
            kind.set_valign(gtk::Align::Center);
            row.append(&kind);
            let edited = document.edited.zip(now.as_ref()).and_then(|(then, now)| {
                let then = glib::DateTime::from_unix_local(then).ok()?;
                Some(ago(
                    now.to_unix() - then.to_unix(),
                    day_number(now) - day_number(&then),
                    &then.format("%A").ok()?,
                    &then.format("%-e %b %Y").ok()?,
                ))
            });
            let detail = match edited {
                Some(edited) => format!("{} · edited {edited}", document.kind),
                None => document.kind.clone(),
            };
            let about = gtk::Box::new(gtk::Orientation::Vertical, 0);
            about.set_hexpand(true);
            about.set_valign(gtk::Align::Center);
            let title = cut(&document.title, "oma-li-title");
            title.set_tooltip_text(None);
            about.append(&title);
            let under = cut(&detail, "oma-sub oma-small");
            under.set_tooltip_text(None);
            about.append(&under);
            row.append(&about);
            row.append(&gtk::Image::from_icon_name("go-next-symbolic"));
            let tip = format!("{} — {detail}", document.title);
            list.append(&self.button(&row, "flat oma-li", &tip, Ask::Open(document.path.clone())));
        }
        self.carry.append(&list);
    }

    // ---- the year's reading ------------------------------------------------

    fn fill_year(&self, page: &Page) {
        empty(&self.year);
        self.year.set_visible(page.reading.is_some() || page.english.is_some());
        if let Some(reading) = &page.reading {
            self.year.append(&year(&reading.text, &reading.verses, ("verse", "verses"), "cyan"));
        }
        if page.reading.is_some() && page.english.is_some() {
            self.year.append(&gtk::Separator::new(gtk::Orientation::Vertical));
        }
        if let Some(english) = &page.english {
            let name = format!("English · {}", english.name);
            self.year.append(&year(&name, &english.chapters, ("chapter", "chapters"), "purple"));
        }
    }
}

/// How many days running a plan's reading has been done: the count in a
/// ring, the most it has been, and the last seven days.
fn streak_row(colour: &str, name: &str, streak: u32, longest: u32, days: &[String]) -> gtk::Box {
    use crate::sermons::{day_of, read_day, today, weekday, MONTHS};
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    row.set_hexpand(true);
    let ring = gtk::Label::new(Some(&streak.to_string()));
    ring.add_css_class("oma-ring");
    ring.add_css_class(colour);
    ring.set_valign(gtk::Align::Center);
    row.append(&ring);
    let about = gtk::Box::new(gtk::Orientation::Vertical, 1);
    about.append(&label(name, "oma-li-title oma-bright"));
    let running = if streak == 1 { "day running" } else { "days running" };
    about.append(&label(&format!("{running} · best {longest}"), "oma-sub oma-small"));

    let done: std::collections::HashSet<i64> = days.iter().filter_map(|d| read_day(d)).collect();
    let now = today();
    let week = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    week.set_margin_top(5);
    let mut read = 0;
    for day in now - 6..=now {
        let letter = ["S", "M", "T", "W", "T", "F", "S"][weekday(day) % 7];
        let dot = gtk::Label::new(Some(letter));
        dot.add_css_class("oma-dot");
        let (_, month, of_month) = day_of(day);
        let said = if done.contains(&day) {
            read += 1;
            dot.add_css_class("done");
            dot.add_css_class(colour);
            "read"
        } else if day == now {
            dot.add_css_class("due");
            "still to read"
        } else {
            "not read"
        };
        dot.set_tooltip_text(Some(&format!("{of_month} {}: {said}", MONTHS[month as usize - 1])));
        week.append(&dot);
    }
    // The dots are a picture; this says what they show.
    week.update_property(&[gtk::accessible::Property::Label(&format!("Read on {read} of the last 7 days"))]);
    about.append(&week);
    row.append(&about);
    row
}

/// How many weeks the year's reading is shown over, and how big a day of it
/// may be drawn.
const HEAT_WEEKS: i64 = 53;
const HEAT_CELL: f64 = 14.0;

/// One plan's reading over the last year, under its name: how much in all,
/// on how many days, and a square for each day, the deeper the more read.
fn year(name: &str, counts: &HashMap<String, u32>, unit: (&'static str, &'static str), colour: &str) -> gtk::Box {
    use crate::sermons::{day_of, read_day, today, weekday, MONTHS};
    let now = today();
    let first = now - weekday(now) as i64 - (HEAT_WEEKS - 1) * 7;
    let days: Rc<HashMap<i64, u32>> = Rc::new(
        counts
            .iter()
            .filter_map(|(date, count)| Some((read_day(date)?, *count)))
            .filter(|(day, count)| *day >= first && *day <= now && *count > 0)
            .collect(),
    );
    let total: u32 = days.values().sum();
    let most = days.values().copied().max().unwrap_or(0).max(1);
    let unit = move |n: u32| if n == 1 { unit.0.to_string() } else { unit.1.to_string() };
    let day_word = |n: usize| if n == 1 { "day" } else { "days" };
    let summary = format!(
        "{} {} on {} {} in the last year",
        crate::passage::thousands(total as usize),
        unit(total),
        days.len(),
        day_word(days.len())
    );

    // The five shades, from a day with nothing to the plan's own colour.
    let shade = |area: &gtk::DrawingArea, cr: &gtk::cairo::Context, depth: usize| {
        let ink = area.color();
        match depth {
            0 => {
                let ground = if adw::StyleManager::default().is_dark() { 1.0 } else { 0.0 };
                cr.set_source_rgba(ground, ground, ground, 0.08);
            }
            n => {
                let alpha = [0.3, 0.52, 0.76, 1.0][n.min(4) - 1];
                cr.set_source_rgba(ink.red() as f64, ink.green() as f64, ink.blue() as f64, alpha);
            }
        }
    };
    let squares = |cr: &gtk::cairo::Context, x: f64, y: f64, side: f64| {
        let r = (side * 0.22).min(3.0);
        cr.new_sub_path();
        cr.arc(x + side - r, y + r, r, -std::f64::consts::FRAC_PI_2, 0.0);
        cr.arc(x + side - r, y + side - r, r, 0.0, std::f64::consts::FRAC_PI_2);
        cr.arc(x + r, y + side - r, r, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
        cr.arc(x + r, y + r, r, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
        cr.close_path();
        let _ = cr.fill();
    };

    let column = gtk::Box::new(gtk::Orientation::Vertical, 8);
    column.set_hexpand(true);
    // The name has a line to itself: beside the figures it had no room.
    let title = cut(&name.to_uppercase(), "oma-eyebrow");
    title.add_css_class(colour);
    // No wider for a long name than for a short: the two years are to be
    // the same width, and so drawn at the same size.
    title.set_max_width_chars(10);
    column.append(&title);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let figures = gtk::Label::builder()
        .use_markup(true)
        .label(format!(
            "<b>{}</b> {} · <b>{}</b> {}",
            crate::passage::thousands(total as usize),
            unit(total),
            days.len(),
            day_word(days.len())
        ))
        .build();
    figures.add_css_class("oma-mono");
    figures.add_css_class("oma-sub");
    figures.add_css_class("oma-figures");
    figures.set_hexpand(true);
    figures.set_halign(gtk::Align::Start);
    figures.set_ellipsize(gtk::pango::EllipsizeMode::End);
    head.append(&figures);
    // What the shades mean.
    let legend = gtk::Box::new(gtk::Orientation::Horizontal, 5);
    legend.append(&label("less", "oma-mono oma-sub oma-figures"));
    let key = gtk::DrawingArea::builder().content_width(5 * 12 - 3).content_height(9).valign(gtk::Align::Center).build();
    key.add_css_class(&format!("oma-ink-{colour}"));
    key.set_draw_func(move |area, cr, _, _| {
        for depth in 0..5 {
            shade(area, cr, depth);
            squares(cr, depth as f64 * 12.0, 0.0, 9.0);
        }
    });
    legend.append(&key);
    legend.append(&label("more", "oma-mono oma-sub oma-figures"));
    head.append(&legend);
    column.append(&head);

    let area = gtk::DrawingArea::new();
    area.add_css_class(&format!("oma-ink-{colour}"));
    area.set_hexpand(true);
    area.set_content_width(HEAT_WEEKS as i32 * 6);
    area.set_content_height(7 * 6);
    let step = |w: f64| (w / HEAT_WEEKS as f64).clamp(5.0, HEAT_CELL);
    {
        let days = days.clone();
        area.set_draw_func(move |area, cr, w, _h| {
            let step = step(w as f64);
            let gap = (step * 0.2).max(1.5);
            for week in 0..HEAT_WEEKS {
                for day in 0..7 {
                    let date = first + week * 7 + day;
                    if date > now {
                        continue;
                    }
                    shade(area, cr, depth(days.get(&date).copied().unwrap_or(0), most));
                    squares(cr, week as f64 * step, day as f64 * step, step - gap);
                }
            }
        });
    }
    // No taller than its seven rows come to at the width it has.
    // It cannot be said while the page is being laid out, so it is said
    // just after.
    area.connect_resize(move |area, w, _| {
        let tall = (7.0 * step(w as f64)).ceil() as i32;
        if area.content_height() != tall {
            let area = area.clone();
            glib::idle_add_local_once(move || area.set_content_height(tall));
        }
    });
    // Pointing at a day says which it is and what was read on it.
    area.set_has_tooltip(true);
    {
        let days = days.clone();
        area.connect_query_tooltip(move |area, x, y, _, tip| {
            let step = step(area.width() as f64);
            let (week, day) = ((x as f64 / step).floor() as i64, (y as f64 / step).floor() as i64);
            if !(0..HEAT_WEEKS).contains(&week) || !(0..7).contains(&day) {
                return false;
            }
            let date = first + week * 7 + day;
            if date > now {
                return false;
            }
            let (year, month, of_month) = day_of(date);
            let said = match days.get(&date).copied().unwrap_or(0) {
                0 => "nothing read".to_string(),
                n => format!("{n} {}", unit(n)),
            };
            tip.set_text(Some(&format!("{} {of_month}, {year}: {said}", MONTHS[month as usize - 1])));
            true
        });
    }
    area.update_property(&[gtk::accessible::Property::Label(&format!("{name}: {summary}"))]);
    column.append(&area);
    column
}

/// How the page is dressed. The colours are named, and what each name is
/// here is only what it falls back to where the theme says nothing: the
/// theme's own palette gives them their values.
pub const CSS: &str = "
@define-color oma_cyan @accent_color;
@define-color oma_purple @purple_3;
@define-color oma_amber @warning_color;
@define-color oma_green @success_color;
@define-color oma_blue @blue_3;
@define-color oma_bright @window_fg_color;
@define-color oma_red @error_color;
@define-color oma_orange @orange_4;
.oma-home { background-image: linear-gradient(alpha(@oma_cyan, 0.04) 1px, transparent 1px), linear-gradient(90deg, alpha(@oma_cyan, 0.04) 1px, transparent 1px); background-size: 100% 32px, 32px 100%; }
.oma-home-title { font-size: 20pt; font-weight: 800; color: @oma_bright; }
.oma-sub { color: alpha(@window_fg_color, 0.84); }
.oma-small { font-size: 9.5pt; }
.oma-bright { color: @oma_bright; }
.oma-mono { font-family: 'IBM Plex Mono', monospace; }
.oma-figures { font-size: 9pt; }
.oma-eyebrow { font-family: 'IBM Plex Mono', monospace; font-size: 8.5pt; letter-spacing: 0.1em; color: @oma_cyan; }
.oma-eyebrow.purple { color: @oma_purple; }
.oma-card { background-color: @card_bg_color; border: 1px solid alpha(@window_fg_color, 0.16); border-radius: 14px; padding: 16px 20px; }
.oma-hero { background-image: linear-gradient(135deg, alpha(@oma_cyan, 0.16), alpha(@oma_cyan, 0) 60%); border-color: alpha(@oma_cyan, 0.5); }
.oma-lane-title { font-size: 16pt; font-weight: 800; color: @oma_bright; }
button.oma-tile { padding: 6px 10px; min-height: 0; border-radius: 10px; border: 1px solid alpha(@window_fg_color, 0.16); background-color: alpha(@window_bg_color, 0.5); background-image: none; box-shadow: none; font-weight: 600; }
button.oma-tile:hover { background-color: alpha(@window_fg_color, 0.08); }
button.oma-tile.now { border-color: @oma_cyan; box-shadow: 0 0 0 2px alpha(@oma_cyan, 0.25); }
.oma-tile-state { font-size: 9pt; font-weight: 500; color: alpha(@window_fg_color, 0.84); }
.oma-tile.done .oma-tile-state { color: @oma_green; }
.oma-tile.now .oma-tile-state { color: @oma_cyan; }
button.oma-primary, button.oma-secondary, .oma-plain > button, button.oma-plain { min-height: 24px; padding: 7px 18px; border-radius: 10px; font-weight: 700; background-image: none; box-shadow: none; }
button.oma-primary { background-color: @oma_cyan; color: @window_bg_color; border: 1px solid @oma_cyan; }
button.oma-primary:hover { background-color: shade(@oma_cyan, 1.12); }
button.oma-secondary { background-color: alpha(@oma_cyan, 0.08); color: @oma_cyan; border: 1px solid @oma_cyan; }
button.oma-secondary:hover { background-color: alpha(@oma_cyan, 0.18); }
.oma-plain > button, button.oma-plain { background-color: alpha(@window_fg_color, 0.05); border: 1px solid alpha(@window_fg_color, 0.16); }
.oma-plain > button:hover, button.oma-plain:hover { background-color: alpha(@window_fg_color, 0.11); }
.oma-home button:focus-visible { outline: 2px solid @oma_bright; outline-offset: 2px; }
progressbar.oma-meter trough, progressbar.oma-meter progress { min-height: 8px; border-radius: 4px; }
progressbar.oma-meter trough { background-color: alpha(@window_fg_color, 0.12); }
progressbar.oma-meter.cyan progress { background-color: @oma_cyan; }
progressbar.oma-meter.amber progress { background-color: @oma_amber; }
progressbar.oma-meter.green progress { background-color: @oma_green; }
progressbar.oma-meter.blue progress { background-color: @oma_blue; }
.oma-ring { min-width: 44px; min-height: 44px; border-radius: 9999px; border: 6px solid @oma_cyan; font-size: 15pt; font-weight: 800; color: @oma_bright; }
.oma-ring.purple { border-color: @oma_purple; }
.oma-dot { min-width: 20px; min-height: 20px; border-radius: 9999px; border: 1px solid alpha(@window_fg_color, 0.25); font-size: 7.5pt; font-weight: 700; color: alpha(@window_fg_color, 0.84); }
.oma-dot.done.cyan { border-color: @oma_cyan; color: @oma_cyan; }
.oma-dot.done.purple { border-color: @oma_purple; color: @oma_purple; }
.oma-dot.due { border: 2px dashed @oma_amber; color: @oma_amber; min-width: 18px; min-height: 18px; }
.oma-amber { color: @oma_amber; font-weight: 600; }
.oma-green { color: @oma_green; font-weight: 600; }
.oma-section { font-size: 12pt; font-weight: 700; color: @oma_bright; }
button.oma-link { color: @oma_cyan; font-weight: 600; padding: 2px 6px; min-height: 0; }
.oma-next { border-color: alpha(@oma_amber, 0.45); background-image: linear-gradient(135deg, alpha(@oma_amber, 0.13), alpha(@oma_amber, 0) 55%); }
.oma-pill { font-size: 9pt; font-weight: 700; padding: 2px 9px; border-radius: 20px; background-color: alpha(@oma_amber, 0.18); color: @oma_amber; }
.oma-next-title { font-size: 12.5pt; font-weight: 700; color: @oma_bright; }
.oma-list { border: 1px solid alpha(@window_fg_color, 0.16); border-radius: 12px; background-color: @card_bg_color; }
button.oma-li { border-radius: 0; padding: 6px 14px; min-height: 34px; border-top: 1px solid alpha(@window_fg_color, 0.16); font-weight: normal; }
button.oma-li:first-child { border-top: none; border-top-left-radius: 11px; border-top-right-radius: 11px; }
button.oma-li:last-child { border-bottom-left-radius: 11px; border-bottom-right-radius: 11px; }
.oma-li-title { font-weight: 600; }
.oma-when { font-weight: 700; color: @oma_bright; }
.oma-when-date { font-weight: 700; }
.oma-kind { min-width: 30px; min-height: 30px; border-radius: 8px; background-color: alpha(@oma_cyan, 0.12); color: @oma_cyan; }
.oma-kind.purple { background-color: alpha(@oma_purple, 0.14); color: @oma_purple; }
.oma-ink-cyan { color: @oma_cyan; }
.oma-ink-purple { color: @oma_purple; }
button.oma-nav { padding: 6px 10px; min-height: 24px; border-radius: 8px; font-weight: 500; }
button.oma-nav.on { background-color: alpha(@oma_cyan, 0.13); box-shadow: inset 3px 0 0 @oma_cyan; color: @oma_bright; font-weight: 600; }
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_counted_across_months_and_years() {
        assert_eq!(days_between("2026-12-18", "2026-12-18"), Some(0));
        assert_eq!(days_between("2026-12-18", "2026-12-20"), Some(2));
        assert_eq!(days_between("2026-12-18", "2027-01-03"), Some(16));
        assert_eq!(days_between("2026-12-18", "2026-12-11"), Some(-7));
        assert_eq!(days_between("2026-12-18", "soon"), None);
    }

    #[test]
    fn a_day_is_said_as_it_would_be_in_passing() {
        assert_eq!(say_day("2026-12-18", "2026-12-18"), "Today  ·  Friday 18 December");
        assert_eq!(say_day("2026-12-18", "2026-12-19"), "Tomorrow  ·  Saturday 19 December");
        assert_eq!(say_day("2026-12-18", "2026-12-20"), "In 2 days  ·  Sunday 20 December");
        assert_eq!(say_day("2026-12-18", "2027-01-17"), "In 4 weeks  ·  Sunday 17 January");
        assert_eq!(say_day("2026-12-18", "whenever"), "whenever");
    }

    #[test]
    fn a_near_day_is_said_shortly() {
        assert_eq!(near_day("2026-12-22", "2026-12-24"), "In 2 days · Thu 24 Dec");
        assert_eq!(near_day("2026-12-22", "2026-12-22"), "Today · Tue 22 Dec");
        assert_eq!(near_day("2026-12-22", "2026-12-23"), "Tomorrow · Wed 23 Dec");
        assert_eq!(near_day("2026-12-22", "2027-01-03"), "In 12 days · Sun 3 Jan");
    }

    #[test]
    fn the_first_unread_of_a_sitting_is_the_one_that_is_next() {
        use State::*;
        assert_eq!(states(&[true, false, false, false]), [Read, Next, ToRead, ToRead]);
        assert_eq!(states(&[false, true, false]), [Next, Read, ToRead]);
        assert_eq!(states(&[true, true]), [Read, Read]);
        assert!(states(&[]).is_empty());
    }

    #[test]
    fn how_long_ago_is_said_by_the_hour_then_the_day_then_the_date() {
        assert_eq!(ago(20, 0, "Tuesday", "22 Dec 2026"), "just now");
        assert_eq!(ago(60, 0, "Tuesday", "22 Dec 2026"), "1 minute ago");
        assert_eq!(ago(59 * 60, 0, "Tuesday", "22 Dec 2026"), "59 minutes ago");
        assert_eq!(ago(2 * 3600 + 5, 0, "Tuesday", "22 Dec 2026"), "2 hours ago");
        // Late last night is yesterday, however few hours ago it was.
        assert_eq!(ago(3 * 3600, 1, "Monday", "21 Dec 2026"), "yesterday");
        assert_eq!(ago(4 * 86_400, 4, "Friday", "18 Dec 2026"), "Friday");
        assert_eq!(ago(7 * 86_400, 7, "Tuesday", "15 Dec 2026"), "15 Dec 2026");
        // A clock that was wrong is not made sense of.
        assert_eq!(ago(-500, -1, "Wednesday", "23 Dec 2026"), "23 Dec 2026");
    }

    #[test]
    fn a_day_is_shaded_by_what_was_read_beside_the_most() {
        assert_eq!(depth(0, 40), 0);
        assert_eq!(depth(1, 40), 1);
        assert_eq!(depth(20, 40), 3);
        assert_eq!(depth(40, 40), 4);
        assert_eq!(depth(90, 40), 4);
        assert_eq!(depth(3, 0), 4);
    }

    #[test]
    fn the_line_under_the_date_counts_both_plans_and_the_next_sermon() {
        let tile = |read| Tile { what: "John 1".into(), caption: String::new(), read, ask: Ask::Plan };
        let mut page = Page::default();
        assert_eq!(today_line(&page, "2026-12-22"), "Nothing is set for today.");
        page.reading = Some(Reading {
            language: "Greek".into(),
            next: vec![tile(true), tile(false), tile(false), tile(false)],
            ..Reading::default()
        });
        page.english = Some(English { next: vec![tile(true), tile(true)], ..English::default() });
        page.coming.push(Coming {
            date: "2026-12-24".into(),
            what: "Jude".into(),
            detail: String::new(),
            open: PathBuf::new(),
            words: 0,
            goal: None,
        });
        assert_eq!(
            today_line(&page, "2026-12-22"),
            "3 of 6 readings done today · Greek 1/4 · English 2/2 · next sermon in 2 days"
        );
        // Finished today, what is on the page is tomorrow's.
        let english = page.english.as_mut().expect("english");
        english.done_today = true;
        english.next = vec![tile(false), tile(false)];
        assert_eq!(
            today_line(&page, "2026-12-22"),
            "1 of 4 readings done today · Greek 1/4 · English done · next sermon in 2 days"
        );
    }
}
