//! A plan for reading the Bible in English: what there is to read each day,
//! and how far along it is.
//!
//! A plan is one or more tracks read side by side, each a list of readings in
//! order: M'Cheyne's calendar is four, a plan straight through is one, and one
//! made here can be a psalm a day beside two chapters of a Gospel. A day's
//! reading is the next reading of each track.
//!
//! The plan follows the reader and not the calendar. The day moves on when
//! its readings have been read and at no other time, so a missed week leaves
//! nothing overdue: the plan is picked up where it was left.
//!
//! Nothing here is a widget.

use crate::bible::{self, Passage, BOOKS, MATTHEW, PROVERBS, PSALMS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Track {
    pub name: String,
    /// One reading to a day, each written as a passage is: `Genesis 1-3`,
    /// or several set apart by semicolons.
    pub readings: Vec<String>,
    /// Begun again when it has been read through, for as long as the plan
    /// runs.
    #[serde(default)]
    pub again: bool,
}

impl Track {
    /// The reading for a day, counted from none, where there is one.
    pub fn on(&self, day: usize) -> Option<&str> {
        match (self.again, self.readings.len()) {
            (_, 0) => None,
            (true, len) => self.readings.get(day % len).map(String::as_str),
            (false, _) => self.readings.get(day).map(String::as_str),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    pub name: String,
    /// How many days have been read: the day in hand, counted from none.
    #[serde(default)]
    pub day: usize,
    /// Which tracks of the day in hand have been read, by their place.
    #[serde(default)]
    pub read: Vec<usize>,
    /// The date each day was finished on, in order.
    #[serde(default)]
    pub finished: Vec<String>,
    /// For a plan set between two dates: its first day and its last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    pub tracks: Vec<Track>,
}

/// A date written `2027-03-31` as a count of days, so that dates can be taken
/// from one another.
pub fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.trim().splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let in_month = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d < 1 || d > in_month[m as usize - 1] {
        return None;
    }
    // Days from the civil calendar, the year counted from March.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let of_era = y.rem_euclid(400);
    let of_year = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year)
}

/// How many days there are from one date to another, both counted.
pub fn days_between(from: &str, to: &str) -> Option<usize> {
    let days = day_number(to)? - day_number(from)? + 1;
    (days >= 1).then_some(days as usize)
}

/// A date as it is read: `31 Mar 2027`.
pub fn date_read(date: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let parts: Vec<usize> = date.split('-').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [y, m @ 1..=12, d] => format!("{d} {} {y}", MONTHS[m - 1]),
        _ => date.to_string(),
    }
}

impl Plan {
    pub fn file(library: &Path) -> PathBuf {
        crate::reading::folder(library).join("bible-plan.toml")
    }

    pub fn load(library: &Path) -> Option<Plan> {
        let text = std::fs::read_to_string(Plan::file(library)).ok()?;
        toml::from_str::<Plan>(&text).ok().filter(|p| !p.tracks.is_empty())
    }

    pub fn save(&self, library: &Path) -> std::io::Result<()> {
        let text = toml::to_string(self).map_err(|e| std::io::Error::other(e.to_string()))?;
        std::fs::create_dir_all(crate::reading::folder(library))?;
        crate::atomic_write(&Plan::file(library), text.as_bytes())
    }

    /// How many days the plan runs: as long as its longest track that is
    /// read once. A plan of nothing but tracks begun again has no end.
    pub fn length(&self) -> Option<usize> {
        self.tracks.iter().filter(|t| !t.again).map(|t| t.readings.len()).max()
    }

    pub fn done(&self) -> bool {
        self.length().is_some_and(|days| self.day >= days)
    }

    /// The day in hand: each track that has a reading for it, with the
    /// track's place, its reading, and whether that has been read.
    pub fn today(&self) -> Vec<(usize, &Track, &str, bool)> {
        if self.done() {
            return Vec::new();
        }
        self.tracks
            .iter()
            .enumerate()
            .filter_map(|(i, track)| Some((i, track, track.on(self.day)?, self.read.contains(&i))))
            .collect()
    }

    /// Say a track's reading for the day has been read. When that is the
    /// last of them the day is finished, and this says so.
    pub fn mark(&mut self, track: usize, date: &str) -> bool {
        if !self.read.contains(&track) {
            self.read.push(track);
        }
        let all = self.today().iter().all(|(_, _, _, read)| *read);
        if all && !self.done() {
            self.day += 1;
            self.read.clear();
            self.finished.push(date.to_string());
        }
        all
    }

    /// Go back a day, as though the last one finished had not been.
    pub fn take_back(&mut self) -> bool {
        if self.day == 0 {
            return false;
        }
        self.day -= 1;
        self.read.clear();
        self.finished.pop();
        true
    }

    /// Put the place at a day, counted from one as it is shown.
    pub fn move_to(&mut self, day: usize) {
        self.day = day.saturating_sub(1);
        if let Some(length) = self.length() {
            self.day = self.day.min(length);
        }
        self.read.clear();
    }

    /// The days on which a day of the plan was finished, as counts of days.
    fn days_finished(&self) -> std::collections::BTreeSet<i64> {
        self.finished.iter().filter_map(|d| day_number(d)).collect()
    }

    /// How many days running a day's reading has been finished, up to
    /// today; or up to yesterday, while today's is still to do.
    pub fn streak(&self, today: &str) -> u32 {
        let done = self.days_finished();
        let Some(today) = day_number(today) else { return 0 };
        let mut day = if done.contains(&today) { today } else { today - 1 };
        let mut run = 0;
        while done.contains(&day) {
            run += 1;
            day -= 1;
        }
        run
    }

    /// The longest run of days there has been.
    pub fn longest_streak(&self) -> u32 {
        let (mut longest, mut run, mut before) = (0, 0, None);
        for day in self.days_finished() {
            run = if before == Some(day - 1) { run + 1 } else { 1 };
            longest = longest.max(run);
            before = Some(day);
        }
        longest
    }

    /// Whether a day of the plan was finished on this date.
    pub fn read_on(&self, date: &str) -> bool {
        self.finished.iter().any(|d| d == date)
    }

    /// How many chapters were read on each date: those of each day of the
    /// plan that was finished on it. A day that was only partly read is
    /// not written down anywhere, and is not counted.
    pub fn chapters_by_day(&self) -> std::collections::HashMap<String, u32> {
        let mut days = std::collections::HashMap::new();
        // The last date is the day before the one in hand, and so back.
        for (back, date) in self.finished.iter().rev().enumerate() {
            let Some(day) = self.day.checked_sub(back + 1) else { break };
            let chapters: u32 = self
                .tracks
                .iter()
                .filter_map(|track| bible::parse_passages(track.on(day)?))
                .flatten()
                .map(|p| u32::from(p.to.0.saturating_sub(p.from.0)) + 1)
                .sum();
            *days.entry(date.clone()).or_default() += chapters;
        }
        days
    }

    /// For a plan set between dates, how the reading stands beside them on
    /// a day: nothing when it is where the dates would have it, which the
    /// plan's name already tells.
    pub fn pace(&self, today: &str) -> Option<String> {
        let from = self.from.as_deref()?;
        if self.done() {
            return None;
        }
        let length = self.length()? as i64;
        let now = day_number(today)?;
        let start = day_number(from)?;
        if now < start {
            return Some(format!("begins {}", date_read(from)));
        }
        // The day the dates would have in hand, counted from none.
        let due = (now - start).min(length - 1);
        let days = |n: i64| if n == 1 { "1 day".to_string() } else { format!("{n} days") };
        // A day read today is today's, and not one read ahead.
        let read_today = self.read.is_empty() && self.finished.last().is_some_and(|d| d == today);
        let day = self.day as i64 - i64::from(read_today && self.day as i64 == due + 1);
        match day - due {
            0 => None,
            n if n > 0 => Some(format!("{} ahead", days(n))),
            n => Some(format!("{} behind", days(-n))),
        }
    }

    /// Where the plan stands, in a line.
    pub fn standing(&self) -> String {
        match (self.length(), self.done()) {
            (Some(days), true) => format!("{} · read through, {days} days", self.name),
            (Some(days), false) => format!("{} · day {} of {days}", self.name, self.day + 1),
            (None, _) => format!("{} · day {}", self.name, self.day + 1),
        }
    }
}

// ---- cutting a text into days ----------------------------------------------

/// Every chapter of a run of books, in order.
fn chapters_of(books: std::ops::Range<usize>) -> Vec<(usize, u16)> {
    books.flat_map(|b| (1..=bible::chapters_in(b)).map(move |c| (b, c))).collect()
}

/// Write a run of verses that may cross chapters and books as passages: one
/// for each book it touches.
fn written(pieces: &[(usize, u16, u16, u16)]) -> String {
    let mut passages: Vec<Passage> = Vec::new();
    for &(book, chapter, first, last) in pieces {
        match passages.last_mut() {
            // Joined to what came before where it carries straight on.
            Some(p)
                if p.book == book
                    && first == 1
                    && p.to.0 + 1 == chapter
                    && p.to.1 == bible::verses_in(book, p.to.0) =>
            {
                p.to = (chapter, last)
            }
            _ => passages.push(Passage { book, from: (chapter, first), to: (chapter, last) }),
        }
    }
    bible::labels(&passages)
}

/// Cut a list of chapters into a number of days of about the same length,
/// counted in verses. Chapters are kept whole where there are at least as
/// many of them as days; where there are fewer, they are divided.
pub fn spread(chapters: &[(usize, u16)], days: usize) -> Vec<String> {
    let days = days.max(1);
    let sizes: Vec<u32> = chapters.iter().map(|(b, c)| u32::from(bible::verses_in(*b, *c))).collect();
    let total: u32 = sizes.iter().sum();
    let mut out = Vec::new();
    if chapters.len() >= days {
        let (mut at, mut passed) = (0usize, 0u32);
        for day in 0..days {
            let aim = u64::from(total) * (day as u64 + 1) / days as u64;
            let from = at;
            // At least one chapter, and enough left for the days to come.
            let must_leave = days - day - 1;
            while at < chapters.len() - must_leave
                && (at == from || u64::from(passed) + u64::from(sizes[at]) / 2 <= aim)
            {
                passed += sizes[at];
                at += 1;
            }
            if day + 1 == days {
                at = chapters.len();
            }
            let pieces: Vec<(usize, u16, u16, u16)> =
                (from..at).map(|i| (chapters[i].0, chapters[i].1, 1, sizes[i] as u16)).collect();
            out.push(written(&pieces));
        }
        return out;
    }
    // Fewer chapters than days: a day is a number of verses, ending at the
    // foot of a chapter wherever that is near enough.
    let each = f64::from(total) / days as f64;
    let ends: Vec<u32> = sizes
        .iter()
        .scan(0u32, |sum, s| {
            *sum += s;
            Some(*sum)
        })
        .collect();
    let mut cuts: Vec<u32> = Vec::new();
    let mut last = 0u32;
    for day in 0..days {
        let aim = (each * (day as f64 + 1.0)).round() as u32;
        let left = (days - day - 1) as u32;
        let near = ends
            .iter()
            .copied()
            .filter(|e| *e > last && (f64::from(*e) - f64::from(aim)).abs() <= each * 0.45)
            .min_by_key(|e| e.abs_diff(aim));
        let mut cut = near.unwrap_or(aim).max(last + 1).min(total - left);
        if day + 1 == days {
            cut = total;
        }
        cuts.push(cut);
        last = cut;
    }
    let mut from = 0u32;
    for cut in cuts {
        let mut pieces = Vec::new();
        let mut begins = 0u32;
        for (i, size) in sizes.iter().enumerate() {
            let (a, b) = (from.max(begins), cut.min(begins + size));
            if a < b {
                pieces.push((chapters[i].0, chapters[i].1, (a - begins + 1) as u16, (b - begins) as u16));
            }
            begins += size;
        }
        out.push(written(&pieces));
        from = cut;
    }
    out
}

// ---- the plans that are ready-made -----------------------------------------

/// The longest a plan set between dates may be: ten years.
pub const MOST_DAYS: usize = 3653;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ready {
    MCheyne,
    Straight,
    Chronological,
    OldAndNew,
    Tanakh,
}

impl Ready {
    pub fn all() -> [Ready; 5] {
        [Ready::MCheyne, Ready::Straight, Ready::Chronological, Ready::OldAndNew, Ready::Tanakh]
    }

    pub fn label(self) -> &'static str {
        match self {
            Ready::MCheyne => "M'Cheyne's calendar",
            Ready::Straight => "Straight through",
            Ready::Chronological => "In the order of events",
            Ready::OldAndNew => "Old and New Testament each day",
            Ready::Tanakh => "The Old Testament in Tanakh order",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Ready::MCheyne => {
                "Four readings a day: the Old Testament once and the New Testament and Psalms twice in a \
                 year. Over two years it is two readings a day, the family readings and then the private ones."
            }
            Ready::Straight => "Genesis to Revelation, a few chapters a day.",
            Ready::Chronological => {
                "The books and their parts in about the order of what they tell: Job among the patriarchs, \
                 the prophets beside the kings they spoke to, the letters within Acts. The order is \
                 Omaverse's own and only approximate."
            }
            Ready::OldAndNew => {
                "Three readings a day that finish together: the Old Testament, the Psalms and Proverbs, \
                 and the New Testament."
            }
            Ready::Tanakh => {
                "The Old Testament alone, in the order of the Hebrew Bible: the Law; the Prophets, Joshua \
                 to Kings and then Isaiah to Malachi; and the Writings, from the Psalms to Chronicles. For \
                 the New Testament beside it, make a plan of your own with a track of Tanakh and one of NT."
            }
        }
    }

    pub fn make(self, years: usize) -> Plan {
        let years = years.clamp(1, 2);
        let over = if years == 1 { "one year" } else { "two years" };
        self.make_over(365 * years, over).expect("a year or two")
    }

    /// The plan set between two dates, both read on. M'Cheyne's calendar is
    /// a year's or two years' and cannot be made any other length.
    pub fn make_between(self, from: &str, to: &str) -> Option<Plan> {
        let days = days_between(from, to)?;
        if days > MOST_DAYS {
            return None;
        }
        let mut plan = self.make_over(days, &format!("{} to {}", date_read(from), date_read(to)))?;
        plan.from = Some(from.trim().to_string());
        plan.to = Some(to.trim().to_string());
        Some(plan)
    }

    fn make_over(self, days: usize, over: &str) -> Option<Plan> {
        let name = format!("{}, {over}", self.label());
        let tracks = match self {
            Ready::MCheyne if days != 365 && days != 730 => return None,
            Ready::MCheyne => mcheyne(days / 365),
            Ready::Straight => vec![Track {
                name: "Reading".into(),
                readings: spread(&chapters_of(0..BOOKS.len()), days),
                again: false,
            }],
            Ready::Chronological => vec![Track {
                name: "Reading".into(),
                readings: spread(&chronological(), days),
                again: false,
            }],
            Ready::OldAndNew => {
                let old: Vec<(usize, u16)> =
                    chapters_of(0..MATTHEW).into_iter().filter(|(b, _)| *b != PSALMS && *b != PROVERBS).collect();
                vec![
                    Track { name: "Old Testament".into(), readings: spread(&old, days), again: false },
                    Track {
                        name: "Psalms and Proverbs".into(),
                        readings: spread(&chapters_of(PSALMS..PROVERBS + 1), days),
                        again: false,
                    },
                    Track {
                        name: "New Testament".into(),
                        readings: spread(&chapters_of(MATTHEW..BOOKS.len()), days),
                        again: false,
                    },
                ]
            }
            Ready::Tanakh => {
                vec![Track { name: "Reading".into(), readings: spread(&in_order(TANAKH), days), again: false }]
            }
        };
        Some(Plan { name, tracks, ..Plan::default() })
    }
}

/// Robert Murray M'Cheyne's calendar of 1842: two readings for the family and
/// two for private reading, for each day of the year.
fn mcheyne(years: usize) -> Vec<Track> {
    let mut columns: [Vec<String>; 4] = Default::default();
    for line in include_str!("bible-mcheyne.txt").lines() {
        for (column, reading) in columns.iter_mut().zip(line.split('\t')) {
            column.push(reading.to_string());
        }
    }
    let [family_a, family_b, secret_a, secret_b] = columns;
    if years == 1 {
        return vec![
            Track { name: "Family".into(), readings: family_a, again: false },
            Track { name: "Family".into(), readings: family_b, again: false },
            Track { name: "Secret".into(), readings: secret_a, again: false },
            Track { name: "Secret".into(), readings: secret_b, again: false },
        ];
    }
    // Over two years: the family readings the first year, the private ones
    // the second.
    vec![
        Track { name: "First".into(), readings: [family_a, secret_a].concat(), again: false },
        Track { name: "Second".into(), readings: [family_b, secret_b].concat(), again: false },
    ]
}

/// The books and their parts in about the order of what they tell.
const CHRONOLOGICAL: &str = "Genesis 1-11; Job; Genesis 12-50; Exodus; Leviticus; Numbers; Deuteronomy; \
    Psalm 90; Joshua; Judges; Ruth; 1 Samuel; 2 Samuel; 1 Chronicles; Psalms 1-72; 1 Kings 1-11; \
    2 Chronicles 1-9; Proverbs; Ecclesiastes; Song of Songs; Psalms 73-89; 1 Kings 12-22; \
    2 Chronicles 10-20; 2 Kings 1-14; 2 Chronicles 21-25; Joel; Jonah; Amos; Hosea; 2 Kings 15-17; \
    2 Chronicles 26-28; Isaiah 1-39; Micah; 2 Kings 18-20; 2 Chronicles 29-32; Isaiah 40-66; \
    2 Kings 21-23; 2 Chronicles 33-35; Nahum; Zephaniah; Habakkuk; Jeremiah; 2 Kings 24-25; \
    2 Chronicles 36; Lamentations; Obadiah; Ezekiel; Daniel; Psalms 91-150; Ezra 1-6; Haggai; \
    Zechariah; Esther; Ezra 7-10; Nehemiah; Malachi; Matthew; Mark; Luke; John; Acts 1-14; James; \
    Galatians; Acts 15-18; 1 Thessalonians; 2 Thessalonians; Acts 19; 1 Corinthians; 2 Corinthians; \
    Romans; Acts 20-28; Ephesians; Philippians; Colossians; Philemon; 1 Timothy; Titus; 1 Peter; \
    Hebrews; 2 Timothy; 2 Peter; Jude; 1 John; 2 John; 3 John; Revelation";

/// The Old Testament as the Hebrew Bible orders it, in its three parts.
const TORAH: &str = "Genesis; Exodus; Leviticus; Numbers; Deuteronomy";
const PROPHETS: &str = "Joshua; Judges; 1 Samuel; 2 Samuel; 1 Kings; 2 Kings; Isaiah; Jeremiah; Ezekiel; \
    Hosea; Joel; Amos; Obadiah; Jonah; Micah; Nahum; Habakkuk; Zephaniah; Haggai; Zechariah; Malachi";
const WRITINGS: &str = "Psalms; Proverbs; Job; Song of Solomon; Ruth; Lamentations; Ecclesiastes; Esther; \
    Daniel; Ezra; Nehemiah; 1 Chronicles; 2 Chronicles";
const TANAKH: &[&str] = &[TORAH, PROPHETS, WRITINGS];

fn chronological() -> Vec<(usize, u16)> {
    in_order(&[CHRONOLOGICAL])
}

/// The chapters of lists of books and parts of books, in the order given.
fn in_order(lists: &[&str]) -> Vec<(usize, u16)> {
    lists
        .iter()
        .flat_map(|list| bible::parse_passages(list).unwrap_or_default())
        .collect::<Vec<Passage>>()
        .iter()
        .flat_map(|p| (p.from.0..=p.to.0).map(move |c| (p.book, c)))
        .collect()
}

// ---- a plan of one's own ---------------------------------------------------

/// The chapters a track of one's own is to take in, from what was typed:
/// books, runs of books and chapters, set apart by commas. `Psalms`,
/// `Matthew-John`, `Isaiah 40-66`, and `OT`, `NT` or `Bible` for those.
pub fn chapters_named(text: &str) -> Option<Vec<(usize, u16)>> {
    let mut out = Vec::new();
    for item in text.split([',', ';']).map(str::trim).filter(|i| !i.is_empty()) {
        let whole: String = item.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        let books = match whole.as_str() {
            "ot" | "oldtestament" => Some(0..MATTHEW),
            "nt" | "newtestament" => Some(MATTHEW..BOOKS.len()),
            "bible" | "all" | "wholebible" => Some(0..BOOKS.len()),
            "gospels" => Some(MATTHEW..MATTHEW + 4),
            _ => None,
        };
        // The Hebrew Bible and its parts, in its own order.
        let hebrew: Option<&[&str]> = match whole.as_str() {
            "tanakh" | "tanach" | "hebrewbible" => Some(TANAKH),
            "torah" | "law" | "thelaw" | "pentateuch" => Some(&[TORAH]),
            "prophets" | "theprophets" | "neviim" => Some(&[PROPHETS]),
            "writings" | "thewritings" | "ketuvim" => Some(&[WRITINGS]),
            _ => None,
        };
        if let Some(lists) = hebrew {
            out.extend(in_order(lists));
            continue;
        }
        if let Some(books) = books {
            out.extend(chapters_of(books));
            continue;
        }
        if let Some(passage) = bible::parse_passage(item) {
            out.extend((passage.from.0..=passage.to.0).map(|c| (passage.book, c)));
            continue;
        }
        // A run of books: `Matthew-John`.
        let (first, last) = item.replace(['–', '—'], "-").split_once('-').map(|(a, b)| (a.to_string(), b.to_string()))?;
        let (first, last) = (bible::book_named(&first)?, bible::book_named(&last)?);
        if first > last {
            return None;
        }
        out.extend(chapters_of(first..last + 1));
    }
    (!out.is_empty()).then_some(out)
}

/// A track of so many chapters a day.
pub fn track_of(name: &str, chapters: &[(usize, u16)], a_day: usize, again: bool) -> Track {
    let readings = chapters
        .chunks(a_day.max(1))
        .map(|day| {
            let pieces: Vec<(usize, u16, u16, u16)> =
                day.iter().map(|(b, c)| (*b, *c, 1, bible::verses_in(*b, *c))).collect();
            written(&pieces)
        })
        .collect();
    Track { name: name.to_string(), readings, again }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// How many times each verse is read in a list of readings.
    fn count(readings: &[String], into: &mut HashMap<(usize, u16, u16), u32>) {
        for reading in readings {
            let passages = bible::parse_passages(reading).unwrap_or_else(|| panic!("{reading} is not a passage"));
            assert_eq!(bible::labels(&passages), *reading, "written as it is read");
            for p in passages {
                for c in p.from.0..=p.to.0 {
                    let first = if c == p.from.0 { p.from.1 } else { 1 };
                    let last = if c == p.to.0 { p.to.1 } else { bible::verses_in(p.book, c) };
                    for v in first..=last {
                        *into.entry((p.book, c, v)).or_default() += 1;
                    }
                }
            }
        }
    }

    fn each_verse(times: impl Fn(usize) -> u32, counted: &HashMap<(usize, u16, u16), u32>, of: &str) {
        for (book, chapters) in bible::verses().iter().enumerate() {
            for (c, last) in chapters.iter().enumerate() {
                for v in 1..=*last {
                    let got = counted.get(&(book, c as u16 + 1, v)).copied().unwrap_or(0);
                    assert_eq!(got, times(book), "{of}: {} {}:{v}", BOOKS[book].2, c + 1);
                }
            }
        }
    }

    #[test]
    fn mcheynes_calendar_reads_the_old_testament_once_and_the_rest_twice() {
        for years in [1, 2] {
            let plan = Ready::MCheyne.make(years);
            assert_eq!(plan.length(), Some(365 * years));
            let mut counted = HashMap::new();
            for track in &plan.tracks {
                assert_eq!(track.readings.len(), 365 * years);
                count(&track.readings, &mut counted);
            }
            each_verse(|book| if book >= MATTHEW || book == PSALMS { 2 } else { 1 }, &counted, "M'Cheyne");
        }
        let plan = Ready::MCheyne.make(1);
        let first: Vec<&str> = plan.today().iter().map(|(_, _, reading, _)| *reading).collect();
        assert_eq!(first, ["Genesis 1", "Matthew 1", "Ezra 1", "Acts 1"]);
    }

    #[test]
    fn the_other_plans_read_every_verse_once() {
        for ready in [Ready::Straight, Ready::Chronological, Ready::OldAndNew] {
            for years in [1, 2] {
                let plan = ready.make(years);
                let mut counted = HashMap::new();
                for track in &plan.tracks {
                    assert_eq!(track.readings.len(), 365 * years, "{}", plan.name);
                    assert!(track.readings.iter().all(|r| !r.is_empty()), "{}", plan.name);
                    count(&track.readings, &mut counted);
                }
                each_verse(|_| 1, &counted, &plan.name);
            }
        }
        let straight = Ready::Straight.make(1);
        assert!(straight.tracks[0].readings[0].starts_with("Genesis 1-"));

        // The Tanakh is the Old Testament and no more, and ends in Chronicles.
        for years in [1, 2] {
            let plan = Ready::Tanakh.make(years);
            let readings = &plan.tracks[0].readings;
            assert_eq!(readings.len(), 365 * years);
            assert!(readings.iter().all(|r| !r.is_empty()));
            let mut counted = HashMap::new();
            count(readings, &mut counted);
            each_verse(|book| u32::from(book < MATTHEW), &counted, &plan.name);
            assert!(readings[0].starts_with("Genesis 1"));
            assert!(readings[365 * years - 1].starts_with("2 Chronicles"), "{}", readings[365 * years - 1]);
        }
        let books = |text: &str| {
            let mut seen: Vec<usize> = chapters_named(text).expect("named").into_iter().map(|(b, _)| b).collect();
            seen.dedup();
            seen
        };
        assert_eq!(books("Tanakh").len(), 39);
        assert_eq!(books("Torah"), [0, 1, 2, 3, 4]);
        assert_eq!(books("Prophets")[..8], [5, 6, 8, 9, 10, 11, 22, 23]);
        assert_eq!(books("Writings"), [18, 19, 17, 21, 7, 24, 20, 16, 26, 14, 15, 12, 13]);
        assert_eq!(chapters_named("Tanakh, NT").expect("named").len(), 1189);
        assert!(straight.tracks[0].readings[364].ends_with("-22"));
    }

    #[test]
    fn a_plan_between_two_dates_is_as_long_as_they_are_apart() {
        assert_eq!(days_between("2027-01-01", "2027-01-01"), Some(1));
        assert_eq!(days_between("2027-01-01", "2027-12-31"), Some(365));
        assert_eq!(days_between("2028-01-01", "2028-12-31"), Some(366));
        assert_eq!(days_between("2026-12-22", "2027-03-31"), Some(100));
        assert_eq!(days_between("2027-03-31", "2027-03-30"), None);
        assert_eq!(day_number("2027-02-29"), None);
        assert_eq!(date_read("2027-03-31"), "31 Mar 2027");

        for ready in [Ready::Straight, Ready::Chronological, Ready::OldAndNew, Ready::Tanakh] {
            for (from, to, days) in [
                ("2027-01-01", "2027-01-07", 7),
                ("2027-01-01", "2027-03-31", 90),
                ("2027-01-01", "2028-06-30", 547),
                ("2027-01-01", "2032-12-31", 2192),
            ] {
                let plan = ready.make_between(from, to).expect("a plan");
                assert_eq!(plan.length(), Some(days), "{}", plan.name);
                let mut counted = HashMap::new();
                for track in &plan.tracks {
                    assert_eq!(track.readings.len(), days, "{}", plan.name);
                    assert!(track.readings.iter().all(|r| !r.is_empty()), "{} has a day with nothing", plan.name);
                    count(&track.readings, &mut counted);
                }
                let old_only = ready == Ready::Tanakh;
                each_verse(|book| u32::from(!old_only || book < MATTHEW), &counted, &plan.name);
            }
        }
        assert!(Ready::MCheyne.make_between("2027-01-01", "2027-03-31").is_none());
        assert!(Ready::MCheyne.make_between("2027-01-01", "2027-12-31").is_some());
        assert!(Ready::Straight.make_between("2027-01-01", "2047-01-01").is_none());

        let mut plan = Ready::Straight.make_between("2027-01-01", "2027-03-31").expect("a plan");
        assert_eq!(plan.name, "Straight through, 1 Jan 2027 to 31 Mar 2027");
        assert_eq!(plan.pace("2026-12-25").as_deref(), Some("begins 1 Jan 2027"));
        assert_eq!(plan.pace("2027-01-01").as_deref(), None::<&str>);
        assert_eq!(plan.pace("2027-01-04").as_deref(), Some("3 days behind"));
        plan.day = 4;
        assert_eq!(plan.pace("2027-01-04").as_deref(), Some("1 day ahead"));
        plan.finished = vec!["2027-01-04".into()];
        assert_eq!(plan.pace("2027-01-04").as_deref(), None::<&str>);
        plan.finished.clear();
        // After the last date it is behind by what is left and no more.
        assert_eq!(plan.pace("2028-01-01").as_deref(), Some("85 days behind"));
        assert_eq!(Ready::Straight.make(1).pace("2027-01-04"), None);
        let text = toml::to_string(&plan).expect("written");
        assert_eq!(toml::from_str::<Plan>(&text).expect("read"), plan);
    }

    #[test]
    fn the_days_a_plan_was_read_on_make_runs_and_a_count_of_chapters() {
        let mut plan = Ready::MCheyne.make(1);
        assert_eq!((plan.streak("2026-12-22"), plan.longest_streak()), (0, 0));
        for date in ["2026-12-10", "2026-12-11", "2026-12-12", "2026-12-20", "2026-12-21"] {
            for track in 0..4 {
                plan.mark(track, date);
            }
        }
        assert_eq!(plan.day, 5);
        // Yesterday's run stands while today's is still to do.
        assert_eq!(plan.streak("2026-12-22"), 2);
        assert_eq!(plan.streak("2026-12-23"), 0);
        assert_eq!(plan.longest_streak(), 3);
        assert!(plan.read_on("2026-12-21") && !plan.read_on("2026-12-22"));
        let chapters = plan.chapters_by_day();
        assert_eq!(chapters.len(), 5);
        // Genesis 1, Matthew 1, Ezra 1 and Acts 1 on the first day.
        assert_eq!(chapters["2026-12-10"], 4);
        // Moved on by hand, the dates are those of the days just before.
        plan.move_to(10);
        assert_eq!(plan.chapters_by_day().len(), plan.finished.len().min(9));
    }

    #[test]
    fn a_day_is_about_the_same_length_as_any_other() {
        let plan = Ready::Straight.make(1);
        let lengths: Vec<u32> = plan.tracks[0]
            .readings
            .iter()
            .map(|r| bible::parse_passages(r).expect("passages").iter().map(Passage::count).sum())
            .collect();
        // 31,102 verses over 365 days is 85 a day; Psalm 119 alone is 176.
        assert!(lengths.iter().all(|n| (20..=180).contains(n)), "{lengths:?}");
    }

    #[test]
    fn a_plan_moves_on_when_the_day_has_been_read() {
        let mut plan = Plan {
            name: "Mine".into(),
            tracks: vec![
                track_of("Psalms", &chapters_named("Psalms 1-3").expect("psalms"), 1, true),
                track_of("Gospel", &chapters_named("Mark 1-8").expect("mark"), 2, false),
            ],
            ..Plan::default()
        };
        assert_eq!(plan.length(), Some(4));
        let today: Vec<&str> = plan.today().iter().map(|t| t.2).collect();
        assert_eq!(today, ["Psalm 1", "Mark 1-2"]);
        assert!(!plan.mark(0, "2026-12-22"));
        assert_eq!(plan.day, 0);
        assert!(plan.mark(1, "2026-12-22"));
        assert_eq!(plan.day, 1);
        assert_eq!(plan.finished, ["2026-12-22"]);
        // The psalms come round again while the Gospel lasts.
        plan.move_to(4);
        let today: Vec<&str> = plan.today().iter().map(|t| t.2).collect();
        assert_eq!(today, ["Psalm 1", "Mark 7-8"]);
        assert!(plan.take_back());
        assert_eq!(plan.day, 2);
        plan.move_to(99);
        assert!(plan.done());
        assert!(plan.today().is_empty());
        let text = toml::to_string(&plan).expect("written");
        assert_eq!(toml::from_str::<Plan>(&text).expect("read"), plan);
    }

    #[test]
    fn what_a_track_takes_in_is_read_from_what_is_typed() {
        assert_eq!(chapters_named("Psalms").map(|c| c.len()), Some(150));
        assert_eq!(chapters_named("Matthew-John").map(|c| c.len()), Some(89));
        assert_eq!(chapters_named("NT").map(|c| c.len()), Some(260));
        assert_eq!(chapters_named("Isaiah 40-66, Jude").map(|c| c.len()), Some(28));
        assert_eq!(chapters_named("1 John - 3 John").map(|c| c.len()), Some(7));
        assert_eq!(chapters_named("nothing"), None);
        let track = track_of("Mixed", &chapters_named("Jude, Revelation 1-3").expect("chapters"), 2, false);
        assert_eq!(track.readings, ["Jude; Revelation 1", "Revelation 2-3"]);
    }
}
