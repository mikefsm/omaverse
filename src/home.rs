//! The page the program opens on: what there is to do today.
//!
//! A few things are worth saying before anything is opened. What the reading
//! plan has next; which sermons are coming and when; and what was being
//! worked on, so that it can be taken up again. Each is a list, and each
//! thing in a list is opened by clicking it.
//!
//! The page holds nothing of its own. It is filled each time it is shown from
//! what the plan and the Library say then.

use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::{ActionRowExt, PreferencesRowExt};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// What can be asked for from the page.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    Open(PathBuf),
    /// A passage of the plan's next sitting.
    Reading(String),
    Plan,
    Read,
    NewOutline,
}

/// Where the reading plan stands.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reading {
    pub summary: String,
    pub fraction: f64,
    /// The next sitting: each passage, and whether it has been read.
    pub next: Vec<(String, bool)>,
    /// The verses read on each day, the day written `2026-12-20`.
    pub verses: std::collections::HashMap<String, u32>,
    /// How many days running the reading has been done, and the most it
    /// has ever been.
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
    /// How far along its writing is, where it has been begun and has a
    /// length to come to: said in words, and as a part of the whole.
    pub progress: Option<(String, f64)>,
}

/// A document that was worked on lately.
#[derive(Debug, Clone, PartialEq)]
pub struct Recent {
    pub title: String,
    pub detail: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub reading: Option<Reading>,
    pub coming: Vec<Coming>,
    pub recent: Vec<Recent>,
}

type OnAsk = Rc<RefCell<Option<Box<dyn Fn(Ask)>>>>;

pub struct Home {
    pub root: gtk::ScrolledWindow,
    day: gtk::Label,
    body: gtk::Box,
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

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("title-4");
    label.set_halign(gtk::Align::Start);
    label.set_margin_top(22);
    label.set_margin_bottom(4);
    label
}

fn list() -> gtk::ListBox {
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::None);
    list.add_css_class("boxed-list");
    list
}

impl Home {
    pub fn new() -> Home {
        let title = gtk::Label::new(Some("Omaverse"));
        title.add_css_class("oma-home-title");
        title.set_halign(gtk::Align::Start);
        let day = gtk::Label::new(None);
        day.add_css_class("dim-label");
        day.set_halign(gtk::Align::Start);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 6);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 2);
        column.append(&title);
        column.append(&day);
        column.append(&body);
        // The page runs the whole width of the window.
        column.set_margin_top(36);
        column.set_margin_bottom(36);
        column.set_margin_start(36);
        column.set_margin_end(36);
        let root = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&column).build();
        Home { root, day, body, on_ask: Rc::new(RefCell::new(None)) }
    }

    pub fn connect_ask(&self, f: impl Fn(Ask) + 'static) {
        *self.on_ask.borrow_mut() = Some(Box::new(f));
    }

    fn button(&self, label: &str, ask: Ask) -> gtk::Button {
        let button = gtk::Button::with_label(label);
        button.add_css_class("pill");
        let on_ask = self.on_ask.clone();
        button.connect_clicked(move |_| {
            if let Some(f) = on_ask.borrow().as_ref() {
                f(ask.clone());
            }
        });
        button
    }

    fn row(&self, title: &str, detail: &str, ask: Ask) -> adw::ActionRow {
        // A title is text, and text may have an ampersand in it.
        let row = adw::ActionRow::builder().activatable(true).use_markup(false).build();
        row.set_title(title);
        row.set_subtitle(detail);
        row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
        let on_ask = self.on_ask.clone();
        row.connect_activated(move |_| {
            if let Some(f) = on_ask.borrow().as_ref() {
                f(ask.clone());
            }
        });
        row
    }

    /// Set the page out as things now stand: reading and its run of days
    /// across the top, the year's reading under them, and below that what
    /// is coming beside what was being worked on.
    pub fn fill(&self, page: &Page, today: &str) {
        let said = glib::DateTime::now_local().ok().and_then(|now| now.format("%A, %-e %B %Y").ok());
        self.day.set_text(said.as_deref().unwrap_or(today));
        while let Some(child) = self.body.first_child() {
            self.body.remove(&child);
        }
        let column = || {
            let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
            column.set_hexpand(true);
            column
        };

        // ---- reading -------------------------------------------------------
        let reads = column();
        reads.append(&heading("Reading"));
        let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        buttons.set_margin_top(8);
        match &page.reading {
            Some(reading) => {
                let summary = gtk::Label::new(Some(&reading.summary));
                summary.set_halign(gtk::Align::Start);
                summary.add_css_class("dim-label");
                let bar = gtk::ProgressBar::new();
                bar.set_fraction(reading.fraction.clamp(0.0, 1.0));
                bar.set_margin_bottom(6);
                reads.append(&summary);
                reads.append(&bar);
                if !reading.next.is_empty() {
                    let next = list();
                    for (passage, read) in &reading.next {
                        let row = self.row(
                            passage,
                            if *read { "Read" } else { "To read" },
                            Ask::Reading(passage.clone()),
                        );
                        if *read {
                            row.add_prefix(&gtk::Image::from_icon_name("object-select-symbolic"));
                        }
                        next.append(&row);
                    }
                    reads.append(&next);
                }
                buttons.append(&self.button("Open the plan", Ask::Plan));
            }
            None => {
                let none = gtk::Label::new(Some(
                    "No reading plan yet. One is made from the books you choose, in the order you put them.",
                ));
                none.set_halign(gtk::Align::Start);
                none.set_wrap(true);
                none.set_xalign(0.0);
                none.add_css_class("dim-label");
                reads.append(&none);
                let make = self.button("Make a reading plan", Ask::Plan);
                make.add_css_class("suggested-action");
                buttons.append(&make);
            }
        }
        buttons.append(&self.button("Read where I left off", Ask::Read));
        reads.append(&buttons);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 28);
        top.append(&reads);
        if let Some(reading) = &page.reading {
            top.append(&streak(reading));
        }
        self.body.append(&top);
        if let Some(reading) = &page.reading {
            self.body.append(&heat(&reading.verses));
        }

        // ---- sermons coming ------------------------------------------------
        let lower = gtk::Box::new(gtk::Orientation::Horizontal, 28);
        lower.set_homogeneous(true);
        if !page.coming.is_empty() {
            let comes = column();
            comes.append(&heading("Coming up"));
            let coming = list();
            for sermon in &page.coming {
                let when = say_day(today, &sermon.date);
                let detail = match sermon.detail.is_empty() {
                    true => when,
                    false => format!("{when}  ·  {}", sermon.detail),
                };
                let row = self.row(&sermon.what, &detail, Ask::Open(sermon.open.clone()));
                if let Some((said, part)) = &sermon.progress {
                    let along = gtk::Box::new(gtk::Orientation::Vertical, 4);
                    along.set_valign(gtk::Align::Center);
                    along.set_margin_end(6);
                    let words = gtk::Label::builder().label(said).xalign(1.0).build();
                    words.add_css_class("caption");
                    words.add_css_class("dim-label");
                    let bar = gtk::ProgressBar::new();
                    bar.set_fraction(part.clamp(0.0, 1.0));
                    bar.set_width_request(170);
                    bar.add_css_class("oma-coming-bar");
                    if *part >= 1.0 {
                        bar.add_css_class("success");
                    }
                    along.append(&words);
                    along.append(&bar);
                    row.add_suffix(&along);
                }
                coming.append(&row);
            }
            comes.append(&coming);
            lower.append(&comes);
        }

        // ---- what was being worked on --------------------------------------
        let carry = column();
        carry.append(&heading("Carry on"));
        if page.recent.is_empty() {
            let none = gtk::Label::new(Some("Nothing has been opened yet. Pick a document from the Library, or start one."));
            none.set_halign(gtk::Align::Start);
            none.set_wrap(true);
            none.set_xalign(0.0);
            none.add_css_class("dim-label");
            carry.append(&none);
        } else {
            let recent = list();
            for document in &page.recent {
                recent.append(&self.row(&document.title, &document.detail, Ask::Open(document.path.clone())));
            }
            carry.append(&recent);
        }
        let start = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        start.set_margin_top(8);
        start.append(&self.button("New outline", Ask::NewOutline));
        carry.append(&start);
        lower.append(&carry);
        self.body.append(&lower);
    }
}

/// A panel of the page, set apart on a ground of its own.
fn card(inside: &gtk::Box) -> gtk::Box {
    inside.set_margin_top(16);
    inside.set_margin_bottom(16);
    inside.set_margin_start(20);
    inside.set_margin_end(20);
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("card");
    card.append(inside);
    card
}

/// How many days running the plan's reading has been done.
fn streak(reading: &Reading) -> gtk::Box {
    let inside = gtk::Box::new(gtk::Orientation::Vertical, 2);
    inside.set_valign(gtk::Align::Center);
    let count = gtk::Label::new(Some(&reading.streak.to_string()));
    count.add_css_class("oma-streak");
    let said = gtk::Label::new(Some(if reading.streak == 1 { "day running" } else { "days running" }));
    said.add_css_class("title-4");
    let state = gtk::Label::new(Some(match (reading.done_today, reading.streak) {
        (true, _) => "Today's reading is done",
        (false, 0) => "Read today to begin a run",
        (false, _) => "Read today to keep it going",
    }));
    state.add_css_class("dim-label");
    state.set_margin_top(8);
    let longest = gtk::Label::new(Some(&format!(
        "Longest run: {} {}",
        reading.longest,
        if reading.longest == 1 { "day" } else { "days" }
    )));
    longest.add_css_class("dim-label");
    for label in [&count, &said, &state, &longest] {
        inside.append(label);
    }
    let card = card(&inside);
    card.set_size_request(260, -1);
    card.set_valign(gtk::Align::Start);
    card.set_margin_top(22);
    card
}

/// How many weeks the year's reading is shown over, and how big a day of it
/// may be drawn.
const HEAT_WEEKS: i64 = 53;
const HEAT_CELL: f64 = 22.0;
const HEAT_LEFT: f64 = 34.0;
const HEAT_TOP: f64 = 18.0;

/// The verses read on each day of the last year: a square for a day, a
/// column for a week, and the more read the deeper the square.
fn heat(verses: &std::collections::HashMap<String, u32>) -> gtk::Box {
    use crate::sermons::{day_of, read_day, today, weekday, MONTHS};
    let now = today();
    let first = now - weekday(now) as i64 - (HEAT_WEEKS - 1) * 7;
    let days: Rc<std::collections::HashMap<i64, u32>> = Rc::new(
        verses
            .iter()
            .filter_map(|(date, count)| Some((read_day(date)?, *count)))
            .filter(|(day, _)| *day >= first && *day <= now)
            .collect(),
    );
    let total: u32 = days.values().sum();
    let most = days.values().copied().max().unwrap_or(0).max(1);

    let inside = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let caption = gtk::Label::new(Some(&format!(
        "{} {} read in the last year",
        crate::passage::thousands(total as usize),
        if total == 1 { "verse" } else { "verses" }
    )));
    caption.set_halign(gtk::Align::Start);
    caption.add_css_class("heading");
    inside.append(&caption);

    let area = gtk::DrawingArea::new();
    area.set_hexpand(true);
    area.set_content_height((HEAT_TOP + 7.0 * HEAT_CELL) as i32 + 2);
    let step = |w: f64| ((w - HEAT_LEFT) / HEAT_WEEKS as f64).floor().clamp(6.0, HEAT_CELL);
    {
        let days = days.clone();
        area.set_draw_func(move |area, cr, w, _h| {
            let step = step(w as f64);
            let gap = (step * 0.14).max(1.5);
            let fg = area.color();
            let ink = |alpha: f64| cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, alpha);
            let words = |text: &str, x: f64, y: f64| {
                let layout = pangocairo::functions::create_layout(cr);
                let mut font = gtk::pango::FontDescription::new();
                font.set_family("sans");
                font.set_absolute_size(10.5 * gtk::pango::SCALE as f64);
                layout.set_font_description(Some(&font));
                layout.set_text(text);
                cr.move_to(x, y);
                pangocairo::functions::show_layout(cr, &layout);
            };
            ink(0.6);
            for (row, name) in [(1.0, "Mon"), (3.0, "Wed"), (5.0, "Fri")] {
                words(name, 0.0, HEAT_TOP + row * step + (step - 14.0) / 2.0);
            }
            for week in 0..HEAT_WEEKS {
                let x = HEAT_LEFT + week as f64 * step;
                for day in 0..7 {
                    let date = first + week * 7 + day;
                    if date > now {
                        continue;
                    }
                    // A month is named over the week its first day falls in.
                    let (_, month, of_month) = day_of(date);
                    if of_month == 1 {
                        ink(0.6);
                        words(&MONTHS[month as usize - 1][..3], x, 0.0);
                    }
                    match days.get(&date) {
                        Some(count) => {
                            let depth = 0.35 + 0.65 * (*count as f64 / most as f64).min(1.0);
                            cr.set_source_rgba(0.20, 0.66, 0.48, depth);
                        }
                        None => ink(0.08),
                    }
                    cr.rectangle(x, HEAT_TOP + day as f64 * step, step - gap, step - gap);
                    let _ = cr.fill();
                }
            }
        });
    }
    // Pointing at a day says which it is and what was read on it.
    area.set_has_tooltip(true);
    area.connect_query_tooltip(move |area, x, y, _, tip| {
        let step = step(area.width() as f64);
        let (week, day) = (((x as f64 - HEAT_LEFT) / step).floor() as i64, ((y as f64 - HEAT_TOP) / step).floor() as i64);
        if !(0..HEAT_WEEKS).contains(&week) || !(0..7).contains(&day) {
            return false;
        }
        let date = first + week * 7 + day;
        if date > now {
            return false;
        }
        let (year, month, of_month) = day_of(date);
        let count = days.get(&date).copied().unwrap_or(0);
        tip.set_text(Some(&format!(
            "{} {of_month}, {year}: {}",
            MONTHS[month as usize - 1],
            match count {
                0 => "nothing read".to_string(),
                1 => "1 verse".to_string(),
                n => format!("{n} verses"),
            }
        )));
        true
    });
    inside.append(&area);
    let card = card(&inside);
    card.set_margin_top(18);
    card
}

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
}
