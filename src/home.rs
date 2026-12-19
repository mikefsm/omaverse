//! The page the program opens on: what there is to do today.
//!
//! Three things are worth saying before anything is opened. What the reading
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
        let clamp = adw::Clamp::builder().maximum_size(680).child(&column).build();
        clamp.set_margin_top(36);
        clamp.set_margin_bottom(36);
        clamp.set_margin_start(24);
        clamp.set_margin_end(24);
        let root = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build();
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

    /// Set the page out as things now stand.
    pub fn fill(&self, page: &Page, today: &str) {
        let said = glib::DateTime::now_local().ok().and_then(|now| now.format("%A, %-e %B %Y").ok());
        self.day.set_text(said.as_deref().unwrap_or(today));
        while let Some(child) = self.body.first_child() {
            self.body.remove(&child);
        }

        // ---- reading -------------------------------------------------------
        self.body.append(&heading("Reading"));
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
                self.body.append(&summary);
                self.body.append(&bar);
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
                    self.body.append(&next);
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
                self.body.append(&none);
                let make = self.button("Make a reading plan", Ask::Plan);
                make.add_css_class("suggested-action");
                buttons.append(&make);
            }
        }
        buttons.append(&self.button("Read where I left off", Ask::Read));
        self.body.append(&buttons);

        // ---- sermons coming ------------------------------------------------
        if !page.coming.is_empty() {
            self.body.append(&heading("Coming up"));
            let coming = list();
            for sermon in &page.coming {
                let when = say_day(today, &sermon.date);
                let detail = match sermon.detail.is_empty() {
                    true => when,
                    false => format!("{when}  ·  {}", sermon.detail),
                };
                coming.append(&self.row(&sermon.what, &detail, Ask::Open(sermon.open.clone())));
            }
            self.body.append(&coming);
        }

        // ---- what was being worked on --------------------------------------
        self.body.append(&heading("Carry on"));
        if page.recent.is_empty() {
            let none = gtk::Label::new(Some("Nothing has been opened yet. Pick a document from the Library, or start one."));
            none.set_halign(gtk::Align::Start);
            none.set_wrap(true);
            none.set_xalign(0.0);
            none.add_css_class("dim-label");
            self.body.append(&none);
        } else {
            let recent = list();
            for document in &page.recent {
                recent.append(&self.row(&document.title, &document.detail, Ask::Open(document.path.clone())));
            }
            self.body.append(&recent);
        }
        let start = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        start.set_margin_top(8);
        start.append(&self.button("New outline", Ask::NewOutline));
        self.body.append(&start);
    }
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
