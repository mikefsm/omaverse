//! Reading a text through: what is known of its words, and a plan for getting
//! through all of it.
//!
//! Two things are kept. The first is how well each *form* is known -- not each
//! dictionary word but each inflected spelling of it, since knowing the present
//! of a verb is not knowing its aorist passive. A form has a grade from 0 to 5,
//! and only the reader gives it one: nothing is promoted for being common or
//! for having been scrolled past.
//!
//! The second is a plan: a list of passages in the order they are to be read,
//! and a place in it. A day's reading is the passages of the day before, read
//! again, and then some new ones, so everything is read twice. The place moves
//! when all of that has been read, and at no other time. A pace is only a
//! target; a missed week leaves nothing overdue.
//!
//! Nothing here is a widget.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The folder in the Library where reading is kept, out of the way of the
/// documents but beside them, so that it travels with them.
pub fn folder(library: &Path) -> PathBuf {
    library.join(".omaverse")
}

// ---- what is known -------------------------------------------------------

/// What each grade is called.
pub const GRADES: [&str; 6] = ["Unknown", "Seen", "Recognized", "Effortful", "Recalled", "Confident"];

/// A form's name in the store: the language, the dictionary form, and the
/// parsing. Two texts in one language share their forms.
pub fn form_key(greek: bool, lemma: &str, parse: &str) -> String {
    format!("{}\t{}\t{}", if greek { "g" } else { "h" }, lemma.trim(), parse.trim())
}

/// How well each form is known.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Knowledge {
    grades: HashMap<String, u8>,
    /// Whether anything has changed since it was last written out.
    pub dirty: bool,
}

impl Knowledge {
    pub fn file(library: &Path) -> PathBuf {
        folder(library).join("known.tsv")
    }

    pub fn read(text: &str) -> Knowledge {
        let mut grades = HashMap::new();
        for line in text.lines() {
            let Some((grade, key)) = line.split_once('\t') else { continue };
            if let Ok(grade) = grade.parse::<u8>() {
                grades.insert(key.to_string(), grade.min(5));
            }
        }
        Knowledge { grades, dirty: false }
    }

    pub fn write(&self) -> String {
        let mut lines: Vec<String> =
            self.grades.iter().map(|(key, grade)| format!("{grade}\t{key}")).collect();
        lines.sort();
        lines.join("\n") + "\n"
    }

    pub fn load(library: &Path) -> Knowledge {
        std::fs::read_to_string(Knowledge::file(library))
            .map(|text| Knowledge::read(&text))
            .unwrap_or_default()
    }

    pub fn save(&mut self, library: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder(library))?;
        crate::atomic_write(&Knowledge::file(library), self.write().as_bytes())?;
        self.dirty = false;
        Ok(())
    }

    pub fn grade(&self, key: &str) -> u8 {
        self.grades.get(key).copied().unwrap_or(0)
    }

    pub fn set(&mut self, key: &str, grade: u8) {
        let grade = grade.min(5);
        if self.grade(key) != grade {
            self.grades.insert(key.to_string(), grade);
            self.dirty = true;
        }
    }

    /// A form met on the page has been seen, if it was nothing before. Being
    /// seen is the one thing that happens without being said.
    pub fn see(&mut self, key: &str) {
        if self.grade(key) == 0 {
            self.set(key, 1);
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.grades.len()
    }
}

// ---- the plan ------------------------------------------------------------

/// One sitting that was finished: the day, and the passages that were new in
/// it. They are kept as they are cited and not by their place in the list, so
/// that the list can be edited without the reviews going astray.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sitting {
    pub date: String,
    pub new: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Which text, by its key.
    pub corpus: String,
    /// New passages in a sitting.
    pub per_day: u8,
    /// Sittings in a week, for saying when the plan would end. Nought is
    /// self-paced: no target and no end date.
    pub days_per_week: u8,
    /// The next passage that has not been read.
    #[serde(default)]
    pub place: usize,
    /// Every passage, in order, as it would be cited: `John 1:1-9`. The list
    /// is the schedule, and may be edited by hand.
    pub readings: Vec<String>,
    #[serde(default)]
    pub sittings: Vec<Sitting>,
    /// The passages of the next sitting that have been read through already.
    #[serde(default)]
    pub done: Vec<String>,
    /// Every reading through of a passage, new or again, and its day.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log: Vec<Read>,
}

/// A passage read through, and the day it was.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Read {
    pub date: String,
    pub reading: String,
}

/// How many verses a passage has, as it is cited: `John 1:1-13` has thirteen.
/// A passage of the plan never runs from one chapter into the next.
pub fn verses_in(reading: &str) -> u32 {
    let verses = reading.rsplit(':').next().unwrap_or("");
    let mut ends = verses.split('-').map(|n| n.trim().parse::<u32>().ok());
    match (ends.next().flatten(), ends.next().flatten()) {
        (Some(from), Some(to)) if to >= from => to - from + 1,
        _ => 1,
    }
}

/// What there is to read in a sitting.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Today {
    /// What was new the day before, to be read again.
    pub review: Vec<String>,
    pub new: Vec<String>,
}

impl Plan {
    pub fn file(library: &Path) -> PathBuf {
        folder(library).join("plan.toml")
    }

    pub fn load(library: &Path) -> Option<Plan> {
        let text = std::fs::read_to_string(Plan::file(library)).ok()?;
        let mut plan: Plan = toml::from_str(&text).ok()?;
        plan.place = plan.place.min(plan.readings.len());
        plan.per_day = plan.per_day.max(1);
        Some(plan)
    }

    pub fn save(&self, library: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(folder(library))?;
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::atomic_write(&Plan::file(library), text.as_bytes())
    }

    pub fn finished(&self) -> bool {
        self.place >= self.readings.len()
    }

    /// The reading that is next: what was new last time, to be read again,
    /// and then the new passages. It does not depend on the day.
    pub fn today(&self) -> Today {
        let review = self.sittings.last().map(|s| s.new.clone()).unwrap_or_default();
        let place = self.place.min(self.readings.len());
        let end = (place + self.per_day.max(1) as usize).min(self.readings.len());
        Today { review, new: self.readings[place..end].to_vec() }
    }

    /// The sitting is done: its new passages are read, and the place moves
    /// past them.
    pub fn finish(&mut self, date: &str) {
        let new = self.today().new;
        if new.is_empty() {
            return;
        }
        self.place += new.len();
        self.done.clear();
        self.sittings.push(Sitting { date: date.to_string(), new });
    }

    /// A passage of the next sitting has been read through, on this day.
    pub fn mark_read(&mut self, reading: &str, date: &str) {
        if !self.done.iter().any(|r| r == reading) {
            self.done.push(reading.to_string());
        }
        let read = Read { date: date.to_string(), reading: reading.to_string() };
        if !self.log.contains(&read) {
            self.log.push(read);
        }
    }

    /// How many verses were read on each day. A day from before readings
    /// were written down one by one is counted by what was new on it.
    pub fn verses_by_day(&self) -> HashMap<String, u32> {
        let mut days: HashMap<String, u32> = HashMap::new();
        for read in &self.log {
            *days.entry(read.date.clone()).or_default() += verses_in(&read.reading);
        }
        for sitting in &self.sittings {
            if !self.log.iter().any(|read| read.date == sitting.date) {
                *days.entry(sitting.date.clone()).or_default() += sitting.new.iter().map(|r| verses_in(r)).sum::<u32>();
            }
        }
        days
    }

    /// The dates on which a sitting was finished.
    pub fn finished_days(&self) -> Vec<String> {
        self.sittings.iter().map(|s| s.date.clone()).collect()
    }

    /// The days on which a day's reading was finished, as counts of days.
    fn days_done(&self) -> std::collections::BTreeSet<i64> {
        self.sittings.iter().filter_map(|s| crate::sermons::read_day(&s.date)).collect()
    }

    /// How many days running the reading has been done, up to today; or up
    /// to yesterday, while today's is still to do.
    pub fn streak(&self, today: &str) -> u32 {
        let done = self.days_done();
        let Some(today) = crate::sermons::read_day(today) else { return 0 };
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
        for day in self.days_done() {
            run = if before == Some(day - 1) { run + 1 } else { 1 };
            longest = longest.max(run);
            before = Some(day);
        }
        longest
    }

    /// Whether everything in the next sitting has been read through.
    pub fn all_read(&self) -> bool {
        let today = self.today();
        let mut all = today.review.iter().chain(&today.new).peekable();
        all.peek().is_some() && all.all(|r| self.done.contains(r))
    }

    /// Take the last sitting back, as though it had not been finished.
    pub fn undo(&mut self) -> bool {
        let Some(last) = self.sittings.pop() else { return false };
        // Back to the first of them, wherever the list now has it.
        self.place = match last.new.first().and_then(|first| self.readings.iter().position(|r| r == first)) {
            Some(at) => at,
            None => self.place.saturating_sub(last.new.len()),
        };
        true
    }

    /// Whether a sitting has already been finished on this day.
    pub fn read_on(&self, date: &str) -> bool {
        self.sittings.last().is_some_and(|s| s.date == date)
    }

    /// How many weeks are left at this pace, if there is a pace.
    pub fn weeks_left(&self) -> Option<usize> {
        if self.days_per_week == 0 {
            return None;
        }
        let left = self.readings.len().saturating_sub(self.place);
        let a_week = self.per_day.max(1) as usize * self.days_per_week as usize;
        Some(left.div_ceil(a_week))
    }
}

/// Cut a book into passages of about `size` verses. Each chapter is divided
/// evenly, so a chapter of twenty-five verses with a size of ten is cut into
/// three passages of eight or nine and not into ten, ten and five; and a
/// passage never runs from one chapter into the next.
pub fn cut(book: &str, chapters: &[u16], size: u16) -> Vec<String> {
    let size = size.max(1) as f64;
    let mut out = Vec::new();
    for (n, verses) in chapters.iter().enumerate() {
        let (chapter, verses) = (n + 1, *verses as usize);
        if verses == 0 {
            continue;
        }
        let pieces = ((verses as f64 / size).round() as usize).clamp(1, verses);
        let mut from = 1;
        for piece in 0..pieces {
            // Spread what does not divide evenly over the first pieces.
            let to = from + verses / pieces - 1 + usize::from(piece < verses % pieces);
            out.push(match (from == to, chapters.len()) {
                // A book of one chapter is cited by verse alone.
                (true, 1) => format!("{book} {from}"),
                (false, 1) => format!("{book} {from}-{to}"),
                (true, _) => format!("{book} {chapter}:{from}"),
                (false, _) => format!("{book} {chapter}:{from}-{to}"),
            });
            from = to + 1;
        }
    }
    out
}

/// Where in a list of readings a passage is: the first reading in its book
/// that reaches it. `Mark 4` finds the reading Mark 4:1 is in.
pub fn find_place(readings: &[String], wanted: &str) -> Option<usize> {
    // A bare number is a chapter where the book has chapters, and a verse
    // where it has not: try it as a chapter first.
    let wanted = wanted.trim();
    if !wanted.contains(':') {
        if let Some(at) = place_of(readings, &format!("{wanted}:1")) {
            return Some(at);
        }
    }
    place_of(readings, wanted)
}

fn place_of(readings: &[String], wanted: &str) -> Option<usize> {
    use crate::reference::Reference;
    let wanted = Reference::parse(wanted)?;
    let book = wanted.book.as_ref()?.to_lowercase();
    let from = (wanted.start.chapter, wanted.start.verse);
    readings.iter().position(|reading| {
        Reference::parse(reading).is_some_and(|r| {
            r.book.as_ref().is_some_and(|b| b.to_lowercase() == book) && (r.end.chapter, r.end.verse) >= from
        })
    })
}

/// The New Testament's books from the plainest Greek to the hardest, as
/// teachers of Greek commonly rank them: John's writings first, then the
/// other narratives and the shorter letters, with Hebrews and the letters
/// nearest to literary Greek last. It is a place to begin; the order is the
/// reader's to change.
pub const EASIER_FIRST: [&str; 27] = [
    "John", "1 John", "2 John", "3 John", "Philemon", "Mark", "Matthew", "Revelation",
    "1 Thessalonians", "2 Thessalonians", "Philippians", "Colossians", "Ephesians", "Galatians",
    "Romans", "1 Corinthians", "2 Corinthians", "Luke", "Acts", "1 Timothy", "2 Timothy", "Titus",
    "James", "1 Peter", "Jude", "2 Peter", "Hebrews",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(readings: usize, per_day: u8) -> Plan {
        Plan {
            corpus: "greek-nt".into(),
            per_day,
            days_per_week: 7,
            place: 0,
            readings: (1..=readings).map(|n| format!("John {n}:1-9")).collect(),
            sittings: Vec::new(),
            log: Vec::new(),
            done: Vec::new(),
        }
    }

    #[test]
    fn a_form_is_only_known_as_well_as_it_was_said_to_be() {
        let mut known = Knowledge::default();
        let key = form_key(true, "λόγος", "noun nom sg masc");
        assert_eq!(known.grade(&key), 0);
        known.see(&key);
        assert_eq!(known.grade(&key), 1, "met on the page");
        known.set(&key, 4);
        known.see(&key);
        assert_eq!(known.grade(&key), 4, "meeting it again does not take a grade away");
        // Another form of the same word is another thing to know.
        assert_eq!(known.grade(&form_key(true, "λόγος", "noun gen sg masc")), 0);
        // And Hebrew is kept apart from Greek.
        assert_ne!(form_key(true, "a", "noun"), form_key(false, "a", "noun"));
    }

    #[test]
    fn what_is_known_is_written_and_read_back() {
        let mut known = Knowledge::default();
        known.set(&form_key(true, "λόγος", "noun nom sg masc"), 4);
        known.set(&form_key(false, "אֱלֹהִים", "noun mp abs"), 2);
        assert!(known.dirty);
        let back = Knowledge::read(&known.write());
        assert_eq!(back.grade(&form_key(true, "λόγος", "noun nom sg masc")), 4);
        assert_eq!(back.grade(&form_key(false, "אֱלֹהִים", "noun mp abs")), 2);
        assert_eq!(back.len(), 2);
        assert!(!back.dirty);
    }

    fn r(at: &[usize]) -> Vec<String> {
        at.iter().map(|n| format!("John {}:1-9", n + 1)).collect()
    }

    #[test]
    fn every_passage_is_read_again_the_day_after() {
        let mut p = plan(10, 1);
        assert_eq!(p.today(), Today { review: vec![], new: r(&[0]) });
        p.finish("2026-12-18");
        assert_eq!(p.today(), Today { review: r(&[0]), new: r(&[1]) });
        p.finish("2026-12-19");
        // The first passage has been read twice, and drops out.
        assert_eq!(p.today(), Today { review: r(&[1]), new: r(&[2]) });
        p.finish("2026-12-20");
        assert_eq!(p.today(), Today { review: r(&[2]), new: r(&[3]) });
    }

    #[test]
    fn the_place_moves_only_when_a_sitting_is_finished() {
        let mut p = plan(5, 2);
        assert_eq!(p.today().new, r(&[0, 1]));
        // A week goes by; nothing is overdue.
        assert_eq!(p.today().new, r(&[0, 1]));
        p.finish("2026-12-18");
        assert!(p.read_on("2026-12-18") && !p.read_on("2026-12-19"));
        p.finish("2026-12-19");
        assert_eq!(p.today().new, r(&[4]), "the last sitting is as long as what is left");
        p.finish("2026-12-20");
        assert!(p.finished());
        assert!(p.today().new.is_empty());
        p.finish("2026-12-21");
        assert_eq!(p.sittings.len(), 3, "there is nothing to finish after the end");
    }

    #[test]
    fn passages_are_ticked_off_until_the_sitting_is_finished() {
        let mut p = plan(5, 1);
        p.finish("2026-12-18");
        assert!(!p.all_read());
        p.mark_read("John 1:1-9", "2026-12-19");
        p.mark_read("John 1:1-9", "2026-12-19");
        assert_eq!(p.done.len(), 1);
        assert!(!p.all_read(), "the new one is still to read");
        p.mark_read("John 2:1-9", "2026-12-19");
        assert!(p.all_read());
        // Eighteen verses that day, the nine read again among them; and the
        // day before, which was not written down, counted by what was new.
        assert_eq!(p.verses_by_day().get("2026-12-19"), Some(&18));
        assert_eq!(p.verses_by_day().get("2026-12-18"), Some(&9));
        p.finish("2026-12-19");
        assert!(p.done.is_empty() && !p.all_read());
    }

    #[test]
    fn days_running_are_counted() {
        let mut p = plan(10, 1);
        assert_eq!(p.streak("2026-12-19"), 0);
        for day in ["2026-12-10", "2026-12-11", "2026-12-12", "2026-12-17", "2026-12-18"] {
            p.finish(day);
        }
        // Today's not yet done: the run stands as it did yesterday.
        assert_eq!(p.streak("2026-12-19"), 2);
        p.finish("2026-12-19");
        assert_eq!(p.streak("2026-12-19"), 3);
        // A day missed, and it is over.
        assert_eq!(p.streak("2026-12-21"), 0);
        assert_eq!(p.longest_streak(), 3);
        assert_eq!(verses_in("John 1:14-26"), 13);
        assert_eq!(verses_in("Jude 5"), 1);
    }

    #[test]
    fn a_sitting_can_be_taken_back() {
        let mut p = plan(6, 2);
        p.finish("2026-12-18");
        p.finish("2026-12-19");
        assert_eq!(p.place, 4);
        assert!(p.undo());
        assert_eq!(p.place, 2);
        assert_eq!(p.today(), Today { review: r(&[0, 1]), new: r(&[2, 3]) });
        assert!(p.undo());
        assert!(!p.undo(), "nothing left to take back");
        assert_eq!(p.place, 0);
    }

    #[test]
    fn editing_the_list_leaves_the_reviews_alone() {
        let mut p = plan(6, 1);
        p.finish("2026-12-18");
        p.readings.insert(0, "Mark 1:1-8".into());
        p.place += 1;
        assert_eq!(p.today(), Today { review: r(&[0]), new: r(&[1]) });
        assert!(p.undo());
        assert_eq!(p.place, 1, "back to the passage itself, where it now is");
    }

    #[test]
    fn a_place_is_found_by_citing_it() {
        let list: Vec<String> =
            ["John 1:1-9", "John 1:10-18", "John 2:1-12", "Mark 1:1-8", "Jude 1-13", "Jude 14-25"]
                .iter()
                .map(|s| s.to_string())
                .collect();
        assert_eq!(find_place(&list, "John 1:12"), Some(1));
        assert_eq!(find_place(&list, "john 2"), Some(2));
        assert_eq!(find_place(&list, "Mark 1:1"), Some(3));
        assert_eq!(find_place(&list, "Jude 20"), Some(5));
        assert_eq!(find_place(&list, "Luke 1:1"), None);
        assert_eq!(find_place(&list, "John 9:1"), None);
    }

    #[test]
    fn changing_the_pace_does_not_move_the_place() {
        let mut p = plan(100, 1);
        p.finish("2026-12-18");
        p.per_day = 2;
        p.days_per_week = 5;
        assert_eq!(p.place, 1);
        assert_eq!(p.today().new, r(&[1, 2]));
        assert_eq!(p.weeks_left(), Some(10));
        p.days_per_week = 0;
        assert_eq!(p.weeks_left(), None);
    }

    #[test]
    fn a_chapter_is_cut_evenly_and_never_across_its_end() {
        assert_eq!(cut("John", &[25], 10), ["John 1-9", "John 10-17", "John 18-25"]);
        assert_eq!(
            cut("John", &[51, 25], 10),
            [
                "John 1:1-11", "John 1:12-21", "John 1:22-31", "John 1:32-41", "John 1:42-51",
                "John 2:1-9", "John 2:10-17", "John 2:18-25",
            ]
        );
        // Short chapters stay whole, and a size of one is a verse at a time.
        assert_eq!(cut("Psalms", &[6, 12], 10), ["Psalms 1:1-6", "Psalms 2:1-12"]);
        assert_eq!(cut("3 John", &[3], 1), ["3 John 1", "3 John 2", "3 John 3"]);
        // Every reading is one a reference can be made of, and none is lost.
        let all = cut("Mark", &[45, 28, 35], 10);
        let verses: usize = all
            .iter()
            .map(|r| {
                let r = crate::reference::Reference::parse(r).expect(r);
                (r.end.verse - r.start.verse + 1) as usize
            })
            .sum();
        assert_eq!(verses, 45 + 28 + 35);
    }

    #[test]
    fn a_plan_is_written_and_read_back() {
        let mut p = plan(3, 1);
        p.finish("2026-12-18");
        let text = toml::to_string(&p).unwrap();
        let back: Plan = toml::from_str(&text).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn the_easier_order_is_the_whole_new_testament_once() {
        let mut ours: Vec<&str> = EASIER_FIRST.to_vec();
        let mut all = crate::source::Corpus::GreekNt.books();
        ours.sort();
        all.sort();
        assert_eq!(ours, all);
    }
}
