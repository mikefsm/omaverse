//! The sermon manager: every sermon and the day it is for, a year at a time.
//!
//! Most sermons are a passage in the Library, and their days are the ones
//! written in the passage's own details. The rest -- a guest in the pulpit, a
//! funeral, a Sunday whose text has not been chosen -- have no folder, and are
//! kept together in one small file beside the reading plan, so that they
//! travel with the Library as everything else does.
//!
//! The year is shown two ways, after the sermon manager in Logos: as a table
//! with a line for every week, the empty ones included, since an empty week
//! is what planning is about; and as a wheel, the year laid round a circle
//! with each series an arc along it.

use crate::library;
use crate::passage;
use gtk4 as gtk;
use gtk4::gio;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use libadwaita as adw;
use libadwaita::prelude::*;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::rc::Rc;

// ---- days ----------------------------------------------------------------

/// A day as a count of days, so that days can be added to and compared.
pub fn day_number(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let shifted = (month as i64 + 9) % 12;
    let of_year = (153 * shifted + 2) / 5 + day as i64 - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// The year, month and day a count of days comes to.
pub fn day_of(number: i64) -> (i64, u32, u32) {
    let z = number + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = (of_year - (153 * shifted + 2) / 5 + 1) as u32;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 } as u32;
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

/// The day of the week, Sunday being nought.
pub fn weekday(number: i64) -> usize {
    (number + 4).rem_euclid(7) as usize
}

/// Read `2026-12-20`.
pub fn read_day(date: &str) -> Option<i64> {
    let mut parts = date.trim().split('-').map(|n| n.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| day_number(year, month as u32, day as u32))
}

pub fn write_day(number: i64) -> String {
    let (year, month, day) = day_of(number);
    format!("{year:04}-{month:02}-{day:02}")
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
    "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// The Sunday each week of a year begins on. The first may fall in the year
/// before, and the last may run into the year after.
fn weeks_of(year: i64) -> Vec<i64> {
    let first = day_number(year, 1, 1);
    let last = day_number(year, 12, 31);
    let mut start = first - weekday(first) as i64;
    let mut out = Vec::new();
    while start <= last {
        out.push(start);
        start += 7;
    }
    out
}

/// A week as it is named in the table: `Dec 20–26`, `Dec 27–Jan 2`.
fn week_label(start: i64) -> String {
    let (_, m1, d1) = day_of(start);
    let (_, m2, d2) = day_of(start + 6);
    let short = |m: u32| &MONTHS[m as usize - 1][..3];
    if m1 == m2 {
        format!("{} {d1}–{d2}", short(m1))
    } else {
        format!("{} {d1}–{} {d2}", short(m1), short(m2))
    }
}

/// A day as it is shown in the table: `Sun, Dec 20`.
fn day_label(number: i64) -> String {
    let (_, month, day) = day_of(number);
    format!("{}, {} {day}", &WEEKDAYS[weekday(number)][..3], &MONTHS[month as usize - 1][..3])
}

pub fn today() -> i64 {
    glib::DateTime::now_local()
        .map(|now| day_number(now.year() as i64, now.month() as u32, now.day_of_month() as u32))
        .unwrap_or(0)
}

// ---- what is kept --------------------------------------------------------

/// A sermon that is not a passage in the Library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The day, as `2026-12-20`; empty while it has none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// What kind of teaching it is, where it is not a sermon.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub form: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub passage: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub series: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub speaker: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub place: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ot_reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub nt_reading: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    #[serde(default, rename = "sermon")]
    sermons: Vec<Entry>,
}

fn file(library: &Path) -> PathBuf {
    crate::reading::folder(library).join("sermons.toml")
}

fn load(library: &Path) -> Vec<Entry> {
    std::fs::read_to_string(file(library))
        .ok()
        .and_then(|text| toml::from_str::<Kept>(&text).ok())
        .map(|kept| kept.sermons)
        .unwrap_or_default()
}

fn save(library: &Path, sermons: &[Entry]) -> std::io::Result<()> {
    let text = toml::to_string_pretty(&Kept { sermons: sermons.to_vec() }).unwrap_or_default();
    crate::atomic_write(&file(library), text.as_bytes())
}

// ---- what is shown -------------------------------------------------------

/// Where a line of the table comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
enum From {
    /// A passage in the Library, by its folder.
    Passage(PathBuf),
    /// One of the sermons kept here, by its place among them.
    Own(usize),
    /// A week with nothing in it yet.
    Open,
}

/// A line of the table: a sermon on a day, or a week that has none.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    /// The week it falls in, by its Sunday; none while it has no day.
    week: Option<i64>,
    /// Whether it is the first line of its week, which is the one that says
    /// which week it is.
    first: bool,
    day: Option<i64>,
    /// What kind of teaching it is: a sermon, a study.
    kind: String,
    title: String,
    series: String,
    passage: String,
    readings: String,
    speaker: String,
    place: String,
    tags: String,
    /// How many words of it are written, where it has a page to be written
    /// on, and how many it is meant to come to, where that has been said.
    words: Option<usize>,
    goal: Option<u32>,
    from: From,
}

/// How far along a sermon is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Its day is past.
    Preached,
    /// It has come to its length.
    Ready,
    /// This much of its length is written, in hundredths.
    Writing(u8),
    /// It has words but no length to measure them against.
    Words(usize),
    NotBegun,
    /// It has no page in the Library, so there is nothing to count.
    Unknown,
}

/// Called with the day of a week that is to be planned.
type OnPlan = Rc<RefCell<Option<Box<dyn Fn(i64)>>>>;

/// A sermon's standing, from its day, its words and its length. A week with
/// nothing in it has none.
fn status(row: &Row, today: i64) -> Option<Status> {
    if row.from == From::Open {
        return None;
    }
    if row.day.is_some_and(|day| day < today) {
        return Some(Status::Preached);
    }
    Some(match (row.words, row.goal) {
        (None, _) => Status::Unknown,
        (Some(0), _) => Status::NotBegun,
        (Some(words), Some(goal)) if goal > 0 && words >= goal as usize => Status::Ready,
        (Some(words), Some(goal)) if goal > 0 => Status::Writing((words * 100 / goal as usize).min(99) as u8),
        (Some(words), _) => Status::Words(words),
    })
}

fn join(parts: &[&str], with: &str) -> String {
    parts.iter().filter(|p| !p.trim().is_empty()).copied().collect::<Vec<_>>().join(with)
}

/// Every sermon there is, each on each of its days, whatever the year.
fn sermons(groups: &[library::Group], own: &[Entry]) -> Vec<Row> {
    let mut out = Vec::new();
    for group in groups {
        for worked in &group.passages {
            let p = &worked.passage;
            let row = Row {
                week: None,
                first: false,
                day: None,
                kind: p.form().to_string(),
                title: p.title.clone().unwrap_or_default(),
                series: p.series.clone().unwrap_or_default(),
                passage: p.reference.clone(),
                readings: join(
                    &[p.ot_reading.as_deref().unwrap_or(""), p.nt_reading.as_deref().unwrap_or("")],
                    "; ",
                ),
                speaker: String::new(),
                place: String::new(),
                tags: p.tags.join(", "),
                words: Some(
                    std::fs::read_to_string(worked.dir.join(p.main_name()))
                        .map(|text| crate::writer::word_count(&text))
                        .unwrap_or(0),
                ),
                goal: p.word_goal,
                from: From::Passage(worked.dir.clone()),
            };
            if p.preached.is_empty() {
                out.push(row);
                continue;
            }
            for preached in &p.preached {
                out.push(Row {
                    day: read_day(&preached.date),
                    place: preached.place.clone().unwrap_or_default(),
                    ..row.clone()
                });
            }
        }
    }
    for (n, entry) in own.iter().enumerate() {
        out.push(Row {
            week: None,
            first: false,
            day: read_day(&entry.date),
            kind: passage::read_form(&entry.form).unwrap_or_else(|| passage::SERMON.to_string()),
            title: entry.title.clone(),
            series: entry.series.clone(),
            passage: entry.passage.clone(),
            readings: join(&[&entry.ot_reading, &entry.nt_reading], "; "),
            speaker: entry.speaker.clone(),
            place: entry.place.clone(),
            tags: entry.tags.join(", "),
            words: None,
            goal: None,
            from: From::Own(n),
        });
    }
    out
}

/// The kinds there are among these, sermons first and the rest by name.
fn kinds_of(all: &[Row]) -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    for row in all {
        if row.kind != passage::SERMON && !kinds.contains(&row.kind) {
            kinds.push(row.kind.clone());
        }
    }
    kinds.sort_by_key(|k| k.to_lowercase());
    kinds.insert(0, passage::SERMON.to_string());
    kinds
}

/// Only what is of one kind, or everything where none is asked for.
fn of_kind(all: &[Row], kind: Option<&str>) -> Vec<Row> {
    all.iter().filter(|row| kind.is_none_or(|k| row.kind == k)).cloned().collect()
}

/// A way to say what kind of teaching something is: the kinds offered, those
/// already in use, and room to type another. Returns the widget, and how to
/// read what was chosen.
pub fn kind_picker(current: &str, in_use: &[String]) -> (gtk::Box, impl Fn() -> String + Clone) {
    let mut kinds: Vec<String> = passage::FORMS.iter().map(|f| f.to_string()).collect();
    for kind in in_use.iter().chain(std::iter::once(&current.to_string())) {
        if !kind.trim().is_empty() && !kinds.iter().any(|k| k.eq_ignore_ascii_case(kind)) {
            kinds.push(kind.clone());
        }
    }
    let other = kinds.len() as u32;
    let mut shown: Vec<&str> = kinds.iter().map(|k| k.as_str()).collect();
    shown.push("Another kind…");
    let pick = gtk::DropDown::from_strings(&shown);
    pick.set_selected(kinds.iter().position(|k| k.eq_ignore_ascii_case(current)).unwrap_or(0) as u32);
    pick.set_hexpand(true);
    let typed = gtk::Entry::builder()
        .placeholder_text("What kind — Sunday school, a devotional")
        .hexpand(true)
        .visible(false)
        .build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    line.append(&pick);
    line.append(&typed);
    {
        let typed = typed.clone();
        pick.connect_selected_notify(move |pick| {
            let own = pick.selected() == other;
            typed.set_visible(own);
            if own {
                typed.grab_focus();
            }
        });
    }
    let read = move || match pick.selected() {
        at if at == other => typed.text().trim().to_string(),
        at => kinds.get(at as usize).cloned().unwrap_or_default(),
    };
    (line, read)
}

/// A year's table: its weeks in order, each with its sermons or standing
/// open, and after them the sermons that have no day yet.
fn year_table(all: &[Row], year: i64) -> Vec<Row> {
    let in_year = |day: i64| day_of(day).0 == year;
    let mut out = Vec::new();
    for start in weeks_of(year) {
        let mut week: Vec<Row> = all
            .iter()
            .filter(|row| row.day.is_some_and(|day| day >= start && day < start + 7 && in_year(day)))
            .cloned()
            .collect();
        week.sort_by_key(|row| row.day);
        if week.is_empty() {
            // Open on its Sunday, or on the year's first day where the
            // Sunday belongs to the year before.
            let day = (start..start + 7).find(|day| in_year(*day));
            week.push(Row {
                week: None,
                first: false,
                day,
                kind: String::new(),
                title: String::new(),
                series: String::new(),
                passage: String::new(),
                readings: String::new(),
                speaker: String::new(),
                place: String::new(),
                tags: String::new(),
                words: None,
                goal: None,
                from: From::Open,
            });
        }
        for (n, mut row) in week.into_iter().enumerate() {
            row.week = Some(start);
            row.first = n == 0;
            out.push(row);
        }
    }
    let mut waiting: Vec<Row> = all.iter().filter(|row| row.day.is_none()).cloned().collect();
    for (n, row) in waiting.iter_mut().enumerate() {
        row.first = n == 0;
    }
    out.extend(waiting);
    out
}

/// A click on the wheel gives it the keys.
fn click_focus(wheel: &gtk::DrawingArea) {
    let click = gtk::GestureClick::new();
    let area = wheel.clone();
    click.connect_pressed(move |_, _, _, _| {
        area.grab_focus();
    });
    wheel.add_controller(click);
}

/// The series of the year, the one with most sermons first.
fn series_of(rows: &[Row]) -> Vec<(String, usize)> {
    let mut series: Vec<(String, usize)> = Vec::new();
    for row in rows.iter().filter(|row| row.week.is_some() && row.from != From::Open && !row.series.is_empty()) {
        match series.iter_mut().find(|(name, _)| *name == row.series) {
            Some((_, count)) => *count += 1,
            None => series.push((row.series.clone(), 1)),
        }
    }
    series.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    series
}

/// The theme's colours for the series, in the order they are given out, and
/// the fixed ones where the theme cannot be asked.
fn series_colours(area: &gtk::DrawingArea) -> Vec<(f64, f64, f64)> {
    #[allow(deprecated)]
    let context = area.style_context();
    let found: Vec<(f64, f64, f64)> = ["oma_blue", "oma_purple", "oma_green", "oma_orange", "oma_cyan", "oma_amber"]
        .iter()
        .filter_map(|name| {
            #[allow(deprecated)]
            let colour = context.lookup_color(name)?;
            Some((colour.red() as f64, colour.green() as f64, colour.blue() as f64))
        })
        .collect();
    if found.len() == COLOURS.len() {
        found
    } else {
        COLOURS.to_vec()
    }
}

/// One of the theme's colours, or this one where the theme cannot be asked.
fn theme_colour(area: &gtk::DrawingArea, name: &str, or: (f64, f64, f64)) -> (f64, f64, f64) {
    #[allow(deprecated)]
    let found = area.style_context().lookup_color(name);
    found.map_or(or, |c| (c.red() as f64, c.green() as f64, c.blue() as f64))
}

/// A standing in words, and how it is dressed.
fn said_status(standing: Option<Status>) -> (String, &'static str) {
    match standing {
        None => (String::new(), ""),
        Some(Status::Preached) => ("Preached".to_string(), "oma-pill quiet"),
        Some(Status::Ready) => ("✓ Ready".to_string(), "oma-pill green"),
        Some(Status::Writing(percent)) => (format!("{percent}%"), "oma-figures"),
        Some(Status::Words(words)) => (format!("{words} words"), "oma-figures"),
        Some(Status::NotBegun) => ("Not begun".to_string(), "oma-pill cyan"),
        Some(Status::Unknown) => ("—".to_string(), "oma-figures"),
    }
}

/// The counts at the foot: what has been preached this year, what is still
/// to come, and how many of the next eight Sundays' weeks have nothing.
fn foot_counts(all: &[Row], now: i64) -> String {
    let year = day_of(now).0;
    let preached = all.iter().filter(|row| row.day.is_some_and(|day| day < now && day_of(day).0 == year)).count();
    let coming = all.iter().filter(|row| row.day.is_some_and(|day| day >= now)).count();
    let week = now - weekday(now) as i64;
    let open = (0..8)
        .map(|n| week + 7 * n)
        .filter(|start| !all.iter().any(|row| row.day.is_some_and(|day| day >= *start && day < start + 7)))
        .count();
    format!("{preached} preached this year · {coming} coming · {open} of the next 8 weeks unplanned")
}

// ---- the page ------------------------------------------------------------

/// What the manager asks of the window.
pub enum Ask {
    /// Show the details of the passage in this folder, to be changed.
    Details(PathBuf),
    /// Open the sermon of the passage in this folder.
    Open(PathBuf),
    /// Begin a sermon or a study in the Library.
    New,
    /// Give this one, kept in the manager alone, a place in the Library.
    Adopt(Box<Entry>),
}

struct Inner {
    root: gtk::Box,
    library: RefCell<PathBuf>,
    year: Cell<i64>,
    /// Whether a year has been chosen yet: until one is, it is this year.
    settled: Cell<bool>,
    rows: RefCell<Vec<Row>>,
    weeks: RefCell<Vec<i64>>,
    own: RefCell<Vec<Entry>>,
    /// The kind being shown alone, if one is.
    only: RefCell<Option<String>>,
    /// The kinds the filter offers, after "Everything".
    kinds: RefCell<Vec<String>>,
    filter: gtk::DropDown,
    /// Whether the filter is being filled, not chosen from.
    filling: Cell<bool>,
    store: gio::ListStore,
    selection: gtk::SingleSelection,
    table: gtk::ColumnView,
    wheel: gtk::DrawingArea,
    /// The week of the wheel the pointer is over.
    hover: Cell<Option<usize>>,
    year_label: gtk::Label,
    open_btn: gtk::Button,
    details_btn: gtk::Button,
    /// Beside the table: what is picked, said in full.
    detail: gtk::Box,
    /// What the wheel's rings and colours are, shown with the wheel.
    legend: gtk::Box,
    plan_btn: gtk::Button,
    /// The counts at the foot.
    counts: gtk::Label,
    /// What a week's own "Plan" button asks, with the week's day.
    on_plan: OnPlan,
    ask: RefCell<Option<Box<dyn Fn(Ask)>>>,
}

pub struct Sermons {
    pub root: gtk::Box,
    inner: Rc<Inner>,
}

/// A column of the table, showing one thing about each line.
fn column(title: &str, wide: bool, strong: bool, show: fn(&Row) -> String) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let label = gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
        if strong {
            label.add_css_class("oma-passage");
        }
        item.set_child(Some(&label));
    });
    factory.connect_bind(move |_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let Some(label) = item.child().and_downcast::<gtk::Label>() else { return };
        let Some(held) = item.item().and_downcast::<glib::BoxedAnyObject>() else { return };
        let row = held.borrow::<Row>();
        let text = show(&row);
        label.set_tooltip_text(Some(&text).filter(|t| !t.is_empty()).map(|t| t.as_str()));
        label.set_text(&text);
        if row.from == From::Open {
            label.add_css_class("oma-sub");
        } else {
            label.remove_css_class("oma-sub");
        }
        // The first week of a month stands out from the rest of it, so the
        // months can be told apart down the column.
        if strong && row.first && row.week.is_some_and(|week| day_of(week).2 <= 7) {
            label.add_css_class("oma-monthstart");
        } else {
            label.remove_css_class("oma-monthstart");
        }
        // This week's line is marked at its edge.
        let now = today();
        if strong && row.week == Some(now - weekday(now) as i64) {
            label.add_css_class("oma-thisweek");
        } else {
            label.remove_css_class("oma-thisweek");
        }
    });
    let column = gtk::ColumnViewColumn::new(Some(title), Some(factory));
    column.set_resizable(true);
    column.set_expand(wide);
    // Wide enough for what it holds, and no wider than the page can spare.
    column.set_fixed_width(match title {
        "Week" => 106,
        "Day" => 98,
        "Series" => 76,
        "Passage" => 88,
        _ => -1,
    });
    column
}

impl Sermons {
    pub fn new() -> Sermons {
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let selection = gtk::SingleSelection::new(Some(store.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let table = gtk::ColumnView::new(Some(selection.clone()));
        table.set_show_row_separators(true);
        table.add_css_class("oma-sermons");
        table.append_column(&column("Week", false, true, |row| match (row.first, row.week, row.day) {
            // The first week of a month says which month it is.
            (true, Some(week), _) => week_label(week),
            (true, None, None) => "No day yet".to_string(),
            _ => String::new(),
        }));
        table.append_column(&column("Day", false, false, |row| row.day.map(day_label).unwrap_or_default()));

        // The title, with what kind of teaching it is where that is not a
        // sermon, and for a week with nothing in it a way to plan it.
        let on_plan: OnPlan = Rc::new(RefCell::new(None));
        let factory = gtk::SignalListItemFactory::new();
        {
            let on_plan = on_plan.clone();
            factory.connect_setup(move |_, item| {
                let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
                let title = gtk::Label::builder().xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
                let kind = gtk::Label::new(None);
                kind.add_css_class("oma-pill");
                kind.add_css_class("purple");
                kind.set_valign(gtk::Align::Center);
                let plan = gtk::Button::with_label("+ Plan");
                plan.add_css_class("oma-ghost");
                plan.set_valign(gtk::Align::Center);
                plan.set_tooltip_text(Some("Plan a sermon or a study for this week"));
                let on_plan = on_plan.clone();
                plan.connect_clicked(move |button| {
                    let day = button.widget_name().parse::<i64>().ok();
                    if let (Some(day), Some(f)) = (day, on_plan.borrow().as_ref()) {
                        f(day);
                    }
                });
                let cell = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                cell.append(&title);
                cell.append(&kind);
                cell.append(&plan);
                item.set_child(Some(&cell));
            });
        }
        factory.connect_bind(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let Some(cell) = item.child() else { return };
            let Some(held) = item.item().and_downcast::<glib::BoxedAnyObject>() else { return };
            let row = held.borrow::<Row>();
            let (Some(title), Some(plan)) = (cell.first_child(), cell.last_child()) else { return };
            let Some(kind) = title.next_sibling() else { return };
            let (Some(title), Some(kind)) = (title.downcast_ref::<gtk::Label>(), kind.downcast_ref::<gtk::Label>())
            else {
                return;
            };
            let open = row.from == From::Open;
            let said = match row.from {
                From::Open => "Nothing planned".to_string(),
                _ if row.title.is_empty() => "Untitled".to_string(),
                _ => row.title.clone(),
            };
            title.set_text(&said);
            title.set_tooltip_text(Some(&said));
            if open {
                title.remove_css_class("oma-passage");
                title.add_css_class("oma-sub");
                title.add_css_class("oma-small");
            } else {
                title.add_css_class("oma-passage");
                title.remove_css_class("oma-sub");
                title.remove_css_class("oma-small");
            }
            kind.set_text(&row.kind);
            kind.set_visible(!open && row.kind != passage::SERMON);
            plan.set_visible(open && row.day.is_some());
            plan.set_widget_name(&row.day.map(|d| d.to_string()).unwrap_or_default());
        });
        let title_column = gtk::ColumnViewColumn::new(Some("Title"), Some(factory));
        title_column.set_resizable(true);
        title_column.set_expand(true);
        table.append_column(&title_column);
        table.append_column(&column("Series", false, false, |row| row.series.clone()));
        table.append_column(&column("Passage", false, false, |row| row.passage.clone()));

        // How far along it is: a bar while it is being written, and words
        // for the rest.
        let factory = gtk::SignalListItemFactory::new();
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let bar = gtk::ProgressBar::new();
            bar.add_css_class("oma-meter");
            bar.add_css_class("amber");
            bar.set_valign(gtk::Align::Center);
            bar.set_size_request(44, -1);
            let said = gtk::Label::new(None);
            said.set_valign(gtk::Align::Center);
            let cell = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            cell.append(&bar);
            cell.append(&said);
            item.set_child(Some(&cell));
        });
        factory.connect_bind(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
            let Some(cell) = item.child() else { return };
            let Some(held) = item.item().and_downcast::<glib::BoxedAnyObject>() else { return };
            let row = held.borrow::<Row>();
            let (Some(bar), Some(said)) = (cell.first_child(), cell.last_child()) else { return };
            let (Some(bar), Some(said)) = (bar.downcast_ref::<gtk::ProgressBar>(), said.downcast_ref::<gtk::Label>())
            else {
                return;
            };
            let standing = status(&row, today());
            let (text, class) = said_status(standing);
            for class in ["oma-pill", "green", "quiet", "cyan", "oma-figures"] {
                said.remove_css_class(class);
            }
            for part in class.split_whitespace() {
                said.add_css_class(part);
            }
            said.set_text(&text);
            said.set_visible(!text.is_empty());
            match standing {
                Some(Status::Writing(percent)) => {
                    bar.set_fraction(percent as f64 / 100.0);
                    bar.set_visible(true);
                }
                _ => bar.set_visible(false),
            }
        });
        let status_column = gtk::ColumnViewColumn::new(Some("Status"), Some(factory));
        status_column.set_resizable(true);
        status_column.set_fixed_width(92);
        table.append_column(&status_column);
                let table_scroll = gtk::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&table).build();

        let wheel = gtk::DrawingArea::builder().vexpand(true).hexpand(true).build();
        wheel.set_content_width(360);
        wheel.set_content_height(360);
        // It takes the keys, and shows that it has them.
        wheel.set_focusable(true);
        wheel.add_css_class("oma-wheel");
        wheel.set_tooltip_text(Some("Click a week to pick it, twice to open it. The arrow keys go week to week, and Enter opens"));

        let views = gtk::Stack::new();
        views.add_named(&table_scroll, Some("table"));
        views.add_named(&wheel, Some("wheel"));

        // Above them: the year, the choice between the two, and what can be
        // done with the sermon that is picked.
        // Beside either: what is picked, in full, and what can be done with it.
        let detail = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let plan_btn = gtk::Button::with_label("Plan this week");
        plan_btn.add_css_class("oma-secondary");
        plan_btn.set_tooltip_text(Some("Put a sermon or a study on this week"));
        let side = gtk::Box::new(gtk::Orientation::Vertical, 8);
        side.add_css_class("oma-side");
        side.append(&detail);
        let side_scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&side)
            .build();
        side_scroll.set_size_request(244, -1);
        // What is in it may ask for room; the pane does not.
        side_scroll.set_hexpand(false);

        let earlier = gtk::Button::from_icon_name("go-previous-symbolic");
        earlier.set_tooltip_text(Some("The year before"));
        let later = gtk::Button::from_icon_name("go-next-symbolic");
        later.set_tooltip_text(Some("The year after"));
        let year_label = gtk::Label::new(None);
        year_label.add_css_class("heading");
        year_label.set_width_chars(5);
        let as_table = gtk::ToggleButton::with_label("Table");
        as_table.set_active(true);
        let as_wheel = gtk::ToggleButton::with_label("Wheel");
        as_wheel.set_group(Some(&as_table));
        let which = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        which.add_css_class("linked");
        which.append(&as_table);
        which.append(&as_wheel);
        let space = gtk::Box::builder().hexpand(true).build();
        let filter = gtk::DropDown::from_strings(&["Everything"]);
        filter.set_tooltip_text(Some("Show everything, or one kind alone. A week stands open when it has none of what is shown"));
        filter.set_margin_start(12);
        let open_btn = gtk::Button::with_label("Keep writing");
        open_btn.add_css_class("oma-secondary");
        open_btn.set_tooltip_text(Some("Open the sermon or study that is picked, to write it"));
        let new_btn = gtk::Button::with_label("New sermon or study");
        new_btn.set_tooltip_text(Some("Begin a sermon or a study in the Library, with a page to write it on"));
        let details_btn = gtk::Button::with_label("Details");
        details_btn.add_css_class("oma-plain");
        details_btn.set_tooltip_text(Some("Its day, series, readings and the rest (Enter)"));
        side.append(&open_btn);
        side.append(&details_btn);
        side.append(&plan_btn);
        // With the wheel: what its rings are, and which colour is which.
        let legend = gtk::Box::new(gtk::Orientation::Vertical, 4);
        legend.set_margin_top(14);
        legend.set_visible(false);
        side.append(&legend);
        let this_week = gtk::Button::from_icon_name("go-jump-symbolic");
        this_week.set_tooltip_text(Some("Jump to this week"));
        for button in [&earlier, &later, &this_week] {
            button.add_css_class("oma-narrow");
        }
        let add_btn = gtk::Button::with_label("Add to the calendar");
        add_btn.set_tooltip_text(Some("A sermon or study that has no place in the Library: a guest, a funeral, a week not yet chosen"));
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        bar.add_css_class("oma-bar");
        bar.append(&earlier);
        bar.append(&year_label);
        bar.append(&later);
        bar.append(&which);
        bar.append(&filter);
        bar.append(&this_week);
        bar.append(&space);
        bar.append(&add_btn);
        bar.append(&new_btn);
        add_btn.add_css_class("oma-plain");
        new_btn.add_css_class("oma-primary");
        which.set_margin_start(8);
        filter.set_margin_start(4);
        let bar_scroll = gtk::ScrolledWindow::builder().vscrollbar_policy(gtk::PolicyType::Never).child(&bar).build();

        let counts = gtk::Label::new(None);
        counts.set_hexpand(true);
        counts.set_halign(gtk::Align::Start);
        counts.set_ellipsize(pango::EllipsizeMode::End);
        let foot = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        foot.add_css_class("oma-status");
        foot.append(&counts);

        let middle = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        middle.set_vexpand(true);
        middle.append(&views);
        middle.append(&side_scroll);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
        body.append(&bar_scroll);
        body.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        body.append(&middle);
        body.append(&foot);
        // In a narrow window the table has the width to itself.
        let bin = adw::BreakpointBin::builder().child(&body).vexpand(true).build();
        bin.set_size_request(340, 300);
        let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
            adw::BreakpointConditionLengthType::MaxWidth,
            720.0,
            adw::LengthUnit::Px,
        ));
        narrow.add_setter(&side_scroll, "visible", Some(&false.to_value()));
        bin.add_breakpoint(narrow);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bin);

        let inner = Rc::new(Inner {
            root: root.clone(),
            library: RefCell::new(PathBuf::new()),
            year: Cell::new(day_of(today()).0),
            settled: Cell::new(false),
            rows: RefCell::new(Vec::new()),
            weeks: RefCell::new(Vec::new()),
            own: RefCell::new(Vec::new()),
            only: RefCell::new(None),
            kinds: RefCell::new(Vec::new()),
            filter: filter.clone(),
            filling: Cell::new(false),
            store,
            selection: selection.clone(),
            table: table.clone(),
            wheel: wheel.clone(),
            hover: Cell::new(None),
            year_label,
            open_btn: open_btn.clone(),
            details_btn: details_btn.clone(),
            detail,
            legend: legend.clone(),
            plan_btn: plan_btn.clone(),
            counts,
            on_plan: on_plan.clone(),
            ask: RefCell::new(None),
        });
        {
            let me = inner.clone();
            *inner.on_plan.borrow_mut() = Some(Box::new(move |day| me.edit(None, Some(day))));
            let me = inner.clone();
            plan_btn.connect_clicked(move |_| {
                if let Some(at) = me.chosen() {
                    me.act(at);
                }
            });
            let me = inner.clone();
            this_week.connect_clicked(move |_| {
                // This week is in this year, whichever is showing.
                let year = day_of(today()).0;
                if me.year.get() != year {
                    me.year.set(year);
                    me.fill();
                }
                me.go_to_today();
            });
        }

        {
            let me = inner.clone();
            earlier.connect_clicked(move |_| me.turn(-1));
            let me = inner.clone();
            later.connect_clicked(move |_| me.turn(1));
            let me = inner.clone();
            new_btn.connect_clicked(move |_| me.say(Ask::New));
            let me = inner.clone();
            filter.connect_selected_notify(move |filter| {
                if me.filling.get() {
                    return;
                }
                let only = match filter.selected() {
                    0 => None,
                    at => me.kinds.borrow().get(at as usize - 1).cloned(),
                };
                *me.only.borrow_mut() = only;
                me.fill();
            });
            let views = views.clone();
            let legend = legend.clone();
            as_wheel.connect_toggled(move |b| {
                views.set_visible_child_name(if b.is_active() { "wheel" } else { "table" });
                legend.set_visible(b.is_active());
            });
        }
        {
            let me = inner.clone();
            selection.connect_selected_notify(move |_| me.picked());
            let me = inner.clone();
            table.connect_activate(move |_, at| me.act(at as usize));
            let me = inner.clone();
            details_btn.connect_clicked(move |_| {
                if let Some(at) = me.chosen() {
                    me.act(at);
                }
            });
            let me = inner.clone();
            open_btn.connect_clicked(move |_| {
                let dir = me.chosen().and_then(|at| match &me.rows.borrow()[at].from {
                    From::Passage(dir) => Some(dir.clone()),
                    _ => None,
                });
                if let Some(dir) = dir {
                    me.say(Ask::Open(dir));
                }
            });
            // A new sermon goes on the day of whatever is picked, if that is
            // an open week, and otherwise has its day still to be given.
            let me = inner.clone();
            add_btn.connect_clicked(move |_| {
                let day = me.chosen().and_then(|at| {
                    let rows = me.rows.borrow();
                    (rows[at].from == From::Open).then_some(rows[at].day).flatten()
                });
                me.edit(None, day);
            });
        }
        {
            let me = inner.clone();
            wheel.set_draw_func(move |area, cr, w, h| me.draw(area, cr, w as f64, h as f64));
            let motion = gtk::EventControllerMotion::new();
            let me = inner.clone();
            motion.connect_motion(move |_, x, y| {
                let over = me.week_at(x, y);
                if me.hover.replace(over) != over {
                    me.wheel.queue_draw();
                }
            });
            let me = inner.clone();
            motion.connect_leave(move |_| {
                if me.hover.replace(None).is_some() {
                    me.wheel.queue_draw();
                }
            });
            wheel.add_controller(motion);
            let click = gtk::GestureClick::new();
            let me = inner.clone();
            click.connect_pressed(move |_, presses, x, y| {
                let Some(week) = me.week_at(x, y) else { return };
                let start = me.weeks.borrow()[week];
                let at = me.rows.borrow().iter().position(|row| row.week == Some(start));
                let Some(at) = at else { return };
                me.selection.set_selected(at as u32);
                if presses == 2 {
                    me.act(at);
                }
            });
            wheel.add_controller(click);
            let me = inner.clone();
            click_focus(&wheel);
            let keys = gtk::EventControllerKey::new();
            keys.connect_key_pressed(move |_, key, _, _| {
                let by: i64 = match key {
                    gtk::gdk::Key::Right | gtk::gdk::Key::Down => 1,
                    gtk::gdk::Key::Left | gtk::gdk::Key::Up => -1,
                    gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter => {
                        if let Some(at) = me.chosen() {
                            me.act(at);
                        }
                        return glib::Propagation::Stop;
                    }
                    _ => return glib::Propagation::Proceed,
                };
                // From the week picked to the one beside it, and from none
                // to the first.
                let weeks = me.weeks.borrow().clone();
                let now = me
                    .chosen()
                    .and_then(|at| me.rows.borrow()[at].week)
                    .and_then(|start| weeks.iter().position(|w| *w == start));
                let to = match now {
                    Some(week) => (week as i64 + by).clamp(0, weeks.len() as i64 - 1) as usize,
                    None => 0,
                };
                let at = weeks.get(to).and_then(|start| me.rows.borrow().iter().position(|row| row.week == Some(*start)));
                if let Some(at) = at {
                    me.selection.set_selected(at as u32);
                }
                glib::Propagation::Stop
            });
            wheel.add_controller(keys);
        }
        inner.picked();
        Sermons { root, inner }
    }

    pub fn set_library(&self, library: &Path) {
        *self.inner.library.borrow_mut() = library.to_path_buf();
    }

    /// Set the page out, on this year the first time, and at this week.
    pub fn show(&self) {
        let first = !self.inner.settled.replace(true);
        self.inner.fill();
        if first || self.inner.chosen().is_none() {
            self.inner.go_to_today();
        }
    }

    /// Set the page out again, something having changed.
    pub fn refresh(&self) {
        self.inner.fill();
    }

    /// Forget one of the sermons kept here alone, it having been given a
    /// place in the Library. Only the first like it goes.
    pub fn forget(&self, entry: &Entry) {
        let library = self.inner.library.borrow().clone();
        let mut all = load(&library);
        if let Some(at) = all.iter().position(|e| e == entry) {
            all.remove(at);
            if let Err(e) = save(&library, &all) {
                eprintln!("omaverse: could not save the sermons: {e}");
            }
        }
        self.inner.fill();
    }

    pub fn connect_ask(&self, f: impl Fn(Ask) + 'static) {
        *self.inner.ask.borrow_mut() = Some(Box::new(f));
    }
}

impl Inner {
    fn say(&self, ask: Ask) {
        if let Some(f) = self.ask.borrow().as_ref() {
            f(ask);
        }
    }

    fn chosen(&self) -> Option<usize> {
        let at = self.selection.selected();
        (at != gtk::INVALID_LIST_POSITION && (at as usize) < self.rows.borrow().len()).then_some(at as usize)
    }

    fn turn(&self, by: i64) {
        self.year.set(self.year.get() + by);
        self.selection.set_selected(gtk::INVALID_LIST_POSITION);
        self.fill();
        self.go_to_today();
    }

    /// Read everything again and set the year out, keeping what was picked.
    fn fill(&self) {
        let library = self.library.borrow().clone();
        let own = load(&library);
        let all = sermons(&library::scan(&library), &own);
        // The filter offers what there is. A kind that has gone -- its last
        // study removed -- stops being asked for.
        let kinds = kinds_of(&all);
        if self.only.borrow().as_ref().is_some_and(|only| !kinds.contains(only)) {
            *self.only.borrow_mut() = None;
        }
        if *self.kinds.borrow() != kinds {
            self.filling.set(true);
            let mut shown = vec!["Everything"];
            shown.extend(kinds.iter().map(|k| k.as_str()));
            self.filter.set_model(Some(&gtk::StringList::new(&shown)));
            *self.kinds.borrow_mut() = kinds.clone();
            self.filling.set(false);
        }
        let at = self.only.borrow().as_ref().and_then(|only| kinds.iter().position(|k| k == only)).map_or(0, |n| n + 1);
        if self.filter.selected() != at as u32 {
            self.filling.set(true);
            self.filter.set_selected(at as u32);
            self.filling.set(false);
        }
        let all = of_kind(&all, self.only.borrow().as_deref());
        let rows = year_table(&all, self.year.get());
        self.counts.set_text(&foot_counts(&all, today()));
        let kept = self.chosen().map(|at| {
            let row = &self.rows.borrow()[at];
            (row.day, row.from.clone())
        });
        *self.own.borrow_mut() = own;
        *self.weeks.borrow_mut() = weeks_of(self.year.get());
        self.year_label.set_text(&self.year.get().to_string());
        self.store.remove_all();
        for row in &rows {
            self.store.append(&glib::BoxedAnyObject::new(row.clone()));
        }
        let again = kept.and_then(|(day, from)| {
            rows.iter()
                .position(|row| row.day == day && row.from == from)
                .or_else(|| rows.iter().position(|row| row.day == day && day.is_some()))
        });
        self.say_legend(&rows);
        *self.rows.borrow_mut() = rows;
        self.selection.set_selected(again.map_or(gtk::INVALID_LIST_POSITION, |at| at as u32));
        self.picked();
        self.wheel.queue_draw();
    }

    /// Say what the wheel's rings and colours are, and say the year in words
    /// for whoever cannot see the wheel.
    fn say_legend(&self, rows: &[Row]) {
        while let Some(child) = self.legend.first_child() {
            self.legend.remove(&child);
        }
        let line = |text: &str, classes: &[&str]| {
            let label = gtk::Label::new(Some(text));
            for class in classes {
                label.add_css_class(class);
            }
            label.set_wrap(true);
            label.set_xalign(0.0);
            label.set_max_width_chars(26);
            label
        };
        self.legend.append(&line("THE WHEEL", &["oma-eyebrow"]));
        self.legend.append(&line(
            "The rim is the months, with this month coloured and a dot at today. The ring inside it is the weeks: \
             coloured where something is planned. Inside that, each series runs in a ring of its own.",
            &["oma-sub", "oma-small"],
        ));
        let series = series_of(rows);
        let colours = series_colours(&self.wheel);
        let planned = self.weeks.borrow().iter().filter(|w| rows.iter().any(|r| r.week == Some(**w) && r.from != From::Open)).count();
        let weeks = self.weeks.borrow().len();
        let key = |colour: Option<(f64, f64, f64)>, name: &str, count: usize| {
            let dot = gtk::DrawingArea::new();
            dot.set_content_width(14);
            dot.set_content_height(14);
            dot.set_valign(gtk::Align::Center);
            dot.set_draw_func(move |area, cr, w, h| {
                match colour {
                    Some((red, green, blue)) => cr.set_source_rgb(red, green, blue),
                    None => {
                        let ink = area.color();
                        cr.set_source_rgba(ink.red() as f64, ink.green() as f64, ink.blue() as f64, 0.2)
                    }
                }
                cr.rectangle(0.0, 0.0, w as f64, h as f64);
                let _ = cr.fill();
            });
            let said = gtk::Label::new(Some(name));
            said.set_hexpand(true);
            said.set_halign(gtk::Align::Start);
            said.set_ellipsize(pango::EllipsizeMode::End);
            said.set_tooltip_text(Some(name));
            let number = gtk::Label::new(Some(&count.to_string()));
            number.add_css_class("oma-figures");
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&dot);
            row.append(&said);
            row.append(&number);
            row
        };
        if !series.is_empty() {
            let head = line("SERIES", &["oma-eyebrow"]);
            head.set_margin_top(8);
            self.legend.append(&head);
        }
        for (at, (name, count)) in series.iter().enumerate() {
            self.legend.append(&key(Some(colours[at % colours.len()]), name, *count));
        }
        self.legend.append(&key(None, "Nothing planned", weeks - planned));

        let mut said = format!("The year {} as a wheel: {planned} of {weeks} weeks planned", self.year.get());
        for (name, count) in &series {
            said.push_str(&format!("; {name}, {count}"));
        }
        self.wheel.update_property(&[gtk::accessible::Property::Label(&said)]);
    }

    /// Pick this week, where the year is this one, and bring it into sight.
    fn go_to_today(&self) {
        let now = today();
        let week = now - weekday(now) as i64;
        let at = self.rows.borrow().iter().position(|row| row.week == Some(week));
        let Some(at) = at else {
            return;
        };
        self.selection.set_selected(at as u32);
        // Once the table has been laid out, which it has not been yet when
        // the page is first shown.
        // The week is brought to the top third of what can be seen: asked
        // for a few lines early, and asked again once the page has its size.
        let lines = self.rows.borrow().len().max(1);
        for wait in [0u64, 250, 900] {
            let table = self.table.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(wait), move || {
                let Some(scroll) = table.parent().and_downcast::<gtk::ScrolledWindow>() else { return };
                let moves = scroll.vadjustment();
                let each = moves.upper() / lines as f64;
                moves.set_value((at.saturating_sub(3) as f64 * each).min(moves.upper() - moves.page_size()).max(0.0));
            });
        }
    }

    /// What is picked has changed: say what can be done with it.
    fn picked(&self) {
        let row = self.chosen().and_then(|at| self.rows.borrow().get(at).cloned());
        let from = row.as_ref().map(|row| row.from.clone());
        self.open_btn.set_visible(matches!(from, Some(From::Passage(_))));
        self.details_btn.set_visible(matches!(from, Some(From::Passage(_) | From::Own(_))));
        self.plan_btn.set_visible(matches!(from, Some(From::Open)));
        self.wheel.queue_draw();

        // What is picked, said in full.
        while let Some(child) = self.detail.first_child() {
            self.detail.remove(&child);
        }
        let line = |text: &str, classes: &[&str]| {
            let label = gtk::Label::new(Some(text));
            for class in classes {
                label.add_css_class(class);
            }
            label.set_wrap(true);
            label.set_wrap_mode(pango::WrapMode::WordChar);
            label.set_xalign(0.0);
            label.set_max_width_chars(26);
            label
        };
        let Some(row) = row else {
            self.detail.append(&line(
                "Pick a week for what is planned in it, how far along it is, and what can be done with it.",
                &["oma-sub"],
            ));
            return;
        };
        let now = today();
        let when = match row.day {
            Some(day) => {
                let (_, month, date) = day_of(day);
                let away = match day - now {
                    0 => "today".to_string(),
                    1 => "tomorrow".to_string(),
                    -1 => "yesterday".to_string(),
                    n if n > 0 => format!("in {n} days"),
                    n => format!("{} days ago", -n),
                };
                format!("{} {date} {} · {away}", WEEKDAYS[weekday(day)], MONTHS[month as usize - 1])
            }
            None => "No day yet".to_string(),
        };
        self.detail.append(&line(&when.to_uppercase(), &["oma-eyebrow"]));
        if row.from == From::Open {
            self.detail.append(&line("Nothing planned", &["oma-side-title"]));
            self.detail.append(&line("An empty week is what planning is about.", &["oma-sub"]));
            return;
        }
        self.detail.append(&line(if row.title.is_empty() { "Untitled" } else { &row.title }, &["title-3"]));
        if !row.passage.is_empty() {
            self.detail.append(&line(&row.passage, &["oma-side-title"]));
        }
        let standing = status(&row, now);
        let (said, class) = said_status(standing);
        let figures = match (row.words, row.goal) {
            (Some(words), Some(goal)) if goal > 0 => format!("{words} / {goal} words"),
            (Some(words), _) => format!("{words} words"),
            (None, _) => "No page in the Library to count".to_string(),
        };
        self.detail.append(&line(&figures, &["oma-figures", "oma-sub"]));
        if let (Some(words), Some(goal)) = (row.words, row.goal.filter(|goal| *goal > 0)) {
            let bar = gtk::ProgressBar::new();
            bar.add_css_class("oma-meter");
            bar.add_css_class(if words >= goal as usize { "green" } else { "amber" });
            bar.set_fraction((words as f64 / goal as f64).min(1.0));
            self.detail.append(&bar);
        }
        if !said.is_empty() && !matches!(standing, Some(Status::Writing(_) | Status::Words(_))) {
            let pill = line(&said, &[]);
            for part in class.split_whitespace() {
                pill.add_css_class(part);
            }
            pill.set_halign(gtk::Align::Start);
            self.detail.append(&pill);
        }
        for (name, value) in [
            ("Kind", row.kind.as_str()),
            ("Series", row.series.as_str()),
            ("Place", row.place.as_str()),
            ("Speaker", row.speaker.as_str()),
            ("Readings", row.readings.as_str()),
            ("Tags", row.tags.as_str()),
        ] {
            if value.is_empty() || (name == "Kind" && value == passage::SERMON) {
                continue;
            }
            let head = line(&name.to_uppercase(), &["oma-eyebrow"]);
            head.set_margin_top(8);
            self.detail.append(&head);
            self.detail.append(&line(value, &[]));
        }
    }

    /// Enter, or a second click: change the sermon, or fill the open week.
    fn act(self: &Rc<Self>, at: usize) {
        let Some(row) = self.rows.borrow().get(at).cloned() else { return };
        match row.from {
            From::Passage(dir) => self.say(Ask::Details(dir)),
            From::Own(n) => self.edit(Some(n), None),
            From::Open => self.edit(None, row.day),
        }
    }

    /// Ask for a sermon's particulars: one of those kept here, or a new one.
    fn edit(self: &Rc<Self>, which: Option<usize>, day: Option<i64>) {
        let was = which.and_then(|n| self.own.borrow().get(n).cloned()).unwrap_or_else(|| Entry {
            date: day.map(write_day).unwrap_or_default(),
            ..Entry::default()
        });
        let grid = gtk::Grid::builder().row_spacing(6).column_spacing(10).build();
        grid.set_size_request(460, -1);
        let field = |at: i32, name: &str, text: &str, hint: &str| {
            let label = gtk::Label::builder().label(name).xalign(1.0).build();
            label.add_css_class("dim-label");
            let entry = gtk::Entry::builder().text(text).placeholder_text(hint).hexpand(true).build();
            entry.set_activates_default(true);
            grid.attach(&label, 0, at, 1, 1);
            grid.attach(&entry, 1, at, 1, 1);
            entry
        };
        let date = field(0, "Day", &was.date, "2026-12-20, or 12/20/2026 — blank for none yet");
        // A new one is of the kind being shown, if one kind is.
        let starts = match (which, self.only.borrow().as_ref()) {
            (None, Some(only)) => only.clone(),
            _ => passage::read_form(&was.form).unwrap_or_else(|| passage::SERMON.to_string()),
        };
        let (kind_box, kind) = kind_picker(&starts, &self.kinds.borrow());
        let kind_label = gtk::Label::builder().label("Kind").xalign(1.0).build();
        kind_label.add_css_class("dim-label");
        grid.attach(&kind_label, 0, 9, 1, 1);
        grid.attach(&kind_box, 1, 9, 1, 1);
        let title = field(1, "Title", &was.title, "What it is called");
        let text = field(2, "Passage", &was.passage, "Psalm 87");
        let series = field(3, "Series", &was.series, "The series it belongs to");
        let speaker = field(4, "Speaker", &was.speaker, "Whoever is preaching, if not you");
        let place = field(5, "Place", &was.place, "Where");
        let old = field(6, "Old Testament", &was.ot_reading, "Reading — Isaiah 9:1-7");
        let new = field(7, "New Testament", &was.nt_reading, "Reading — Luke 1:26-38");
        let tags = field(8, "Tags", &was.tags.join(", "), "Separated by commas");

        let dlg = adw::AlertDialog::new(
            Some(if which.is_some() { "On the calendar" } else { "Add to the calendar" }),
            Some("Kept in the manager alone, with no page to write it on. One in the Library is given its day in its details."),
        );
        dlg.set_extra_child(Some(&grid));
        dlg.add_response("cancel", "Cancel");
        if which.is_some() {
            dlg.add_response("remove", "Remove");
            dlg.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
            // Its place in the Library: a folder, and a page to write it on.
            dlg.add_response("adopt", "Move to Library");
        }
        dlg.add_response("save", "Save");
        dlg.set_response_appearance("save", adw::ResponseAppearance::Suggested);
        dlg.set_default_response(Some("save"));
        dlg.set_close_response("cancel");
        {
            // Saving waits on the day being one a calendar could hold.
            let dlg = dlg.clone();
            date.connect_changed(move |date| {
                let typed = date.text();
                let sound = typed.trim().is_empty() || passage::read_date(&typed).is_some();
                if sound {
                    date.remove_css_class("error");
                } else {
                    date.add_css_class("error");
                }
                dlg.set_response_enabled("save", sound);
            });
        }
        let me = self.clone();
        dlg.connect_response(None, move |_, answer| {
            if answer != "save" && answer != "remove" && answer != "adopt" {
                return;
            }
            // Read afresh, so that nothing written meanwhile is lost.
            let library = me.library.borrow().clone();
            let mut all = load(&library);
            let at = which.filter(|n| all.get(*n) == Some(&was));
            let made = Entry {
                date: passage::read_date(&date.text()).unwrap_or_default(),
                title: title.text().trim().to_string(),
                form: passage::read_form(&kind()).unwrap_or_default(),
                passage: text.text().trim().to_string(),
                series: series.text().trim().to_string(),
                speaker: speaker.text().trim().to_string(),
                place: place.text().trim().to_string(),
                ot_reading: old.text().trim().to_string(),
                nt_reading: new.text().trim().to_string(),
                tags: passage::read_tags(&tags.text()),
            };
            if answer == "adopt" {
                // As it now reads, saved first so that what is moved and
                // what is then forgotten are the same.
                let Some(n) = at else { return };
                all[n] = made.clone();
                if let Err(e) = save(&library, &all) {
                    eprintln!("omaverse: could not save the sermons: {e}");
                    return;
                }
                me.fill();
                me.say(Ask::Adopt(Box::new(made)));
                return;
            }
            match (answer, at) {
                ("remove", Some(n)) => {
                    all.remove(n);
                }
                ("remove", None) => return,
                (_, Some(n)) => all[n] = made.clone(),
                (_, None) => all.push(made.clone()),
            }
            if let Err(e) = save(&library, &all) {
                eprintln!("omaverse: could not save the sermons: {e}");
                return;
            }
            // Show the year the sermon is now in, with it picked.
            if let (true, Some(day)) = (answer == "save", read_day(&made.date)) {
                me.year.set(day_of(day).0);
            }
            me.fill();
            if answer == "save" {
                let found = all.iter().position(|e| *e == made);
                let at = me.rows.borrow().iter().position(|row| match (&row.from, found) {
                    (From::Own(n), Some(found)) => *n == found,
                    _ => false,
                });
                if let Some(at) = at {
                    me.selection.set_selected(at as u32);
                }
            }
        });
        dlg.present(Some(&self.root));
    }

    // ---- the wheel -------------------------------------------------------

    /// The centre of the wheel and how far out it reaches.
    fn round(&self, w: f64, h: f64) -> (f64, f64, f64) {
        (w / 2.0, h / 2.0, (w.min(h) / 2.0 - 38.0).max(80.0))
    }

    /// Where on the wheel a day stands: the year begins at the top and runs
    /// the way a clock does.
    fn angle(&self, day: i64) -> f64 {
        let year = self.year.get();
        let first = day_number(year, 1, 1);
        let length = (day_number(year + 1, 1, 1) - first) as f64;
        -PI / 2.0 + TAU * (day - first).clamp(0, length as i64) as f64 / length
    }

    /// The week of the wheel under a point, if it is over the wheel.
    fn week_at(&self, x: f64, y: f64) -> Option<usize> {
        let (cx, cy, r) = self.round(self.wheel.width() as f64, self.wheel.height() as f64);
        let (dx, dy) = (x - cx, y - cy);
        let out = (dx * dx + dy * dy).sqrt();
        if out < r * INNER || out > r + 6.0 {
            return None;
        }
        let year = self.year.get();
        let first = day_number(year, 1, 1);
        let length = day_number(year + 1, 1, 1) - first;
        let round = (dy.atan2(dx) + PI / 2.0).rem_euclid(TAU) / TAU;
        let day = first + ((round * length as f64) as i64).min(length - 1);
        self.weeks.borrow().iter().position(|start| day >= *start && day < *start + 7)
    }

    fn draw(&self, area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, h: f64) {
        let (cx, cy, r) = self.round(w, h);
        let fg = area.color();
        let ink = |cr: &gtk::cairo::Context, alpha: f64| {
            cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, alpha)
        };
        let year = self.year.get();
        let weeks = self.weeks.borrow();
        let rows = self.rows.borrow();
        // A sliver is left between one cell and the next.
        let slit = 0.0035;
        let span = |week: usize| {
            let start = weeks[week];
            (self.angle(start) + slit, self.angle(start + 7) - slit)
        };
        let segment = |cr: &gtk::cairo::Context, inner: f64, outer: f64, from: f64, to: f64| {
            cr.new_path();
            cr.arc(cx, cy, r * outer, from, to);
            cr.arc_negative(cx, cy, r * inner, to, from);
            cr.close_path();
        };

        // The months, round the rim, each named outside it.
        let size = (r * 0.032).clamp(9.0, 14.0);
        for month in 0..12u32 {
            let from = self.angle(day_number(year, month + 1, 1));
            let to = if month == 11 { 1.5 * PI } else { self.angle(day_number(year, month + 2, 1)) };
            segment(cr, 0.962, 1.0, from, to);
            // The month it is now is in the colour of what is in hand.
            let (y, m, _) = day_of(today());
            if y == year && m == month + 1 {
                let (red, green, blue) = theme_colour(area, "oma_cyan", (0.27, 0.62, 0.67));
                cr.set_source_rgb(red, green, blue);
            } else {
                ink(cr, if month % 2 == 0 { 0.26 } else { 0.11 });
            }
            let _ = cr.fill();
            let name = match month {
                0 => format!("{} {year}", MONTHS[0]).to_uppercase(),
                _ => MONTHS[month as usize].to_uppercase(),
            };
            ink(cr, 0.85);
            arc_text(cr, &name, cx, cy, r + size * 1.15, (from + to) / 2.0, size, false, size * 0.12);
        }

        // Which lane each series runs in: the one with most sermons
        // outermost, and whatever is in no series innermost.
        let series = series_of(&rows);
        let colours = series_colours(area);
        let lane_of = |name: &str| match series.iter().position(|(s, _)| s == name) {
            Some(at) => at.min(LANES - 2),
            None => series.len().min(LANES - 1),
        };
        let colour_of = |name: &str| match series.iter().position(|(s, _)| s == name) {
            Some(at) => colours[at % colours.len()],
            None => (0.56, 0.57, 0.60),
        };
        // What each week holds, lane by lane.
        let held: Vec<Vec<&Row>> = weeks
            .iter()
            .map(|start| rows.iter().filter(|row| row.week == Some(*start) && row.from != From::Open).collect())
            .collect();

        // The weeks: a ring that says which have a sermon, and the lanes
        // within it, faint where they are empty.
        for week in 0..weeks.len() {
            let (from, to) = span(week);
            if to <= from {
                continue;
            }
            segment(cr, 0.915, 0.952, from, to);
            match held[week].first() {
                Some(row) => {
                    let (red, green, blue) = colour_of(&row.series);
                    cr.set_source_rgba(red, green, blue, 0.8);
                }
                None => ink(cr, 0.07),
            }
            let _ = cr.fill();
            for lane in 0..LANES {
                let outer = 0.905 - lane as f64 * LANE;
                segment(cr, outer - LANE + 0.008, outer, from, to);
                ink(cr, 0.055);
                let _ = cr.fill();
            }
            for row in &held[week] {
                let outer = 0.905 - lane_of(&row.series) as f64 * LANE;
                let (red, green, blue) = colour_of(&row.series);
                segment(cr, outer - LANE + 0.008, outer - LANE * 0.5, from, to);
                cr.set_source_rgba(red, green, blue, 0.55);
                let _ = cr.fill();
            }
        }

        // Each series, an arc over the weeks it runs through unbroken.
        for (name, _) in series.iter().take(LANES - 1) {
            let lane = lane_of(name);
            let has = |week: usize| held[week].iter().any(|row| row.series == *name);
            let mut week = 0;
            while week < weeks.len() {
                if !has(week) {
                    week += 1;
                    continue;
                }
                let begun = week;
                while week + 1 < weeks.len() && has(week + 1) {
                    week += 1;
                }
                let (from, to) = (span(begun).0, span(week).1);
                let outer = 0.905 - lane as f64 * LANE;
                let (red, green, blue) = colour_of(name);
                segment(cr, outer - LANE * 0.5 + 0.006, outer, from, to);
                cr.set_source_rgb(red * 0.78, green * 0.78, blue * 0.78);
                let _ = cr.fill();
                // Its name along it, where there is room for the name.
                let middle = r * (outer - LANE * 0.25 + 0.003);
                let letters = (r * LANE * 0.3).clamp(8.0, 13.0);
                if text_width(cr, name, letters, false, 0.0) + 10.0 < (to - from) * middle {
                    cr.set_source_rgb(1.0, 1.0, 1.0);
                    arc_text(cr, name, cx, cy, middle, (from + to) / 2.0, letters, false, 0.0);
                }
                week += 1;
            }
        }

        // The week picked, and the week pointed at.
        let picked = self
            .chosen()
            .and_then(|at| rows[at].week)
            .and_then(|start| weeks.iter().position(|w| *w == start));
        for (week, strength) in [(self.hover.get(), 0.4), (picked, 0.9)] {
            let Some(week) = week else { continue };
            let (from, to) = span(week);
            segment(cr, INNER, 0.957, from - slit, to + slit);
            ink(cr, strength);
            cr.set_line_width(1.4);
            let _ = cr.stroke();
        }

        // Today.
        let now = today();
        if day_of(now).0 == year {
            let at = self.angle(now) + TAU / 730.0;
            cr.new_path();
            cr.arc(cx + r * 0.981 * at.cos(), cy + r * 0.981 * at.sin(), (r * 0.014).max(4.0), 0.0, TAU);
            let (red, green, blue) = theme_colour(area, "oma_amber", (0.93, 0.42, 0.10));
            cr.set_source_rgb(red, green, blue);
            let _ = cr.fill();
        }

        // In the middle: the week pointed at or picked, and what is in it;
        // or, with neither, the day it is.
        let shown = self.hover.get().or(picked);
        let escape = |text: &str| glib::markup_escape_text(text).to_string();
        let words = match shown {
            Some(week) => {
                let mut lines = vec![format!(
                    "<span alpha='70%'>{}, {}</span>",
                    week_label(weeks[week]),
                    day_of(weeks[week] + 6).0
                )];
                if held[week].is_empty() {
                    lines.push("<span alpha='75%'>Nothing planned</span>".to_string());
                }
                for row in &held[week] {
                    let title = if row.title.is_empty() { "Untitled" } else { row.title.as_str() };
                    lines.push(format!("<span size='125%' weight='bold'>{}</span>", escape(title)));
                    let under = join(&[&row.passage, &row.series, &row.speaker], "  ·  ");
                    if !under.is_empty() {
                        lines.push(format!("<span alpha='75%'>{}</span>", escape(&under)));
                    }
                    // How far along it is, in words.
                    let standing = match status(row, now) {
                        Some(Status::Writing(percent)) => format!("{percent}% written"),
                        other => said_status(other).0,
                    };
                    if !standing.is_empty() && standing != "—" {
                        lines.push(format!("<span alpha='75%'>{}</span>", escape(&standing)));
                    }
                }
                lines.join("\n")
            }
            None => {
                let (y, m, d) = day_of(now);
                format!("{}\n{} {d}, {y}", WEEKDAYS[weekday(now)], MONTHS[m as usize - 1])
            }
        };
        let layout = pangocairo::functions::create_layout(cr);
        let mut font = pango::FontDescription::new();
        font.set_family("sans");
        font.set_absolute_size((r * 0.042).clamp(11.0, 19.0) * pango::SCALE as f64);
        layout.set_font_description(Some(&font));
        layout.set_width((r * INNER * 1.5 * pango::SCALE as f64) as i32);
        layout.set_alignment(pango::Alignment::Center);
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_markup(&words);
        let (wide, high) = layout.pixel_size();
        let _ = wide;
        ink(cr, 0.95);
        cr.move_to(cx - r * INNER * 0.75, cy - high as f64 / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
    }
}

/// How many lanes the wheel has for series, the innermost being for what is
/// in none; how deep each is, and where the innermost ends, as parts of the
/// wheel's reach.
const LANES: usize = 4;
const LANE: f64 = 0.095;
const INNER: f64 = 0.905 - LANES as f64 * LANE;

/// The colours series are given, in the order they are met.
const COLOURS: [(f64, f64, f64); 6] = [
    (0.20, 0.47, 0.93),
    (0.93, 0.36, 0.36),
    (0.20, 0.66, 0.48),
    (0.62, 0.42, 0.85),
    (0.93, 0.60, 0.18),
    (0.16, 0.66, 0.74),
];

fn letters(cr: &gtk::cairo::Context, size: f64, bold: bool) -> pango::Layout {
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::new();
    font.set_family("sans");
    font.set_absolute_size(size * pango::SCALE as f64);
    if bold {
        font.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&font));
    layout
}

/// How long words would be, set along an arc.
fn text_width(cr: &gtk::cairo::Context, text: &str, size: f64, bold: bool, spacing: f64) -> f64 {
    let layout = letters(cr, size, bold);
    let mut buffer = [0u8; 4];
    let count = text.chars().count();
    text.chars()
        .map(|c| {
            layout.set_text(c.encode_utf8(&mut buffer));
            layout.pixel_size().0 as f64
        })
        .sum::<f64>()
        + spacing * count.saturating_sub(1) as f64
}

/// Set words along an arc, centred on an angle, a letter at a time. On the
/// lower half of a circle they run the other way, so as never to be read
/// upside down.
#[allow(clippy::too_many_arguments)]
fn arc_text(
    cr: &gtk::cairo::Context,
    text: &str,
    cx: f64,
    cy: f64,
    radius: f64,
    middle: f64,
    size: f64,
    bold: bool,
    spacing: f64,
) {
    let layout = letters(cr, size, bold);
    let under = middle.sin() > 0.0;
    let way = if under { -1.0 } else { 1.0 };
    let total = text_width(cr, text, size, bold, spacing);
    let mut at = middle - way * total / radius / 2.0;
    let mut buffer = [0u8; 4];
    for c in text.chars() {
        layout.set_text(c.encode_utf8(&mut buffer));
        let (wide, high) = layout.pixel_size();
        let (wide, high) = (wide as f64, high as f64);
        let here = at + way * wide / radius / 2.0;
        let _ = cr.save();
        cr.translate(cx + radius * here.cos(), cy + radius * here.sin());
        cr.rotate(here + way * PI / 2.0);
        cr.move_to(-wide / 2.0, -high / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
        let _ = cr.restore();
        at += way * (wide + spacing) / radius;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_study_is_listed_with_the_sermons_and_can_be_shown_alone() {
        use crate::passage::Passage;
        let mut study = Passage::new("Jude 3-4", Some("Contend".into()));
        study.set_form("Bible study");
        study.preached = vec![passage::Preached { date: "2026-12-16".into(), place: None }];
        let mut sermon = Passage::new("Jude 3-4", None);
        sermon.preached = vec![passage::Preached { date: "2026-12-20".into(), place: None }];
        let worked = |p: Passage, dir: &str| library::Worked { dir: dir.into(), passage: p, entries: Vec::new() };
        let groups = vec![library::Group {
            name: Some("Jude".into()),
            entries: Vec::new(),
            passages: vec![worked(sermon, "a"), worked(study, "b")],
        }];
        let own = vec![
            Entry { date: "2026-12-27".into(), title: "A guest".into(), ..Entry::default() },
            Entry { date: "2026-12-30".into(), form: "prayer meeting".into(), ..Entry::default() },
        ];
        let all = sermons(&groups, &own);
        let kinds: Vec<&str> = all.iter().map(|row| row.kind.as_str()).collect();
        assert_eq!(kinds, ["Sermon", "Bible study", "Sermon", "prayer meeting"]);
        assert_eq!(kinds_of(&all), ["Sermon", "Bible study", "prayer meeting"]);

        // With sermons alone shown, the week that has only a study is open.
        let week = day_number(2026, 12, 13);
        let filled = |rows: &[Row]| rows.iter().any(|r| r.week == Some(week) && r.from != From::Open);
        assert!(filled(&year_table(&all, 2026)));
        assert!(!filled(&year_table(&of_kind(&all, Some("Sermon")), 2026)));
        assert!(filled(&year_table(&of_kind(&all, Some("Bible study")), 2026)));
    }

    #[test]
    fn days_are_counted_and_read_back() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_of(day_number(2026, 12, 20)), (2026, 12, 20));
        assert_eq!(day_of(day_number(2024, 2, 29)), (2024, 2, 29));
        // The twentieth of December 2026 is a Sunday.
        assert_eq!(weekday(day_number(2026, 12, 20)), 0);
        assert_eq!(read_day("2026-12-20"), Some(day_number(2026, 12, 20)));
        assert_eq!(read_day("soon"), None);
        assert_eq!(write_day(day_number(2026, 1, 4)), "2026-01-04");
    }

    #[test]
    fn a_year_is_its_weeks_from_sunday() {
        let weeks = weeks_of(2026);
        // The first of January 2026 is a Thursday.
        assert_eq!(day_of(weeks[0]), (2025, 12, 28));
        assert_eq!(day_of(*weeks.last().unwrap()), (2026, 12, 27));
        assert_eq!(weeks.len(), 53);
        assert_eq!(week_label(day_number(2026, 12, 20)), "Dec 20–26");
        assert_eq!(week_label(day_number(2026, 12, 27)), "Dec 27–Jan 2");
        assert_eq!(day_label(day_number(2026, 12, 20)), "Sun, Dec 20");
    }

    fn own(date: &str, title: &str) -> Entry {
        Entry { date: date.to_string(), title: title.to_string(), ..Entry::default() }
    }

    #[test]
    fn the_table_has_every_week_and_then_what_has_no_day() {
        let kept = [own("2026-12-20", "A"), own("2026-12-24", "B"), own("", "Some day"), own("2027-01-01", "Next year")];
        let table = year_table(&sermons(&[], &kept), 2026);
        let week = day_number(2026, 12, 20);
        let in_week: Vec<&Row> = table.iter().filter(|row| row.week == Some(week)).collect();
        assert_eq!(in_week.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["A", "B"]);
        assert!(in_week[0].first && !in_week[1].first);
        // A week with nothing in it stands open, on its Sunday.
        let open = table.iter().find(|row| row.week == Some(week - 7)).unwrap();
        assert_eq!((open.from.clone(), open.day), (From::Open, Some(week - 7)));
        // The last week runs into January, but next year's sermon is not in it.
        let last: Vec<&Row> = table.iter().filter(|row| row.week == Some(week + 7)).collect();
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].from, From::Open);
        // What has no day comes after every week.
        assert_eq!(table.last().unwrap().title, "Some day");
        assert_eq!(table.last().unwrap().week, None);
    }

    /// Draw the wheel to a file, to be looked at: not a test of anything.
    /// `OMAVERSE_WHEEL=/tmp/wheel.pdf cargo test wheel_to_a_file -- --ignored`
    #[test]
    #[ignore]
    fn wheel_to_a_file() {
        let Ok(out) = std::env::var("OMAVERSE_WHEEL") else { return };
        gtk::init().unwrap();
        let library = std::env::temp_dir().join(format!("omaverse-wheel-{}", std::process::id()));
        let mut kept = Vec::new();
        let mut day = day_number(2026, 1, 4);
        let mut n = 0;
        while day_of(day).0 == 2026 {
            n += 1;
            let series = match n {
                _ if n % 9 == 0 => "Lord's Supper",
                _ if n % 13 == 0 => "",
                _ if (20..24).contains(&n) => "",
                _ => "Genesis",
            };
            if !(20..23).contains(&n) {
                kept.push(Entry { series: series.to_string(), passage: format!("Genesis {n}"), ..own(&write_day(day), "The First Fulfillment of the Abrahamic Covenant") });
            }
            day += 7;
        }
        save(&library, &kept).unwrap();
        let page = Sermons::new();
        page.set_library(&library);
        page.inner.year.set(2026);
        page.inner.fill();
        page.inner.selection.set_selected(60);
        let surface = gtk::cairo::PdfSurface::new(1000.0, 1000.0, &out).unwrap();
        let cr = gtk::cairo::Context::new(&surface).unwrap();
        cr.set_source_rgb(0.12, 0.12, 0.14);
        let _ = cr.paint();
        page.inner.draw(&page.inner.wheel, &cr, 1000.0, 1000.0);
        surface.finish();
        let _ = std::fs::remove_dir_all(&library);
    }

    #[test]
    fn sermons_are_kept_as_they_were_written() {
        let kept = Kept { sermons: vec![Entry { tags: vec!["hope".into()], ..own("2026-11-01", "Christianity is Jewish") }] };
        let text = toml::to_string_pretty(&kept).unwrap();
        assert!(text.contains("[[sermon]]"));
        assert_eq!(toml::from_str::<Kept>(&text).unwrap().sermons, kept.sermons);
    }
}
