//! The text of a passage, looked up rather than pasted.
//!
//! An interlinear used to begin with a trip to another program to copy the
//! passage out of it. The words, and what a lexicon and a grammar would say
//! about each one, are published openly by Tyndale House as the STEPBible
//! data: the Hebrew Old Testament and the Greek New Testament, a line per
//! word. Given a reference, this reads the words of those verses out of it.
//!
//! The data is fetched the first time a part of the Bible is asked for and
//! kept on this machine. It is not shipped with Omaverse: its makers ask that
//! copies not be posted elsewhere, so that theirs stays the one source.
//!
//! The Septuagint is Rahlfs' text with the morphology made by the CATSS
//! project at the University of Pennsylvania, as gathered and glossed in
//! `eliranwong/LXX-Rahlfs-1935`. Its terms are narrower: it is for study, not
//! for commerce, and each person who takes a copy is asked to send CCAT a
//! signed declaration. So it too is fetched to this machine and never passed
//! on. It comes as several lists of the same length, a word to a line, which
//! are joined into one file as they arrive.

use crate::interlinear::{Interlinear, Language, Word};
use crate::reference::Reference;
use std::path::PathBuf;

/// What the data's licence asks to be said wherever it is used.
pub const CREDIT: &str =
    "Tyndale House, Cambridge / STEPBible.org, CC BY 4.0 — STEPBible.github.io/STEPBible-Data";

/// The same for the Septuagint, whose terms are its own.
pub const CREDIT_LXX: &str = "Septuaginta, ed. A. Rahlfs (1935); morphology by CATSS/CCAT, University of Pennsylvania; \
gathered and glossed by Eliran Wong, CC BY-NC-SA 4.0 — github.com/eliranwong/LXX-Rahlfs-1935. Not for commercial use.";

const LXX_BASE: &str = "https://raw.githubusercontent.com/eliranwong/LXX-Rahlfs-1935/master/";

/// The lists the Septuagint comes as, each numbered a word to a line: the
/// words, their dictionary forms, their parsing, their glosses, where each
/// verse begins, and the two halves of the table that says which verse of
/// Rahlfs answers to which verse of an English Bible.
const LXX_PIECES: [&str; 7] = [
    "01_wordlist_unicode/text_accented.csv",
    "02_lexemes/OSSP_lexemes.csv",
    "03a_morphology_with_JTauber_patches/patched_623693.csv",
    "06_English_gloss/beta.csv",
    "08_versification/ossp/versification_original.csv",
    "08_versification/map_NRSV.csv",
    "08_versification/map_Rahlfs.csv",
];

/// Which body of text a part belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text {
    Hebrew,
    GreekNt,
    Septuagint,
}

const BASE: &str =
    "https://raw.githubusercontent.com/STEPBible/STEPBible-Data/master/Translators%20Amalgamated%20OT%2BNT/";

/// One of the files the text comes in.
#[derive(Debug, PartialEq, Eq)]
pub struct Part {
    /// The file's name, upstream and on this machine.
    pub file: &'static str,
    pub megabytes: u32,
    text: Text,
}

static PARTS: [Part; 7] = [
    Part { file: "TAHOT Gen-Deu - Translators Amalgamated Hebrew OT - STEPBible.org CC BY.txt", megabytes: 18, text: Text::Hebrew },
    Part { file: "TAHOT Jos-Est - Translators Amalgamated Hebrew OT - STEPBible.org CC BY.txt", megabytes: 24, text: Text::Hebrew },
    Part { file: "TAHOT Job-Sng - Translators Amalgamated Hebrew OT - STEPBible.org CC BY.txt", megabytes: 10, text: Text::Hebrew },
    Part { file: "TAHOT Isa-Mal - Translators Amalgamated Hebrew OT - STEPBible.org CC BY.txt", megabytes: 18, text: Text::Hebrew },
    Part { file: "TAGNT Mat-Jhn - Translators Amalgamated Greek NT - STEPBible.org CC-BY.txt", megabytes: 14, text: Text::GreekNt },
    Part { file: "TAGNT Act-Rev - Translators Amalgamated Greek NT - STEPBible.org CC-BY.txt", megabytes: 16, text: Text::GreekNt },
    Part { file: "Septuagint - Rahlfs 1935 with CATSS morphology.tsv", megabytes: 52, text: Text::Septuagint },
];

/// Where in `PARTS` the Septuagint is.
const LXX: usize = 6;

impl Part {
    /// Where the file is kept once fetched.
    pub fn local(&self) -> PathBuf {
        texts_dir().join(self.file)
    }

    /// What has to be fetched to make the file: each address, and where to
    /// put what comes from it until all of it has arrived.
    pub fn downloads(&self) -> Vec<(String, PathBuf)> {
        match self.text {
            Text::Septuagint => LXX_PIECES
                .iter()
                .enumerate()
                .map(|(n, piece)| {
                    (format!("{LXX_BASE}{piece}"), texts_dir().join(format!("septuagint-{n}.part")))
                })
                .collect(),
            _ => vec![(
                format!("{BASE}{}", self.file.replace(' ', "%20")),
                self.local().with_extension("part"),
            )],
        }
    }

    /// Turn what was fetched into the file. Until this has run the file does
    /// not exist, so a fetch that stopped halfway is never taken for the text.
    pub fn assemble(&self) -> std::io::Result<()> {
        let fetched = self.downloads();
        if self.text != Text::Septuagint {
            return std::fs::rename(&fetched[0].1, self.local());
        }
        let mut lists = Vec::new();
        for (_, path) in &fetched {
            lists.push(std::fs::read_to_string(path)?);
        }
        let joined = join_septuagint(&lists).ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "the Septuagint's lists do not line up with each other",
            )
        })?;
        crate::atomic_write(&self.local(), joined.as_bytes())?;
        self.discard();
        Ok(())
    }

    /// Clear away whatever a fetch left behind.
    pub fn discard(&self) {
        for (_, path) in self.downloads() {
            let _ = std::fs::remove_file(path);
        }
    }

    /// What this part is, for telling someone it is being fetched.
    pub fn describe(&self) -> &'static str {
        match self.text {
            Text::Hebrew => "STEPBible Hebrew Old Testament",
            Text::GreekNt => "STEPBible Greek New Testament",
            Text::Septuagint => "Rahlfs Septuagint",
        }
    }

    /// What taking a copy asks of the person taking it, where it asks
    /// anything, to be said before it is fetched.
    pub fn asks(&self) -> &'static str {
        match self.text {
            Text::Septuagint => ". For study, not commerce; its terms ask you to send CCAT a user declaration",
            _ => "",
        }
    }

    /// Whose text this is, to be written into every sheet made from it.
    pub fn credit(&self) -> &'static str {
        match self.text {
            Text::Septuagint => CREDIT_LXX,
            _ => CREDIT,
        }
    }
}

/// Join the Septuagint's lists into one file: first the table of verses that
/// are numbered differently in English, each line marked `@`, then a line for
/// every word, headed by the verse of Rahlfs it stands in.
fn join_septuagint(lists: &[String]) -> Option<String> {
    let [words, lemmas, parsings, glosses, verses, english, rahlfs] = lists else { return None };
    let column = |list: &str| -> Vec<String> {
        list.lines()
            .map(|l| l.trim_start_matches('\u{feff}'))
            // The number, then the value; the list of words gives the number
            // twice, so the value is whatever comes last.
            .map(|l| l.rsplit('\t').next().unwrap_or("").trim().to_string())
            .collect()
    };
    let (words, lemmas, parsings, glosses) =
        (column(words), column(lemmas), column(parsings), column(glosses));
    if words.is_empty()
        || [lemmas.len(), parsings.len(), glosses.len()].iter().any(|n| *n != words.len())
    {
        return None;
    }
    let (english, rahlfs): (Vec<&str>, Vec<&str>) = (english.lines().collect(), rahlfs.lines().collect());
    if english.len() != rahlfs.len() {
        return None;
    }

    let mut out = String::with_capacity(words.len() * 64);
    for (e, r) in english.iter().zip(&rahlfs) {
        out.push_str(&format!("@\t{}\t{}\n", e.trim_start_matches('\u{feff}').trim_end(), r.trim_end()));
    }
    // Each verse is listed by the number of its first word.
    let mut starts = verses.lines().filter_map(|l| {
        let (at, verse) = l.trim_start_matches('\u{feff}').split_once('\t')?;
        Some((at.trim().parse::<usize>().ok()?, verse.trim()))
    });
    let mut next = starts.next();
    let mut verse = "";
    for (n, word) in words.iter().enumerate() {
        while let Some((at, begins)) = next {
            if at > n + 1 {
                break;
            }
            verse = begins;
            next = starts.next();
        }
        let gloss = glosses[n].replace("<br>", " ");
        out.push_str(&format!("{verse}\t{word}\t{}\t{}\t{gloss}\n", lemmas[n], parsings[n]));
    }
    Some(out)
}

pub fn texts_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("omaverse").join("texts")
}

/// The books, as the data names them, the part each is in, and the ways a
/// reference might spell them.
const BOOKS: &[(&str, usize, &[&str])] = &[
    ("Gen", 0, &["genesis", "gen", "gn"]),
    ("Exo", 0, &["exodus", "exod", "exo", "ex"]),
    ("Lev", 0, &["leviticus", "lev", "lv"]),
    ("Num", 0, &["numbers", "num", "nm"]),
    ("Deu", 0, &["deuteronomy", "deut", "deu", "dt"]),
    ("Jos", 1, &["joshua", "josh", "jos"]),
    ("Jdg", 1, &["judges", "judg", "jdg"]),
    ("Rut", 1, &["ruth", "rut", "ru"]),
    ("1Sa", 1, &["1samuel", "1sam", "1sa"]),
    ("2Sa", 1, &["2samuel", "2sam", "2sa"]),
    ("1Ki", 1, &["1kings", "1kgs", "1ki"]),
    ("2Ki", 1, &["2kings", "2kgs", "2ki"]),
    ("1Ch", 1, &["1chronicles", "1chron", "1chr", "1ch"]),
    ("2Ch", 1, &["2chronicles", "2chron", "2chr", "2ch"]),
    ("Ezr", 1, &["ezra", "ezr"]),
    ("Neh", 1, &["nehemiah", "neh"]),
    ("Est", 1, &["esther", "esth", "est"]),
    ("Job", 2, &["job"]),
    ("Psa", 2, &["psalms", "psalm", "psa", "ps", "pss"]),
    ("Pro", 2, &["proverbs", "prov", "pro", "prv"]),
    ("Ecc", 2, &["ecclesiastes", "eccl", "eccles", "ecc", "qoheleth"]),
    ("Sng", 2, &["songofsongs", "songofsolomon", "song", "sng", "canticles", "cant"]),
    ("Isa", 3, &["isaiah", "isa", "is"]),
    ("Jer", 3, &["jeremiah", "jer"]),
    ("Lam", 3, &["lamentations", "lam"]),
    ("Ezk", 3, &["ezekiel", "ezek", "ezk"]),
    ("Dan", 3, &["daniel", "dan", "dn"]),
    ("Hos", 3, &["hosea", "hos"]),
    ("Jol", 3, &["joel", "jol"]),
    ("Amo", 3, &["amos", "amo", "am"]),
    ("Oba", 3, &["obadiah", "obad", "oba", "ob"]),
    ("Jon", 3, &["jonah", "jon"]),
    ("Mic", 3, &["micah", "mic"]),
    ("Nam", 3, &["nahum", "nah", "nam"]),
    ("Hab", 3, &["habakkuk", "hab"]),
    ("Zep", 3, &["zephaniah", "zeph", "zep"]),
    ("Hag", 3, &["haggai", "hag"]),
    ("Zec", 3, &["zechariah", "zech", "zec"]),
    ("Mal", 3, &["malachi", "mal"]),
    ("Mat", 4, &["matthew", "matt", "mat", "mt"]),
    ("Mrk", 4, &["mark", "mrk", "mk"]),
    ("Luk", 4, &["luke", "luk", "lk"]),
    ("Jhn", 4, &["john", "jhn", "jn"]),
    ("Act", 5, &["acts", "act"]),
    ("Rom", 5, &["romans", "rom", "rm"]),
    ("1Co", 5, &["1corinthians", "1cor", "1co"]),
    ("2Co", 5, &["2corinthians", "2cor", "2co"]),
    ("Gal", 5, &["galatians", "gal"]),
    ("Eph", 5, &["ephesians", "eph"]),
    ("Php", 5, &["philippians", "phil", "php"]),
    ("Col", 5, &["colossians", "col"]),
    ("1Th", 5, &["1thessalonians", "1thess", "1thes", "1th"]),
    ("2Th", 5, &["2thessalonians", "2thess", "2thes", "2th"]),
    ("1Ti", 5, &["1timothy", "1tim", "1ti"]),
    ("2Ti", 5, &["2timothy", "2tim", "2ti"]),
    ("Tit", 5, &["titus", "tit"]),
    ("Phm", 5, &["philemon", "philem", "phlm", "phm"]),
    ("Heb", 5, &["hebrews", "heb"]),
    ("Jas", 5, &["james", "jas", "jms"]),
    ("1Pe", 5, &["1peter", "1pet", "1pe"]),
    ("2Pe", 5, &["2peter", "2pet", "2pe"]),
    ("1Jn", 5, &["1john", "1jn", "1jhn"]),
    ("2Jn", 5, &["2john", "2jn", "2jhn"]),
    ("3Jn", 5, &["3john", "3jn", "3jhn"]),
    ("Jud", 5, &["jude", "jud"]),
    ("Rev", 5, &["revelation", "rev", "apocalypse"]),
];

/// What Rahlfs' Septuagint calls the Old Testament's books, in the order of
/// `BOOKS`. Where it prints two forms of a book, this is the one it leads with.
const RAHLFS: [&str; 39] = [
    "Gen", "Exod", "Lev", "Num", "Deut", "JoshB", "JudgB", "Ruth", "1Sam", "2Sam", "1Kgs", "2Kgs",
    "1Chr", "2Chr", "Ezra", "Neh", "Esth", "Job", "Ps", "Prov", "Qoh", "Cant", "Isa", "Jer", "Lam",
    "Ezek", "DanOG", "Hos", "Joel", "Amos", "Obad", "Jonah", "Mic", "Nah", "Hab", "Zeph", "Hag",
    "Zech", "Mal",
];

/// The books only the Septuagint has, as it names them.
const GREEK_ONLY: &[(&str, &[&str])] = &[
    ("1Esdr", &["1esdras", "1esdr", "1esd"]),
    ("TobBA", &["tobit", "tob"]),
    ("Jdt", &["judith", "jdt"]),
    ("Wis", &["wisdom", "wisdomofsolomon", "wis"]),
    ("Sir", &["sirach", "sir", "ecclesiasticus", "bensira"]),
    ("Bar", &["baruch", "bar"]),
    ("EpJer", &["epistleofjeremiah", "letterofjeremiah", "epjer"]),
    ("1Mac", &["1maccabees", "1macc", "1mac"]),
    ("2Mac", &["2maccabees", "2macc", "2mac"]),
    ("3Mac", &["3maccabees", "3macc", "3mac"]),
    ("4Mac", &["4maccabees", "4macc", "4mac"]),
    ("PsSol", &["psalmsofsolomon", "pssol"]),
    ("Od", &["odes", "od"]),
    ("SusOG", &["susanna", "sus"]),
    ("BelOG", &["belandthedragon", "bel"]),
];

/// What the books are called, in the order of `BOOKS`.
const BOOK_NAMES: [&str; 66] = [
    "Genesis", "Exodus", "Leviticus", "Numbers", "Deuteronomy", "Joshua", "Judges", "Ruth",
    "1 Samuel", "2 Samuel", "1 Kings", "2 Kings", "1 Chronicles", "2 Chronicles", "Ezra",
    "Nehemiah", "Esther", "Job", "Psalms", "Proverbs", "Ecclesiastes", "Song of Songs", "Isaiah",
    "Jeremiah", "Lamentations", "Ezekiel", "Daniel", "Hosea", "Joel", "Amos", "Obadiah", "Jonah",
    "Micah", "Nahum", "Habakkuk", "Zephaniah", "Haggai", "Zechariah", "Malachi", "Matthew",
    "Mark", "Luke", "John", "Acts", "Romans", "1 Corinthians", "2 Corinthians", "Galatians",
    "Ephesians", "Philippians", "Colossians", "1 Thessalonians", "2 Thessalonians", "1 Timothy",
    "2 Timothy", "Titus", "Philemon", "Hebrews", "James", "1 Peter", "2 Peter", "1 John",
    "2 John", "3 John", "Jude", "Revelation",
];

/// A whole text that can be read through: the Greek New Testament, the
/// Hebrew Bible, or the Septuagint's translation of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corpus {
    GreekNt,
    Hebrew,
    Septuagint,
}

/// What reading through a text needs to know about the whole of it: how
/// often each dictionary form occurs, and how many verses each chapter has.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Index {
    pub counts: std::collections::HashMap<String, u32>,
    /// For each book, by name, the last verse of each of its chapters.
    pub chapters: Vec<(String, Vec<u16>)>,
}

impl Index {
    pub fn chapters_of(&self, book: &str) -> &[u16] {
        self.chapters.iter().find(|(b, _)| b == book).map(|(_, c)| c.as_slice()).unwrap_or(&[])
    }

    fn write(&self) -> String {
        let mut out = String::new();
        for (book, chapters) in &self.chapters {
            let verses: Vec<String> = chapters.iter().map(|v| v.to_string()).collect();
            out.push_str(&format!("c\t{book}\t{}\n", verses.join(" ")));
        }
        let mut counts: Vec<(&String, &u32)> = self.counts.iter().collect();
        counts.sort();
        for (lemma, count) in counts {
            out.push_str(&format!("l\t{lemma}\t{count}\n"));
        }
        out
    }

    fn read(text: &str) -> Index {
        let mut index = Index::default();
        for line in text.lines() {
            let cells: Vec<&str> = line.split('\t').collect();
            match cells.as_slice() {
                ["c", book, verses] => index.chapters.push((
                    book.to_string(),
                    verses.split(' ').filter_map(|v| v.parse().ok()).collect(),
                )),
                ["l", lemma, count] => {
                    if let Ok(count) = count.parse() {
                        index.counts.insert(lemma.to_string(), count);
                    }
                }
                _ => {}
            }
        }
        index
    }
}

/// Whether it has been asked, on this machine, if the Septuagint is wanted.
/// It is asked once: its terms are not everyone's to accept unseen.
pub fn septuagint_asked() -> bool {
    texts_dir().join("septuagint.asked").exists()
}

pub fn set_septuagint_asked() {
    let _ = std::fs::create_dir_all(texts_dir());
    let _ = std::fs::write(texts_dir().join("septuagint.asked"), "");
}

impl Corpus {
    pub fn all() -> [Corpus; 3] {
        [Corpus::GreekNt, Corpus::Hebrew, Corpus::Septuagint]
    }

    pub fn label(self) -> &'static str {
        match self {
            Corpus::GreekNt => "Greek New Testament",
            Corpus::Hebrew => "Hebrew Bible",
            Corpus::Septuagint => "Septuagint",
        }
    }

    /// What it is called in a file.
    pub fn key(self) -> &'static str {
        match self {
            Corpus::GreekNt => "greek-nt",
            Corpus::Hebrew => "hebrew",
            Corpus::Septuagint => "septuagint",
        }
    }

    pub fn from_key(key: &str) -> Option<Corpus> {
        Corpus::all().into_iter().find(|c| c.key() == key)
    }

    pub fn language(self) -> Language {
        match self {
            Corpus::Hebrew => Language::Hebrew,
            _ => Language::Greek,
        }
    }

    /// Where its books are in `BOOKS`.
    fn span(self) -> std::ops::Range<usize> {
        match self {
            Corpus::GreekNt => 39..66,
            _ => 0..39,
        }
    }

    /// Its books, in the order a Bible prints them.
    pub fn books(self) -> Vec<&'static str> {
        BOOK_NAMES[self.span()].to_vec()
    }

    /// The files it is read from.
    pub fn parts(self) -> Vec<&'static Part> {
        match self {
            Corpus::GreekNt => vec![&PARTS[4], &PARTS[5]],
            Corpus::Hebrew => vec![&PARTS[0], &PARTS[1], &PARTS[2], &PARTS[3]],
            Corpus::Septuagint => vec![&PARTS[LXX]],
        }
    }

    /// Those of its files that have not been fetched.
    pub fn missing(self) -> Vec<&'static Part> {
        self.parts().into_iter().filter(|p| !p.local().exists()).collect()
    }

    /// The words of a passage, asked for as an English Bible numbers it.
    pub fn read(self, reference: &str) -> Result<Vec<Sourced>, String> {
        let found = lookup(reference, self.language()).map_err(|e| e.explain())?;
        let data = std::fs::read_to_string(found.part.local()).map_err(|e| e.to_string())?;
        Ok(found.read(&data))
    }

    fn index_file(self) -> PathBuf {
        texts_dir().join(format!("{}.index.tsv", self.key()))
    }

    /// The index of the whole text. Made by reading all of it, which takes a
    /// moment, so it is kept beside the text once made.
    pub fn index(self) -> std::io::Result<Index> {
        if let Ok(kept) = std::fs::read_to_string(self.index_file()) {
            let index = Index::read(&kept);
            if !index.chapters.is_empty() {
                return Ok(index);
            }
        }
        let mut index = Index::default();
        let mut held: Option<(usize, String)> = None;
        for at in self.span() {
            let (code, part, _) = BOOKS[at];
            let part = match self {
                Corpus::Septuagint => LXX,
                _ => part,
            };
            if held.as_ref().map(|(p, _)| *p) != Some(part) {
                held = Some((part, std::fs::read_to_string(PARTS[part].local())?));
            }
            let data = &held.as_ref().expect("just read").1;
            let all = match self {
                Corpus::Septuagint => Lookup {
                    part: &PARTS[LXX],
                    code: RAHLFS[at],
                    number: at + 1,
                    start: (0, 0),
                    end: (u16::MAX, u16::MAX),
                },
                _ => Lookup { part: &PARTS[part], code, number: 0, start: (0, 0), end: (u16::MAX, u16::MAX) },
            };
            let mut chapters: Vec<u16> = Vec::new();
            for word in all.read(data) {
                *index.counts.entry(word.lemma).or_default() += 1;
                let chapter = word.chapter as usize;
                if chapter == 0 {
                    continue;
                }
                if chapters.len() < chapter {
                    chapters.resize(chapter, 0);
                }
                chapters[chapter - 1] = chapters[chapter - 1].max(word.verse);
            }
            index.chapters.push((BOOK_NAMES[at].to_string(), chapters));
        }
        let _ = crate::atomic_write(&self.index_file(), index.write().as_bytes());
        Ok(index)
    }
}

/// Why a passage cannot be looked up, in words fit to show.
#[derive(Debug, PartialEq, Eq)]
pub enum Unavailable {
    /// Nothing recognisable as a book and verses yet.
    NoPassage,
    UnknownBook(String),
    /// Hebrew asked for where there is only Greek.
    NoHebrew,
    OtherLanguage,
}

impl Unavailable {
    pub fn explain(&self) -> String {
        match self {
            Unavailable::NoPassage => "Paste the passage — it is split into words".into(),
            Unavailable::UnknownBook(book) => {
                format!("“{book}” is not a book this can look up — paste the passage")
            }
            Unavailable::NoHebrew => "This book is only here in Greek — paste the passage".into(),
            Unavailable::OtherLanguage => "Paste the passage — it is split into words".into(),
        }
    }
}

/// A passage that can be looked up: which file, and which lines of it.
#[derive(Debug, PartialEq, Eq)]
pub struct Lookup {
    pub part: &'static Part,
    /// The book, as the part names it.
    code: &'static str,
    /// The book's number among the Old Testament's, from one, where it has
    /// one: the Septuagint's table of verses goes by it.
    number: usize,
    start: (u16, u16),
    end: (u16, u16),
}

/// Work out where a passage would be read from, without reading anything.
pub fn lookup(reference: &str, language: Language) -> Result<Lookup, Unavailable> {
    let parsed = Reference::parse(reference).ok_or(Unavailable::NoPassage)?;
    let book = parsed.book.as_deref().ok_or(Unavailable::NoPassage)?;
    let key: String = book.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let start = (parsed.start.chapter, parsed.start.verse);
    let end = (parsed.end.chapter, parsed.end.verse);
    if language == Language::Other {
        return Err(Unavailable::OtherLanguage);
    }
    if let Some((code, _)) = GREEK_ONLY.iter().find(|(_, names)| names.contains(&key.as_str())) {
        return match language {
            Language::Greek => Ok(Lookup { part: &PARTS[LXX], code, number: 0, start, end }),
            _ => Err(Unavailable::NoHebrew),
        };
    }
    let at = BOOKS
        .iter()
        .position(|(_, _, names)| names.contains(&key.as_str()))
        .ok_or_else(|| Unavailable::UnknownBook(book.to_string()))?;
    let (code, part, _) = BOOKS[at];
    let part = &PARTS[part];
    match (language, part.text) {
        (Language::Hebrew, Text::Hebrew) | (Language::Greek, Text::GreekNt) => {
            Ok(Lookup { part, code, number: 0, start, end })
        }
        // Greek in the Old Testament is the Septuagint.
        (Language::Greek, Text::Hebrew) => {
            Ok(Lookup { part: &PARTS[LXX], code: RAHLFS[at], number: at + 1, start, end })
        }
        _ => Err(Unavailable::NoHebrew),
    }
}

/// One word as the data has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sourced {
    pub chapter: u16,
    pub verse: u16,
    pub text: String,
    pub lemma: String,
    pub parse: String,
    pub gloss: String,
}

impl Lookup {
    /// Read the passage's words out of the file's contents.
    pub fn read(&self, data: &str) -> Vec<Sourced> {
        if self.part.text == Text::Septuagint {
            return self.read_septuagint(data);
        }
        let prefix = format!("{}.", self.code);
        let mut out = Vec::new();
        for line in data.lines() {
            let Some(rest) = line.strip_prefix(&prefix) else { continue };
            let Some((chapter, verse, kind)) = place(rest) else { continue };
            if (chapter, verse) < self.start || (chapter, verse) > self.end {
                continue;
            }
            let cells: Vec<&str> = line.split('\t').collect();
            let word = if self.part.text == Text::Hebrew {
                hebrew_word(&cells, kind)
            } else {
                greek_word(&cells)
            };
            if let Some((text, lemma, parse, gloss)) = word {
                out.push(Sourced { chapter, verse, text, lemma, parse, gloss });
            }
        }
        out
    }

    /// A new sheet holding the passage's words. What the data says about each
    /// word is put by as a key, not filled in: the rows beneath a word are
    /// for working it out, and the key is for when that fails.
    pub fn sheet(&self, reference: &str, language: Language, data: &str) -> Interlinear {
        let mut sheet = Interlinear::new(reference, language);
        for (n, found) in self.read(data).into_iter().enumerate() {
            let mut word = Word::new(format!("w{}", n + 1), found.text);
            word.verse = Some(format!("{}:{}", found.chapter, found.verse));
            word.key_gloss = Some(found.gloss).filter(|s| !s.is_empty());
            word.key_lemma = Some(found.lemma).filter(|s| !s.is_empty());
            word.key_parse = Some(found.parse).filter(|s| !s.is_empty());
            sheet.words.push(word);
        }
        sheet.text_from = Some(self.part.credit().to_string());
        sheet
    }

    /// The Septuagint numbers its verses, and in places its chapters, its own
    /// way. The passage is asked for as an English Bible numbers it, so each
    /// verse of Rahlfs is first turned into the English verse it answers to,
    /// and kept if that falls in the passage. Words are marked with the
    /// English number, as a Hebrew sheet's are, so the two can be laid side by
    /// side.
    fn read_septuagint(&self, data: &str) -> Vec<Sourced> {
        let english_book = format!("{:02}O", self.number);
        // Nehemiah is the second half of Rahlfs' Esdras B, numbered on from
        // Ezra's ten chapters.
        let nehemiah = self.code == "Neh";
        let prefix = format!("{}.", self.code);
        let mut answers: Answers = std::collections::HashMap::new();
        let mut out = Vec::new();
        for line in data.lines() {
            if let Some(row) = line.strip_prefix("@\t") {
                let cells: Vec<&str> = row.split('\t').collect();
                let [eb, ec, ev, rb, rc, rv, letter, ..] = cells.as_slice() else { continue };
                let same_book = rb == eb || (nehemiah && *rb == "15O");
                if self.number == 0 || *eb != english_book || !same_book || rv.is_empty() {
                    continue;
                }
                let (Ok(ec), Ok(ev), Ok(rc)) = (ec.parse(), ev.parse(), rc.parse::<u16>()) else {
                    continue;
                };
                answers.entry((rc, *rv, *letter)).or_default().push((ec, ev));
                continue;
            }
            let Some(rest) = line.strip_prefix(&prefix) else { continue };
            let mut cells = rest.split('\t');
            let Some((chapter, verse)) = cells.next().and_then(|v| v.split_once('.')) else { continue };
            let Ok(chapter) = chapter.parse::<u16>() else { continue };
            let digits = verse.find(|c: char| !c.is_ascii_digit()).unwrap_or(verse.len());
            let (number, letter) = verse.split_at(digits);
            let Ok(plain) = number.parse::<u16>() else { continue };
            let within = |at: &(u16, u16)| *at >= self.start && *at <= self.end;
            let english = match answers.get(&(chapter, number, letter)) {
                Some(listed) => listed.iter().copied().filter(within).min(),
                // Not in the table: numbered the same in both.
                None => Some((if nehemiah { chapter.saturating_sub(10) } else { chapter }, plain))
                    .filter(within),
            };
            let Some((chapter, verse)) = english else { continue };
            let (Some(text), Some(lemma), Some(parse), Some(gloss)) =
                (cells.next(), cells.next(), cells.next(), cells.next())
            else {
                continue;
            };
            out.push(Sourced {
                chapter,
                verse,
                text: text.to_string(),
                lemma: lemma.to_string(),
                parse: septuagint_parse(parse),
                gloss: gloss.to_string(),
            });
        }
        out
    }
}

/// For each verse of Rahlfs -- chapter, number and letter -- the English
/// verses it answers to.
type Answers<'a> = std::collections::HashMap<(u16, &'a str, &'a str), Vec<(u16, u16)>>;

/// Spell out a CATSS parsing code such as `V.AAI3S` or `RA.NSM`. One that is
/// not understood is left as the code it was.
pub fn septuagint_parse(code: &str) -> String {
    septuagint_spelled(code).unwrap_or_else(|| code.to_string())
}

fn septuagint_spelled(code: &str) -> Option<String> {
    let (kinds, form) = match code.split_once('.') {
        Some((kinds, form)) => (kinds, Some(form)),
        None => (code, None),
    };
    // Two words written as one -- κἀγώ -- are `C+RP`, and the form is the
    // second one's.
    let mut names = Vec::new();
    for kind in kinds.split('+') {
        names.push(match kind {
            "N" => "noun",
            "V" => "verb",
            "A" => "adj",
            "RA" => "article",
            "RD" => "demonstrative pron",
            "RI" => "interrogative pron",
            "RP" => "pers pron",
            "RR" => "rel pron",
            "RX" => "indefinite rel pron",
            "C" => "conj",
            "P" => "prep",
            "D" => "adv",
            "X" => "particle",
            "I" => "interjection",
            "M" => "number",
            _ => return None,
        });
    }
    let mut said = names.join(" + ");
    let Some(form) = form else { return Some(said) };
    let letters: Vec<char> = form.chars().collect();
    if !kinds.ends_with('V') {
        said.push(' ');
        said.push_str(&catss_nominal(&letters)?);
        return Some(said);
    }
    let [tense, voice, mood, rest @ ..] = letters.as_slice() else { return None };
    let tense = match tense {
        'P' => "pres",
        'I' => "impf",
        'F' => "fut",
        'A' => "aor",
        'X' => "perf",
        'Y' => "plupf",
        _ => return None,
    };
    let voice = match voice {
        'A' => "act",
        'M' => "mid",
        'P' => "pass",
        _ => return None,
    };
    let (mood, finite) = match mood {
        'I' => ("ind", true),
        'D' => ("impv", true),
        'S' => ("subj", true),
        'O' => ("opt", true),
        'N' => ("inf", false),
        'P' => ("ptcp", false),
        _ => return None,
    };
    said.push_str(&format!(" {tense} {voice} {mood}"));
    match (finite, rest) {
        (false, []) if mood == "inf" => {}
        (false, rest) if mood == "ptcp" => {
            said.push(' ');
            said.push_str(&catss_nominal(rest)?);
        }
        (true, [person @ ('1' | '2' | '3'), number]) => {
            let number = match number {
                'S' => "sg",
                'P' => "pl",
                'D' => "dual",
                _ => return None,
            };
            said.push_str(&format!(" {person}{number}"));
        }
        _ => return None,
    }
    Some(said)
}

/// Case, number, then gender and degree where there are any: `DSF`, `GP`,
/// `NSMC`. A name that does not decline is sometimes given only the part
/// that can be told from its setting -- `G`, `S` -- so each is optional.
fn catss_nominal(letters: &[char]) -> Option<String> {
    let mut out = Vec::new();
    let mut rest = letters;
    if let [case @ ('N' | 'V' | 'G' | 'A'), after @ ..] = rest {
        out.push(match case {
            'N' => "nom",
            'V' => "voc",
            'G' => "gen",
            _ => "acc",
        });
        rest = after;
    } else if let ['D', 'S' | 'P' | 'D', ..] | ['D'] = rest {
        // `D` is the dative when a number follows it or nothing does;
        // after a case it is the dual.
        out.push("dat");
        rest = &rest[1..];
    }
    if let [number @ ('S' | 'P' | 'D'), after @ ..] = rest {
        out.push(match number {
            'S' => "sg",
            'P' => "pl",
            _ => "dual",
        });
        rest = after;
    }
    if out.is_empty() {
        return None;
    }
    if let [gender @ ('M' | 'F' | 'N'), after @ ..] = rest {
        out.push(match gender {
            'M' => "masc",
            'F' => "fem",
            _ => "neut",
        });
        rest = after;
    }
    match rest {
        [] => {}
        ['C'] => out.push("comparative"),
        ['S'] => out.push("superlative"),
        _ => return None,
    }
    Some(out.join(" "))
}

/// Read `1.1#01=L` or `31.55(32.1)#01=L`: the chapter and verse as English
/// Bibles number them, and the kind of word after the `=`.
fn place(rest: &str) -> Option<(u16, u16, &str)> {
    let (chapter, rest) = rest.split_once('.')?;
    let digits = rest.find(|c: char| !c.is_ascii_digit())?;
    let verse = &rest[..digits];
    let (_, after) = rest.split_once('#')?;
    let kind = after.split_once('=')?.1.split('\t').next()?;
    Some((chapter.parse().ok()?, verse.parse().ok()?, kind))
}

fn hebrew_word(cells: &[&str], kind: &str) -> Option<(String, String, String, String)> {
    // Words the editors supplied from the Greek are not in the Hebrew text.
    if kind.starts_with('X') {
        return None;
    }
    let raw = cells.get(1)?;
    // `/` marks where prefixes and suffixes join the word, and `\` sets off
    // punctuation that is not part of it.
    let text: String = raw.split('\\').next()?.replace('/', "").trim().to_string();
    if text.is_empty() {
        return None;
    }
    let gloss = cells.get(3).map(|s| tidy_gloss(s)).unwrap_or_default();
    let parse = cells.get(5).map(|s| hebrew_parse(s.trim())).unwrap_or_default();
    // The lexical form is in the last column, inside the braces that mark the
    // root: `H9003=ב=in/{H7225G=רֵאשִׁית=: beginning}`.
    let lemma = cells
        .iter()
        .rev()
        .find(|c| c.contains('{') && c.contains('='))
        .and_then(|c| c.split_once('{'))
        .and_then(|(_, root)| root.split('=').nth(1))
        .unwrap_or("")
        .trim()
        .to_string();
    Some((text, lemma, parse, gloss))
}

fn greek_word(cells: &[&str]) -> Option<(String, String, String, String)> {
    // The file holds every edition's words. The ones kept are those of the
    // Nestle-Aland text, which is what a modern translation was made from.
    if !cells.get(5)?.contains("NA28") {
        return None;
    }
    let text = cells.get(1)?.split(" (").next()?.trim().to_string();
    if text.is_empty() {
        return None;
    }
    let gloss = cells.get(2).map(|s| s.trim().to_string()).unwrap_or_default();
    let parse = cells
        .get(3)
        .and_then(|s| s.rsplit_once('='))
        .map(|(_, code)| greek_parse(code.trim()))
        .unwrap_or_default();
    let lemma = cells
        .get(4)
        .and_then(|s| s.split_once('='))
        .map(|(form, _)| form.split(',').next().unwrap_or(form).trim().to_string())
        .unwrap_or_default();
    Some((text, lemma, parse, gloss))
}

/// `in/ beginning` is how the data lines a gloss up with a word's parts; read
/// as a gloss it is just `in beginning`.
fn tidy_gloss(raw: &str) -> String {
    raw.replace('/', " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Spell out a Hebrew parsing code such as `HC/Vqw3ms`, one part of the word
/// at a time. A part that is not understood is left as the code it was.
pub fn hebrew_parse(code: &str) -> String {
    let aramaic = code.starts_with('A');
    let body = code.get(1..).unwrap_or("");
    body.split('/')
        .filter(|p| !p.is_empty())
        .map(|part| hebrew_part(part, aramaic).unwrap_or_else(|| part.to_string()))
        .collect::<Vec<_>>()
        .join(" + ")
}

fn hebrew_part(part: &str, aramaic: bool) -> Option<String> {
    let mut chars = part.chars();
    let kind = chars.next()?;
    let rest: Vec<char> = chars.collect();
    let sub = rest.first().copied();
    let tail = |from: usize| -> Option<String> { inflection(rest.get(from..).unwrap_or(&[])) };
    let with = |head: &str, tail: Option<String>| -> Option<String> {
        let tail = tail?;
        Some(if tail.is_empty() { head.to_string() } else { format!("{head} {tail}") })
    };
    match kind {
        'C' if rest.is_empty() => Some("conj".into()),
        'D' if rest.is_empty() => Some("adv".into()),
        'R' => match rest.as_slice() {
            [] => Some("prep".into()),
            ['d'] => Some("prep with article".into()),
            _ => None,
        },
        'T' => {
            let name = match sub? {
                'a' => "affirmation",
                'c' => "conditional",
                'd' => "article",
                'e' => "exhortation",
                'i' => "interrogative",
                'j' => "interjection",
                'm' => "demonstrative particle",
                'n' => "negative",
                'o' => "object marker",
                'r' => "relative",
                _ => return None,
            };
            (rest.len() == 1).then(|| name.to_string())
        }
        'N' => {
            let name = match sub? {
                'c' => "noun",
                'g' => "gentilic noun",
                // A title or office used as a name: Pharaoh, the Asherah.
                't' => "title",
                'p' => {
                    // The data says what kind of name: a place, or a title
                    // such as the divine name.
                    return match rest.get(1..) {
                        Some(['l']) => Some("proper noun place".into()),
                        Some(['t']) => Some("proper noun title".into()),
                        _ => with("proper noun", tail(1)),
                    };
                }
                _ => return None,
            };
            with(name, tail(1))
        }
        'A' => {
            let name = match sub? {
                'a' => "adj",
                'c' => "cardinal",
                'g' => "gentilic adj",
                'o' => "ordinal",
                _ => return None,
            };
            with(name, tail(1))
        }
        'P' => {
            let name = match sub? {
                'd' => "demonstrative pron",
                'f' => "indefinite pron",
                'i' => "interrogative pron",
                'p' => "pers pron",
                'r' => "relative pron",
                _ => return None,
            };
            with(name, tail(1))
        }
        'S' => {
            let name = match sub? {
                'd' => "directional he",
                'h' => "paragogic he",
                'n' => "paragogic nun",
                'p' => "suffix",
                _ => return None,
            };
            with(name, tail(1))
        }
        'V' => {
            let stem = if aramaic { aramaic_stem(sub?)? } else { hebrew_stem(sub?)? };
            let form = match rest.get(1)? {
                'p' => "perfect",
                'q' => "weqatal",
                'i' => "imperfect",
                'w' => "wayyiqtol",
                // An imperfect joined on by a plain `and`: `so that he may`.
                'u' => "weyiqtol",
                'h' => "cohortative",
                'j' => "jussive",
                'v' => "imperative",
                'r' => "ptcp",
                's' => "pass ptcp",
                'a' => "inf abs",
                'c' => "inf cstr",
                _ => return None,
            };
            with(&format!("{stem} {form}"), tail(2))
        }
        _ => None,
    }
}

/// Person, gender, number and state, in that order, any of them absent:
/// `3ms`, `fsa`, `mpc`, `bp`.
fn inflection(codes: &[char]) -> Option<String> {
    let mut i = 0;
    let mut pgn = String::new();
    if let Some(p @ ('1' | '2' | '3')) = codes.get(i) {
        pgn.push(*p);
        i += 1;
    }
    if let Some(g @ ('m' | 'f' | 'c' | 'b')) = codes.get(i) {
        // With nothing after it, a lone `c` or `a` is a state, not a gender.
        if !(codes.len() == i + 1 && *g == 'c' && pgn.is_empty()) {
            pgn.push(*g);
            i += 1;
        }
    }
    if let Some(n @ ('s' | 'p' | 'd')) = codes.get(i) {
        pgn.push(*n);
        i += 1;
    }
    let state = match codes.get(i) {
        Some('a') => Some("abs"),
        Some('c') => Some("cstr"),
        Some('d') => Some("det"),
        _ => None,
    };
    if state.is_some() {
        i += 1;
    }
    if i != codes.len() {
        return None;
    }
    Some([pgn.as_str(), state.unwrap_or("")].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" "))
}

fn hebrew_stem(c: char) -> Option<&'static str> {
    Some(match c {
        'q' => "qal",
        'N' => "niphal",
        'p' => "piel",
        'P' => "pual",
        'h' => "hiphil",
        'H' => "hophal",
        't' => "hithpael",
        'o' => "polel",
        'O' => "polal",
        'r' => "hithpolel",
        'm' => "poel",
        'M' => "poal",
        'k' => "palel",
        'K' => "pulal",
        'Q' => "qal passive",
        'l' => "pilpel",
        'L' => "polpal",
        'f' => "hithpalpel",
        'D' => "nithpael",
        'j' => "pealal",
        'i' => "pilel",
        'u' => "hothpaal",
        'c' => "tiphil",
        'v' => "hishtaphel",
        'w' => "nithpalel",
        'y' => "nithpoel",
        'z' => "hithpoel",
        _ => return None,
    })
}

fn aramaic_stem(c: char) -> Option<&'static str> {
    Some(match c {
        'q' => "peal",
        'Q' => "peil",
        'u' => "hithpeel",
        'p' => "pael",
        'P' => "ithpaal",
        'M' => "hithpaal",
        'a' => "aphel",
        'h' => "haphel",
        's' => "saphel",
        'e' => "shaphel",
        'H' => "hophal",
        'i' => "ithpeel",
        't' => "hishtaphel",
        'v' => "ishtaphel",
        'w' => "hithaphel",
        'o' => "polel",
        'z' => "ithpoel",
        'r' => "hithpolel",
        'f' => "hithpalpel",
        'b' => "hephal",
        'c' => "tiphel",
        'm' => "poel",
        'l' => "palpel",
        'L' => "ithpalpel",
        'O' => "ithpolel",
        'G' => "ittaphal",
        _ => return None,
    })
}

/// Spell out a Greek parsing code such as `V-2AAP-NSM`. One that is not
/// understood is left as the code it was.
pub fn greek_parse(code: &str) -> String {
    greek_spelled(code).unwrap_or_else(|| code.to_string())
}

fn greek_spelled(code: &str) -> Option<String> {
    let parts: Vec<&str> = code.split('-').collect();
    let kind = *parts.first()?;
    let mut words: Vec<String> = Vec::new();
    let mut next = 1;
    match kind {
        "ADV" => words.push("adv".into()),
        "CONJ" => words.push("conj".into()),
        "PREP" => words.push("prep".into()),
        "PRT" => words.push("particle".into()),
        "COND" => words.push("conditional".into()),
        "INJ" => words.push("interjection".into()),
        "ARAM" => words.push("Aramaic word".into()),
        "HEB" => words.push("Hebrew word".into()),
        "V" => {
            words.push("verb".into());
            let tvm = *parts.get(1)?;
            let (second, tvm) = match tvm.strip_prefix('2') {
                Some(rest) => ("2", rest),
                None => ("", tvm),
            };
            let letters: Vec<char> = tvm.chars().collect();
            let [tense, voice, mood] = letters.as_slice() else { return None };
            let tense = match tense {
                'P' => "pres",
                'I' => "impf",
                'F' => "fut",
                'A' => "aor",
                'R' => "perf",
                'L' => "plupf",
                _ => return None,
            };
            let voice = match voice {
                'A' => "act",
                'M' => "mid",
                'P' => "pass",
                'E' => "mid/pass",
                'D' => "mid dep",
                'O' => "pass dep",
                'N' => "mid/pass dep",
                _ => return None,
            };
            words.push(format!("{second}{tense}"));
            words.push(voice.into());
            next = 2;
            match mood {
                'N' => words.push("inf".into()),
                'P' => {
                    words.push("ptcp".into());
                    words.push(case_number_gender(parts.get(2)?)?);
                    next = 3;
                }
                finite => {
                    words.push(
                        match finite {
                            'I' => "ind",
                            'S' => "subj",
                            'O' => "opt",
                            'M' => "impv",
                            _ => return None,
                        }
                        .into(),
                    );
                    let pn: Vec<char> = parts.get(2)?.chars().collect();
                    let [person @ ('1' | '2' | '3'), number @ ('S' | 'P')] = pn.as_slice() else {
                        return None;
                    };
                    words.push(format!("{person}{}", if *number == 'S' { "sg" } else { "pl" }));
                    next = 3;
                }
            }
        }
        _ => {
            words.push(
                match kind {
                    "N" => "noun",
                    "A" => "adj",
                    "T" => "article",
                    "P" => "pers pron",
                    "R" => "rel pron",
                    "C" => "reciprocal pron",
                    "D" => "demonstrative pron",
                    "K" => "correlative pron",
                    "I" => "interrogative pron",
                    "X" => "indefinite pron",
                    "Q" => "correlative pron",
                    "F" => "reflexive pron",
                    "S" => "possessive pron",
                    _ => return None,
                }
                .into(),
            );
            let form = *parts.get(1)?;
            next = 2;
            match form {
                "PRI" | "NUI" | "LI" | "OI" => words.push("indeclinable".into()),

                _ => {
                    let mut rest = form;
                    if let Some(person) = rest.chars().next().filter(|c| matches!(c, '1' | '2' | '3')) {
                        rest = &rest[1..];
                        let mut who = match person {
                            '1' => "1st",
                            '2' => "2nd",
                            _ => "3rd",
                        }
                        .to_string();
                        // A possessive says whose as well: `S-1SNSM`, mine;
                        // `S-1PNSM`, ours.
                        if kind == "S" {
                            let owner = rest.chars().next()?;
                            who.push_str(match owner {
                                'S' => " sg",
                                'P' => " pl",
                                _ => return None,
                            });
                            rest = &rest[1..];
                        }
                        words.push(who);
                    }
                    words.push(case_number_gender(rest)?);
                }
            }
        }
    }
    for extra in parts.get(next..).unwrap_or(&[]) {
        let said = match *extra {
            "P" => "name",
            "T" => "title",
            "L" => "place",
            "PG" | "LG" => "gentilic",
            "C" => "comparative",
            "S" => "superlative",
            "N" => "negative",
            "I" => "interrogative",
            "K" => "crasis",
            "ATT" => "Attic",
            "ARAM" => "Aramaic",
            "HEB" => "Hebrew",
            "LI" => "letter",
            _ => return None,
        };
        words.push(said.into());
    }
    Some(words.join(" "))
}

/// `NSM`, or `GS` where a pronoun has no gender.
fn case_number_gender(code: &str) -> Option<String> {
    let letters: Vec<char> = code.chars().collect();
    let (case, number, gender) = match letters.as_slice() {
        [c, n] => (c, n, None),
        [c, n, g] => (c, n, Some(g)),
        _ => return None,
    };
    let mut out = vec![
        match case {
            'N' => "nom",
            'V' => "voc",
            'G' => "gen",
            'D' => "dat",
            'A' => "acc",
            _ => return None,
        },
        match number {
            'S' => "sg",
            'P' => "pl",
            _ => return None,
        },
    ];
    if let Some(g) = gender {
        out.push(match g {
            'M' => "masc",
            'F' => "fem",
            'N' => "neut",
            _ => return None,
        });
    }
    Some(out.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENESIS: &str = "Eng (Heb) Ref & Type\tHebrew\tTransliteration\tTranslation\tdStrongs\tGrammar\n\
Gen.1.1#01=L\tבְּ/רֵאשִׁ֖ית\tbe./re.Shit\tin/ beginning\tH9003/{H7225G}\tHR/Ncfsa\t\t\tH7225G\t\t\tH9003=ב=in/{H7225G=רֵאשִׁית=: beginning»first:1_beginning}\n\
Gen.1.1#02=L\tבָּרָ֣א\tba.Ra'\the created\t{H1254A}\tHVqp3ms\t\t\tH1254A\t\t\t{H1254A=בָּרָא=to create}\n\
Gen.1.1#07=L\tהָ/אָֽרֶץ\\׃\tha./'A.retz\tthe/ earth\tH9009/{H0776G}\\H9016\tHTd/Ncfsa\t\t\tH0776G\t\t\tH9009=ה=the/{H0776G=אֶ֫רֶץ=: country}\\H9016=׃=verseEnd\n\
# Gen.1.2\tve.ha.'A.retz\n\
Gen.1.2#01=L\tוְ/הָ/אָ֗רֶץ\tve./ha./'A.retz\tand/ the/ earth\tH9002/H9009/{H0776G}\tHC/Td/Ncfsa\t\t\tH0776G\t\t\tH9002=ו=and/H9009=ה=the/{H0776G=אֶ֫רֶץ=: country}\n\
Gen.4.8#09=X\tנֵלְכָה\tx\tlet us go\t{H1980G}\tHVqh1cp\t\t\tH1980G\t\t\t{H1980G=הָלַךְ=to go}\n\
Gen.31.55(32.1)#01=L\tוַ/יַּשְׁכֵּ֨ם\tva/i.yash.Kem\tand/ he rose early\tH9001/{H7925}\tHc/Vhw3ms\t\t\tH7925\t\t\tH9001=ו=and/{H7925=שָׁכַם=to rise}\n";

    const MATTHEW: &str = "Word & Type\tGreek\tEnglish translation\tdStrongs = Grammar\n\
Mat.1.1#01=NKO\tΒίβλος (Biblos)\t[The] book\tG0976=N-NSF\tβίβλος=book\tNA28+NA27+Tyn+SBL+WH+Treg+TR+Byz\t\t\tLibro\tbook\t#01\tG0976\n\
Mat.1.1#06=NKO\tΔαυὶδ (Dauid)\tof David\tG1138=N-GSM-P\tΔαυείδ, Δαυίδ, Δαβίδ=David\tNA28+NA27+Tyn+SBL+WH+Treg+TR+Byz\n\
Mat.1.6#10=k\tὁ (ho)\tthe\tG3588=T-NSM\tὁ=the/this/who\tTR+Byz\t\t\tel\tthe\n\
Mat.1.6#11=NKO\tἐγέννησεν (egennēsen)\tbegat\tG1080=V-AAI-3S\tγεννάω=to beget\tNA28+NA27+Tyn+SBL+WH+Treg+TR+Byz\n";

    #[test]
    fn a_hebrew_passage_is_read_a_word_at_a_time() {
        let found = lookup("Genesis 1:1", Language::Hebrew).unwrap().read(GENESIS);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].text, "בְּרֵאשִׁ֖ית", "the parts of a word are joined back up");
        assert_eq!(found[0].lemma, "רֵאשִׁית");
        assert_eq!(found[0].gloss, "in beginning");
        assert_eq!(found[0].parse, "prep + noun fs abs");
        assert_eq!(found[1].parse, "qal perfect 3ms");
        assert_eq!(found[2].text, "הָאָֽרֶץ", "the verse's closing mark is not part of the word");
        assert_eq!(found[2].lemma, "אֶ֫רֶץ");
    }

    #[test]
    fn a_range_takes_every_verse_in_it_and_no_other() {
        let found = lookup("Gen 1:1-2", Language::Hebrew).unwrap().read(GENESIS);
        assert_eq!(found.len(), 4);
        assert_eq!((found[3].chapter, found[3].verse), (1, 2));
        assert_eq!(found[3].parse, "conj + article + noun fs abs");
    }

    #[test]
    fn verses_are_numbered_as_an_english_bible_numbers_them() {
        // Genesis 31:55 in English is 32:1 in Hebrew; the reference a sermon
        // is announced with is the English one.
        let found = lookup("Genesis 31:55", Language::Hebrew).unwrap().read(GENESIS);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].gloss, "and he rose early");
    }

    #[test]
    fn words_supplied_from_the_greek_are_left_out_of_the_hebrew() {
        assert!(lookup("Genesis 4:8", Language::Hebrew).unwrap().read(GENESIS).is_empty());
    }

    #[test]
    fn a_greek_passage_keeps_to_the_nestle_aland_text() {
        let found = lookup("Matt 1:1-6", Language::Greek).unwrap().read(MATTHEW);
        let words: Vec<&str> = found.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(words, ["Βίβλος", "Δαυὶδ", "ἐγέννησεν"], "the TR's extra article is dropped");
        assert_eq!(found[0].lemma, "βίβλος");
        assert_eq!(found[0].gloss, "[The] book");
        assert_eq!(found[0].parse, "noun nom sg fem");
        assert_eq!(found[1].lemma, "Δαυείδ", "the first spelling of several");
        assert_eq!(found[1].parse, "noun gen sg masc name");
        assert_eq!(found[2].parse, "verb aor act ind 3sg");
    }

    #[test]
    fn what_cannot_be_looked_up_says_why() {
        assert_eq!(lookup("Tobit 1:1", Language::Hebrew), Err(Unavailable::NoHebrew));
        assert_eq!(lookup("Romans 8:1", Language::Hebrew), Err(Unavailable::NoHebrew));
        assert_eq!(lookup("Genesis 1:1", Language::Other), Err(Unavailable::OtherLanguage));
        assert_eq!(lookup("1:1-3", Language::Hebrew), Err(Unavailable::NoPassage));
        assert_eq!(lookup("", Language::Greek), Err(Unavailable::NoPassage));
        assert_eq!(
            lookup("Enoch 1:1", Language::Greek),
            Err(Unavailable::UnknownBook("Enoch".into()))
        );
    }

    #[test]
    fn books_are_found_however_they_are_written() {
        for (written, language, file) in [
            ("Ps 23:1", Language::Hebrew, "TAHOT Job-Sng"),
            ("1 Sam 3:1", Language::Hebrew, "TAHOT Jos-Est"),
            ("Song of Songs 1:1", Language::Hebrew, "TAHOT Job-Sng"),
            ("Jude 4", Language::Greek, "TAGNT Act-Rev"),
            ("1 John 1:1", Language::Greek, "TAGNT Act-Rev"),
            ("John 1:1", Language::Greek, "TAGNT Mat-Jhn"),
        ] {
            let found = lookup(written, language).unwrap_or_else(|e| panic!("{written}: {e:?}"));
            assert!(found.part.file.starts_with(file), "{written} is in {}", found.part.file);
        }
    }

    #[test]
    fn a_sheet_keeps_what_the_data_says_as_a_key_and_fills_nothing_in() {
        let sheet = lookup("Genesis 1:1", Language::Hebrew)
            .unwrap()
            .sheet("Genesis 1:1", Language::Hebrew, GENESIS);
        assert_eq!(sheet.words.len(), 3);
        let first = &sheet.words[0];
        assert_eq!(first.gloss, None, "the gloss is still to be worked out");
        assert_eq!(first.key("gloss"), Some("in beginning"));
        assert_eq!(first.key("lemma"), Some("רֵאשִׁית"));
        assert_eq!(first.key("parse"), Some("prep + noun fs abs"));
        assert_eq!(first.verse.as_deref(), Some("1:1"));
        assert_eq!(sheet.text_from.as_deref(), Some(CREDIT));

        let back = Interlinear::parse(&sheet.to_toml()).unwrap();
        assert_eq!(back, sheet, "the key survives being saved");
    }

    #[test]
    fn hebrew_codes_are_spelled_out() {
        for (code, said) in [
            ("HVqw3ms", "qal wayyiqtol 3ms"),
            ("HVhrmsa", "hiphil ptcp ms abs"),
            ("HVqc", "qal inf cstr"),
            ("HVNsmpc", "niphal pass ptcp mp cstr"),
            ("HNcmpc/Sp3ms", "noun mp cstr + suffix 3ms"),
            ("HNpm", "proper noun m"),
            ("HNpl", "proper noun place"),
            ("HNpt", "proper noun title"),
            ("HTd/Ntmsa", "article + title ms abs"),
            ("HC/Vqu3mp", "conj + qal weyiqtol 3mp"),
            ("HPp3ms", "pers pron 3ms"),
            ("HAamsa", "adj ms abs"),
            ("HAcbsc", "cardinal bs cstr"),
            ("HTo", "object marker"),
            ("HRd/Ncmsa", "prep with article + noun ms abs"),
            ("AVqp3ms", "peal perfect 3ms"),
            ("ANcmsd", "noun ms det"),
        ] {
            assert_eq!(hebrew_parse(code), said, "{code}");
        }
        assert_eq!(hebrew_parse("HZz9"), "Zz9", "an unknown code is left as it was");
    }

    #[test]
    fn greek_codes_are_spelled_out() {
        for (code, said) in [
            ("V-2AAP-NSM", "verb 2aor act ptcp nom sg masc"),
            ("V-PAN", "verb pres act inf"),
            ("V-PNI-3S", "verb pres mid/pass dep ind 3sg"),
            ("V-AAM-2P", "verb aor act impv 2pl"),
            ("T-GSM", "article gen sg masc"),
            ("P-1GS", "pers pron 1st gen sg"),
            ("P-GSM", "pers pron gen sg masc"),
            ("S-1SNSM", "possessive pron 1st sg nom sg masc"),
            ("F-3ASM", "reflexive pron 3rd acc sg masc"),
            ("A-NUI", "adj indeclinable"),
            ("N-PRI", "noun indeclinable"),
            ("A-ASN-C", "adj acc sg neut comparative"),
            ("PRT-N", "particle negative"),
            ("CONJ", "conj"),
        ] {
            assert_eq!(greek_parse(code), said, "{code}");
        }
        assert_eq!(greek_parse("Z-WHAT"), "Z-WHAT", "an unknown code is left as it was");
    }

    /// The Septuagint's lists as they are fetched, cut down to a few verses.
    fn septuagint() -> String {
        let number = |items: &[&str]| -> String {
            items.iter().enumerate().map(|(n, i)| format!("{}\t{i}\n", n + 1)).collect()
        };
        let lists = [
            // The list of words numbers each line twice.
            ["ἐν", "ἀρχῇ", "ἐποίησεν", "ἀναστὰς", "δὲ", "κύριος", "ποιμαίνει", "καὶ", "ἐγένετο"]
                .iter()
                .enumerate()
                .map(|(n, w)| format!("{0}\t{0}\t{w}\n", n + 1))
                .collect(),
            number(&["ἐν", "ἀρχή", "ποιέω", "ἀνίστημι", "δέ", "κύριος", "ποιμαίνω", "καί", "γίνομαι"]),
            number(&["P", "N.DSF", "V.AAI3S", "V.AAPNSM", "X", "N.NSM", "V.PAI3S", "C", "V.AMI3S"]),
            number(&["in", "origin;<br>beginning", "do;<br>make", "stand up", "but", "lord", "tend", "and", "become"]),
            "1\tGen.1.1\n4\tGen.32.1\n6\tPs.22.1\n8\tNeh.11.1\n".to_string(),
            "01O\t31\t55\n01O\t32\t1\n19O\t23\t1\n16O\t1\t1\n".to_string(),
            "01O\t32\t1\t\t0\n01O\t32\t2\t\t0\n19O\t22\t1\t\t0\n15O\t11\t1\t\t0\n".to_string(),
        ];
        join_septuagint(&lists).expect("the lists line up")
    }

    #[test]
    fn greek_in_the_old_testament_is_the_septuagint() {
        let found = lookup("Genesis 1:1", Language::Greek).unwrap();
        assert_eq!(found.part.describe(), "Rahlfs Septuagint");
        let words = found.read(&septuagint());
        let text: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(text, ["ἐν", "ἀρχῇ", "ἐποίησεν"]);
        assert_eq!(words[1].lemma, "ἀρχή");
        assert_eq!(words[1].gloss, "origin; beginning");
        assert_eq!(words[1].parse, "noun dat sg fem");
        assert_eq!(words[2].parse, "verb aor act ind 3sg");
        let sheet = found.sheet("Genesis 1:1", Language::Greek, &septuagint());
        assert_eq!(sheet.text_from.as_deref(), Some(CREDIT_LXX));
        assert_eq!(sheet.words[0].key("gloss"), Some("in"));
    }

    #[test]
    fn the_septuagint_is_asked_for_by_english_verse_numbers() {
        let all = septuagint();
        let read = |passage: &str| -> Vec<(String, u16, u16)> {
            lookup(passage, Language::Greek)
                .unwrap()
                .read(&all)
                .into_iter()
                .map(|w| (w.text, w.chapter, w.verse))
                .collect()
        };
        // English Genesis 31:55 is Rahlfs' 32:1, and is marked as 31:55.
        assert_eq!(read("Genesis 31:55"), [("ἀναστὰς".into(), 31, 55), ("δὲ".into(), 31, 55)]);
        // So English 32:1 is not Rahlfs' 32:1 but his 32:2, which is not here.
        assert!(read("Genesis 32:1").is_empty());
        // The Psalms run one behind: the twenty-third is his twenty-second.
        assert_eq!(read("Psalm 23:1"), [("κύριος".into(), 23, 1), ("ποιμαίνει".into(), 23, 1)]);
        assert!(read("Psalm 22:1").is_empty());
        // Nehemiah is numbered on from Ezra.
        assert_eq!(read("Nehemiah 1:1"), [("καὶ".into(), 1, 1), ("ἐγένετο".into(), 1, 1)]);
    }

    #[test]
    fn lists_that_do_not_line_up_are_refused() {
        let short = ["1\ta\n2\tb\n", "1\ta\n", "1\tP\n2\tP\n", "1\tx\n2\ty\n", "1\tGen.1.1\n", "", ""]
            .map(String::from);
        assert_eq!(join_septuagint(&short), None);
    }

    #[test]
    fn septuagint_codes_are_spelled_out() {
        for (code, said) in [
            ("P", "prep"),
            ("RA.ASM", "article acc sg masc"),
            ("RP.GS", "pers pron gen sg"),
            ("A.NSMC", "adj nom sg masc comparative"),
            ("V.PAN", "verb pres act inf"),
            ("V.XMPNSM", "verb perf mid ptcp nom sg masc"),
            ("V.AAD2P", "verb aor act impv 2pl"),
            ("V.YAI3S", "verb plupf act ind 3sg"),
            ("C+RP.NS", "conj + pers pron nom sg"),
            ("M", "number"),
            ("N.G", "noun gen"),
            ("N.SF", "noun sg fem"),
            ("N.D", "noun dat"),
            ("N.NDM", "noun nom dual masc"),
            ("RA.DPM", "article dat pl masc"),
        ] {
            assert_eq!(septuagint_parse(code), said, "{code}");
        }
        assert_eq!(septuagint_parse("Q.ZZ"), "Q.ZZ", "an unknown code is left as it was");
    }

    #[test]
    fn an_index_is_written_and_read_back() {
        let mut index = Index::default();
        index.counts.insert("λόγος".into(), 330);
        index.counts.insert("καί".into(), 9000);
        index.chapters.push(("John".into(), vec![51, 25, 36]));
        index.chapters.push(("1 John".into(), vec![10]));
        let back = Index::read(&index.write());
        assert_eq!(back, index);
        assert_eq!(back.chapters_of("John"), [51, 25, 36]);
        assert!(back.chapters_of("Jude").is_empty());
    }

    #[test]
    fn each_text_has_its_books() {
        assert_eq!(Corpus::GreekNt.books().len(), 27);
        assert_eq!(Corpus::GreekNt.books()[0], "Matthew");
        assert_eq!(Corpus::Hebrew.books().len(), 39);
        assert_eq!(Corpus::Septuagint.books()[38], "Malachi");
        assert_eq!(Corpus::from_key(Corpus::Septuagint.key()), Some(Corpus::Septuagint));
        // Every name is one the lookup knows.
        for corpus in Corpus::all() {
            for book in corpus.books() {
                assert!(lookup(&format!("{book} 1:1"), corpus.language()).is_ok(), "{book}");
            }
        }
    }

    /// Run by hand: `OMA_TEXTS=dir cargo test index_the_real -- --ignored --nocapture`,
    /// with XDG_DATA_HOME pointing at a folder holding `omaverse/texts`.
    #[test]
    #[ignore]
    fn index_the_real_texts() {
        for corpus in Corpus::all() {
            if !corpus.missing().is_empty() {
                println!("{}: not fetched", corpus.label());
                continue;
            }
            let _ = std::fs::remove_file(corpus.index_file());
            let began = std::time::Instant::now();
            let index = corpus.index().unwrap();
            let verses: u32 = index.chapters.iter().flat_map(|(_, c)| c).map(|v| *v as u32).sum();
            println!(
                "{}: {} lemmas, {} books, {verses} verses, {:?}",
                corpus.label(),
                index.counts.len(),
                index.chapters.len(),
                began.elapsed()
            );
        }
    }

    /// Run by hand against the real files, to see which codes are not
    /// understood: `OMA_TEXTS=dir cargo test survey -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn survey_the_real_data() {
        let dir = PathBuf::from(std::env::var("OMA_TEXTS").expect("OMA_TEXTS"));
        for part in PARTS.iter().filter(|p| p.text != Text::Septuagint) {
            let data = std::fs::read_to_string(dir.join(part.file)).unwrap();
            let mut unknown: std::collections::BTreeMap<String, usize> = Default::default();
            let (mut words, mut bare) = (0, 0);
            for (code, _, _) in BOOKS.iter().filter(|(_, p, _)| std::ptr::eq(&PARTS[*p], part)) {
                let all = Lookup { part, code, number: 0, start: (0, 0), end: (u16::MAX, u16::MAX) };
                for word in all.read(&data) {
                    words += 1;
                    if word.lemma.is_empty() || word.gloss.is_empty() || word.parse.is_empty() {
                        bare += 1;
                    }
                    for piece in word.parse.split(" + ") {
                        let raw = piece.chars().any(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                            && !piece.contains(' ');
                        if raw || piece.contains('-') {
                            *unknown.entry(piece.to_string()).or_default() += 1;
                        }
                    }
                }
            }
            println!("{}: {words} words, {bare} missing something, not understood: {unknown:?}", &part.file[..13]);
        }
    }

    /// The same for the Septuagint, from its lists as fetched into
    /// `OMA_LXX`, named as upstream names them.
    #[test]
    #[ignore]
    fn survey_the_real_septuagint() {
        let dir = PathBuf::from(std::env::var("OMA_LXX").expect("OMA_LXX"));
        let lists: Vec<String> = LXX_PIECES
            .iter()
            .map(|p| std::fs::read_to_string(dir.join(p.rsplit('/').next().unwrap())).unwrap())
            .collect();
        let all = join_septuagint(&lists).expect("the lists line up");
        println!("joined: {} bytes, {} lines", all.len(), all.lines().count());
        let mut unknown: std::collections::BTreeMap<String, usize> = Default::default();
        let (mut words, mut bare) = (0, 0);
        for line in all.lines().filter(|l| !l.starts_with('@')) {
            let cells: Vec<&str> = line.split('\t').collect();
            words += 1;
            if cells.len() != 5 || cells.iter().any(|c| c.is_empty()) {
                bare += 1;
            }
            let said = septuagint_parse(cells[3]);
            if said == cells[3] {
                *unknown.entry(said).or_default() += 1;
            }
        }
        println!("{words} words, {bare} missing something, not understood: {unknown:?}");
        for passage in ["Genesis 1:1", "Genesis 18:1", "Genesis 31:55", "Psalm 23:1", "Psalm 51:1", "Jeremiah 31:31", "Nehemiah 1:1", "Daniel 1:1", "Esther 1:1", "Malachi 4:5", "Joel 2:28", "Sirach 1:1"] {
            let found = lookup(passage, Language::Greek).unwrap().read(&all);
            let text: Vec<&str> = found.iter().take(9).map(|w| w.text.as_str()).collect();
            println!("{passage}: {} words — {}", found.len(), text.join(" "));
        }
        for (book, _, _) in BOOKS.iter().take(39) {
            let found = lookup(&format!("{book} 1:1-200:200"), Language::Greek);
            let n = found.map(|f| f.read(&all).len()).unwrap_or(0);
            print!("{book}:{n} ");
        }
        println!();
    }
}
