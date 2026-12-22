//! Parsing a word by choosing, not by typing.
//!
//! A parsing is a part of speech and then whatever that part of speech has: a
//! noun its case, number and gender; a verb its tense, voice and mood, and
//! then a person and number or, for a participle, a case, number and gender.
//! What is asked next depends on what has been answered, and that is what this
//! module knows: given the answers so far, which questions follow.
//!
//! What is chosen is written out in the same words the looked-up parsings use
//! -- `verb aor act ind 3sg`, `qal perfect 3ms` -- so a parsing worked out and
//! the one in the key can be laid side by side. And a parsing written that way
//! can be read back into choices, so a word returned to shows what was chosen.
//!
//! Nothing here is a widget.

use crate::interlinear::Language;

/// One answer to a question: what the button says, and what is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    pub label: &'static str,
    pub say: &'static str,
}

/// One question.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub name: &'static str,
    pub choices: &'static [Choice],
    /// Written hard against the answer before it, as person, gender and
    /// number are: `3ms`, `3sg`.
    pub joins: bool,
}

const fn c(label: &'static str, say: &'static str) -> Choice {
    Choice { label, say }
}

// ---- Greek ---------------------------------------------------------------

static GREEK_KIND: Group = Group {
    name: "Part of speech",
    joins: false,
    choices: &[
        c("Noun", "noun"),
        c("Verb", "verb"),
        c("Adjective", "adj"),
        c("Article", "article"),
        c("Personal pronoun", "pers pron"),
        c("Relative pronoun", "rel pron"),
        c("Demonstrative", "demonstrative pron"),
        c("Interrogative", "interrogative pron"),
        c("Indefinite", "indefinite pron"),
        c("Reflexive", "reflexive pron"),
        c("Preposition", "prep"),
        c("Conjunction", "conj"),
        c("Adverb", "adv"),
        c("Particle", "particle"),
        c("Interjection", "interjection"),
        c("Number", "number"),
    ],
};
static GREEK_TENSE: Group = Group {
    name: "Tense",
    joins: false,
    choices: &[
        c("Present", "pres"),
        c("Imperfect", "impf"),
        c("Future", "fut"),
        c("Aorist", "aor"),
        c("Perfect", "perf"),
        c("Pluperfect", "plupf"),
    ],
};
static GREEK_VOICE: Group = Group {
    name: "Voice",
    joins: false,
    choices: &[c("Active", "act"), c("Middle", "mid"), c("Passive", "pass"), c("Middle/passive", "mid/pass")],
};
static GREEK_MOOD: Group = Group {
    name: "Mood",
    joins: false,
    choices: &[
        c("Indicative", "ind"),
        c("Subjunctive", "subj"),
        c("Optative", "opt"),
        c("Imperative", "impv"),
        c("Infinitive", "inf"),
        c("Participle", "ptcp"),
    ],
};
static PERSON: Group = Group {
    name: "Person",
    joins: true,
    choices: &[c("1st", "1"), c("2nd", "2"), c("3rd", "3")],
};
static GREEK_NUMBER_JOINED: Group = Group {
    name: "Number",
    joins: true,
    choices: &[c("Singular", "sg"), c("Plural", "pl")],
};
static GREEK_CASE: Group = Group {
    name: "Case",
    joins: false,
    choices: &[
        c("Nominative", "nom"),
        c("Genitive", "gen"),
        c("Dative", "dat"),
        c("Accusative", "acc"),
        c("Vocative", "voc"),
    ],
};
static GREEK_NUMBER: Group = Group {
    name: "Number",
    joins: false,
    choices: &[c("Singular", "sg"), c("Plural", "pl")],
};
static GREEK_GENDER: Group = Group {
    name: "Gender",
    joins: false,
    choices: &[c("Masculine", "masc"), c("Feminine", "fem"), c("Neuter", "neut")],
};

// ---- Hebrew --------------------------------------------------------------

static HEBREW_KIND: Group = Group {
    name: "Part of speech",
    joins: false,
    choices: &[
        c("Noun", "noun"),
        c("Proper noun", "proper noun"),
        c("Verb", "verb"),
        c("Adjective", "adj"),
        c("Personal pronoun", "pers pron"),
        c("Suffix", "suffix"),
        c("Demonstrative", "demonstrative pron"),
        c("Interrogative pronoun", "interrogative pron"),
        c("Relative", "relative"),
        c("Preposition", "prep"),
        c("Preposition with article", "prep with article"),
        c("Article", "article"),
        c("Conjunction", "conj"),
        c("Object marker", "object marker"),
        c("Adverb", "adv"),
        c("Negative", "negative"),
        c("Interrogative", "interrogative"),
        c("Interjection", "interjection"),
        c("Cardinal", "cardinal"),
        c("Ordinal", "ordinal"),
        c("Directional he", "directional he"),
    ],
};
static HEBREW_STEM: Group = Group {
    name: "Stem",
    joins: false,
    choices: &[
        c("Qal", "qal"),
        c("Niphal", "niphal"),
        c("Piel", "piel"),
        c("Pual", "pual"),
        c("Hiphil", "hiphil"),
        c("Hophal", "hophal"),
        c("Hithpael", "hithpael"),
        c("Polel", "polel"),
        c("Hithpolel", "hithpolel"),
        c("Pilpel", "pilpel"),
    ],
};
static HEBREW_FORM: Group = Group {
    name: "Form",
    joins: false,
    choices: &[
        c("Perfect", "perfect"),
        c("Imperfect", "imperfect"),
        c("Wayyiqtol", "wayyiqtol"),
        c("Weqatal", "weqatal"),
        c("Imperative", "imperative"),
        c("Jussive", "jussive"),
        c("Cohortative", "cohortative"),
        c("Participle", "ptcp"),
        c("Passive participle", "pass ptcp"),
        c("Infinitive construct", "inf cstr"),
        c("Infinitive absolute", "inf abs"),
    ],
};
static HEBREW_GENDER: Group = Group {
    name: "Gender",
    joins: true,
    choices: &[c("Masculine", "m"), c("Feminine", "f"), c("Common", "c"), c("Both", "b")],
};
static HEBREW_NUMBER: Group = Group {
    name: "Number",
    joins: true,
    choices: &[c("Singular", "s"), c("Plural", "p"), c("Dual", "d")],
};
static HEBREW_STATE: Group = Group {
    name: "State",
    joins: false,
    choices: &[c("Absolute", "abs"), c("Construct", "cstr"), c("Determined", "det")],
};

/// The first question, which is always the same one.
pub fn kinds(language: Language) -> &'static Group {
    match language {
        Language::Hebrew => &HEBREW_KIND,
        _ => &GREEK_KIND,
    }
}

/// What has been answered, in the order it was asked: the name of each
/// question and what is written for its answer.
pub type Picks = Vec<(&'static str, &'static str)>;

fn picked<'a>(picks: &'a Picks, name: &str) -> Option<&'a str> {
    picks.iter().find(|(n, _)| *n == name).map(|(_, say)| *say)
}

/// Every question there is to ask, given the answers so far. The first is the
/// part of speech; what follows depends on it, and for a verb on its mood.
pub fn groups(language: Language, picks: &Picks) -> Vec<&'static Group> {
    let mut out = vec![kinds(language)];
    let Some(kind) = picked(picks, "Part of speech") else { return out };
    match language {
        Language::Hebrew => match kind {
            "verb" => {
                out.extend([&HEBREW_STEM, &HEBREW_FORM]);
                match picked(picks, "Form") {
                    None | Some("inf cstr" | "inf abs") => {}
                    Some("ptcp" | "pass ptcp") => {
                        out.extend([&HEBREW_GENDER, &HEBREW_NUMBER, &HEBREW_STATE])
                    }
                    Some(_) => out.extend([&PERSON, &HEBREW_GENDER, &HEBREW_NUMBER]),
                }
            }
            "noun" | "proper noun" | "adj" | "cardinal" | "ordinal" => {
                out.extend([&HEBREW_GENDER, &HEBREW_NUMBER, &HEBREW_STATE])
            }
            "pers pron" | "suffix" => out.extend([&PERSON, &HEBREW_GENDER, &HEBREW_NUMBER]),
            "demonstrative pron" => out.extend([&HEBREW_GENDER, &HEBREW_NUMBER]),
            _ => {}
        },
        _ => match kind {
            "verb" => {
                out.extend([&GREEK_TENSE, &GREEK_VOICE, &GREEK_MOOD]);
                match picked(picks, "Mood") {
                    None | Some("inf") => {}
                    Some("ptcp") => out.extend([&GREEK_CASE, &GREEK_NUMBER, &GREEK_GENDER]),
                    Some(_) => out.extend([&PERSON, &GREEK_NUMBER_JOINED]),
                }
            }
            "prep" | "conj" | "adv" | "particle" | "interjection" => {}
            _ => out.extend([&GREEK_CASE, &GREEK_NUMBER, &GREEK_GENDER]),
        },
    }
    out
}

/// Answer a question, or take the answer back by giving it again. Answers to
/// questions that no longer follow are dropped: a verb made a noun has no
/// tense.
pub fn choose(language: Language, picks: &mut Picks, group: &'static str, say: &'static str) {
    match picks.iter().position(|(n, _)| *n == group) {
        Some(at) if picks[at].1 == say => {
            picks.remove(at);
        }
        Some(at) => picks[at].1 = say,
        None => picks.push((group, say)),
    }
    // Dropping one answer can take another question away, so go round until
    // nothing more goes.
    loop {
        let asked: Vec<&str> = groups(language, picks).iter().map(|g| g.name).collect();
        let before = picks.len();
        picks.retain(|(n, _)| asked.contains(n));
        if picks.len() == before {
            break;
        }
    }
}

/// Write the answers out, in the order the questions are asked.
pub fn spell(language: Language, picks: &Picks) -> String {
    let mut out = String::new();
    let mut last_joined = false;
    for group in groups(language, picks) {
        let Some(say) = picked(picks, group.name) else { continue };
        // The part of speech of a Hebrew verb goes without saying: `qal
        // perfect 3ms`, as the looked-up parsings have it.
        if language == Language::Hebrew && group.name == "Part of speech" && say == "verb" {
            continue;
        }
        if !out.is_empty() && !(group.joins && last_joined) {
            out.push(' ');
        }
        out.push_str(say);
        last_joined = group.joins;
    }
    out
}

/// A parsing said in words: `verb aor act ind 3sg` as "Verb · Aorist ·
/// Active · Indicative · 3rd · Singular". Nothing, where it is not a parsing
/// this module could have written.
pub fn in_words(language: Language, text: &str) -> Option<String> {
    let picks = read(language, text)?;
    let said: Vec<&str> = groups(language, &picks)
        .into_iter()
        .filter_map(|group| {
            let say = picked(&picks, group.name)?;
            group.choices.iter().find(|choice| choice.say == say).map(|choice| choice.label)
        })
        .collect();
    (!said.is_empty()).then(|| said.join(" · "))
}

/// Read a parsing back into answers, if it is one this module could have
/// written. Anything else -- a parsing typed freely, a code left as it came --
/// is not understood, and is left alone.
pub fn read(language: Language, text: &str) -> Option<Picks> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut picks: Picks = Vec::new();
    let mut rest = text;

    // The part of speech, the longest that fits. A Hebrew verb begins with
    // its stem instead.
    let kind = longest(kinds(language), rest, false);
    match kind {
        Some(choice) if !(language == Language::Hebrew && choice.say == "verb") => {
            picks.push(("Part of speech", choice.say));
            rest = rest[choice.say.len()..].trim_start();
        }
        _ if language == Language::Hebrew && longest(&HEBREW_STEM, rest, false).is_some() => {
            picks.push(("Part of speech", "verb"));
        }
        _ => return None,
    }

    let mut at = 1;
    loop {
        let asked = groups(language, &picks);
        let Some(group) = asked.get(at) else { break };
        at += 1;
        if rest.is_empty() {
            break;
        }
        let Some(choice) = longest(group, rest, group.joins) else { continue };
        picks.push((group.name, choice.say));
        rest = &rest[choice.say.len()..];
        if !group.joins || rest.starts_with(' ') {
            rest = rest.trim_start();
        }
    }
    rest.is_empty().then_some(picks)
}

/// How a parsing worked out compares with the one in the key. `None` is
/// right. Otherwise it is what to look at again -- `Tense`, `Case` -- where
/// that can be told, and nothing where it cannot.
///
/// The key says some things the choices do not: that an aorist is a second
/// aorist, that a verb is deponent, that a noun is a title. Those are not
/// held against the answer.
pub fn differs(language: Language, mine: &str, key: &str) -> Option<Vec<&'static str>> {
    let parts = |text: &str| -> Vec<String> {
        text.to_lowercase()
            .split(" + ")
            .map(|part| part.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|part| !part.is_empty())
            // The key writes a conjunction joined to a verb as `c`.
            .map(|part| if part == "c" { "conj".to_string() } else { part })
            .collect()
    };
    let (mine, key) = (parts(mine), parts(key));
    if mine.len() != key.len() {
        return Some(vec!["how many parts the word has"]);
    }
    let mut wrong: Vec<&'static str> = Vec::new();
    for (mine, key) in mine.iter().zip(&key) {
        if mine == key {
            continue;
        }
        let (Some(mine), Some(key)) = (read(language, mine), understood(language, key)) else {
            return Some(Vec::new());
        };
        let mut names: Vec<&'static str> = mine.iter().chain(&key).map(|(name, _)| *name).collect();
        names.dedup();
        for name in names {
            if picked(&mine, name) != picked(&key, name) && !wrong.contains(&name) {
                wrong.push(name);
            }
        }
    }
    (!wrong.is_empty()).then_some(wrong)
}

/// Read a part of the key's parsing, leaving out what the choices have no
/// word for.
fn understood(language: Language, part: &str) -> Option<Picks> {
    let plain: Vec<&str> = part
        .split(' ')
        .map(|word| match word {
            "2aor" => "aor",
            "2fut" => "fut",
            "2perf" => "perf",
            "2plupf" => "plupf",
            other => other,
        })
        .collect();
    if let Some(picks) = read(language, &plain.join(" ")) {
        return Some(picks);
    }
    // One word too many, or two: find which.
    let without = |skip: &[usize]| -> Option<Picks> {
        let kept: Vec<&str> =
            plain.iter().enumerate().filter(|(n, _)| !skip.contains(n)).map(|(_, w)| *w).collect();
        read(language, &kept.join(" "))
    };
    for a in 0..plain.len() {
        if let Some(picks) = without(&[a]) {
            return Some(picks);
        }
    }
    for a in 0..plain.len() {
        for b in a + 1..plain.len() {
            if let Some(picks) = without(&[a, b]) {
                return Some(picks);
            }
        }
    }
    None
}

/// The longest answer to a question that the text begins with. Unless it
/// joins, it has to end where a word does.
fn longest(group: &Group, text: &str, joins: bool) -> Option<Choice> {
    group
        .choices
        .iter()
        .filter(|choice| {
            text.strip_prefix(choice.say)
                .is_some_and(|after| joins || after.is_empty() || after.starts_with(' '))
        })
        .max_by_key(|choice| choice.say.len())
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(language: Language, picks: &Picks) -> Vec<&'static str> {
        groups(language, picks).iter().map(|g| g.name).collect()
    }

    #[test]
    fn what_is_asked_follows_from_what_was_answered() {
        let g = Language::Greek;
        let mut picks = Picks::new();
        assert_eq!(names(g, &picks), ["Part of speech"]);
        choose(g, &mut picks, "Part of speech", "noun");
        assert_eq!(names(g, &picks), ["Part of speech", "Case", "Number", "Gender"]);
        choose(g, &mut picks, "Part of speech", "prep");
        assert_eq!(names(g, &picks), ["Part of speech"]);
        choose(g, &mut picks, "Part of speech", "verb");
        assert_eq!(names(g, &picks), ["Part of speech", "Tense", "Voice", "Mood"]);
        choose(g, &mut picks, "Mood", "ind");
        assert_eq!(names(g, &picks).last(), Some(&"Number"));
        assert!(names(g, &picks).contains(&"Person"));
        choose(g, &mut picks, "Mood", "ptcp");
        assert!(names(g, &picks).contains(&"Case"));
        assert!(!names(g, &picks).contains(&"Person"));
        choose(g, &mut picks, "Mood", "inf");
        assert_eq!(names(g, &picks), ["Part of speech", "Tense", "Voice", "Mood"]);
    }

    #[test]
    fn answers_are_written_as_the_key_writes_them() {
        let g = Language::Greek;
        let mut picks = Picks::new();
        for (group, say) in
            [("Part of speech", "verb"), ("Tense", "aor"), ("Voice", "act"), ("Mood", "ind"), ("Person", "3"), ("Number", "sg")]
        {
            choose(g, &mut picks, group, say);
        }
        assert_eq!(spell(g, &picks), "verb aor act ind 3sg");

        // Answered out of order, written in order.
        let mut picks = Picks::new();
        for (group, say) in [("Part of speech", "noun"), ("Gender", "fem"), ("Case", "dat"), ("Number", "sg")] {
            choose(g, &mut picks, group, say);
        }
        assert_eq!(spell(g, &picks), "noun dat sg fem");

        let h = Language::Hebrew;
        let mut picks = Picks::new();
        for (group, say) in [
            ("Part of speech", "verb"),
            ("Stem", "qal"),
            ("Form", "perfect"),
            ("Person", "3"),
            ("Gender", "m"),
            ("Number", "s"),
        ] {
            choose(h, &mut picks, group, say);
        }
        assert_eq!(spell(h, &picks), "qal perfect 3ms");
    }

    #[test]
    fn an_answer_given_again_is_taken_back_and_what_hung_on_it_goes_too() {
        let g = Language::Greek;
        let mut picks = Picks::new();
        for (group, say) in [("Part of speech", "verb"), ("Tense", "pres"), ("Mood", "ind"), ("Person", "1")] {
            choose(g, &mut picks, group, say);
        }
        choose(g, &mut picks, "Mood", "ind");
        assert_eq!(spell(g, &picks), "verb pres");
        choose(g, &mut picks, "Part of speech", "verb");
        assert!(picks.is_empty(), "taking back the part of speech takes back everything");
    }

    #[test]
    fn a_parsing_is_read_back_into_its_answers() {
        for (language, text) in [
            (Language::Greek, "verb aor act ind 3sg"),
            (Language::Greek, "verb perf mid ptcp nom sg masc"),
            (Language::Greek, "verb pres act inf"),
            (Language::Greek, "noun dat sg fem"),
            (Language::Greek, "pers pron gen sg"),
            (Language::Greek, "article acc pl neut"),
            (Language::Greek, "prep"),
            (Language::Greek, "verb aor"),
            (Language::Hebrew, "qal perfect 3ms"),
            (Language::Hebrew, "hiphil wayyiqtol 3mp"),
            (Language::Hebrew, "qal ptcp ms abs"),
            (Language::Hebrew, "piel inf cstr"),
            (Language::Hebrew, "noun fs abs"),
            (Language::Hebrew, "noun mp cstr"),
            (Language::Hebrew, "suffix 3ms"),
            (Language::Hebrew, "prep with article"),
            (Language::Hebrew, "object marker"),
        ] {
            let picks = read(language, text).unwrap_or_else(|| panic!("{text} was not understood"));
            assert_eq!(spell(language, &picks), text);
        }
    }

    #[test]
    fn a_parsing_is_said_in_words() {
        let mut picks: Picks = Vec::new();
        let asked = groups(Language::Greek, &picks);
        let (name, first) = (asked[0].name, &asked[0].choices[0]);
        choose(Language::Greek, &mut picks, name, first.say);
        let code = spell(Language::Greek, &picks);
        let said = in_words(Language::Greek, &code).expect("what was written here is read");
        assert!(said.starts_with(first.label), "{said}");
        assert_eq!(in_words(Language::Greek, "nothing this module wrote"), None);
        assert_eq!(in_words(Language::Greek, ""), None);
    }

    #[test]
    fn what_was_not_written_here_is_left_alone() {
        assert_eq!(read(Language::Greek, "noun nominative singular"), None);
        assert_eq!(read(Language::Greek, "V-AAI-3S"), None);
        assert_eq!(read(Language::Greek, "nounish"), None);
        assert_eq!(read(Language::Hebrew, "gentilic noun mp abs"), None);
        assert_eq!(read(Language::Greek, ""), None);
    }

    #[test]
    fn the_looked_up_parsings_are_mostly_read() {
        // What the lookup writes and what is written here are one vocabulary.
        for code in ["HVqp3ms", "HNcfsa", "HR", "HC", "HTd", "HVhw3mp", "HVqrmsa", "HNcmpc"] {
            let said = crate::source::hebrew_parse(code);
            assert!(read(Language::Hebrew, &said).is_some(), "{code}: {said}");
        }
        for code in ["V.AAI3S", "N.DSF", "RA.NSM", "P", "C", "V.PAPNSM", "V.AAN"] {
            let said = crate::source::septuagint_parse(code);
            assert!(read(Language::Greek, &said).is_some(), "{code}: {said}");
        }
    }
    #[test]
    fn a_parsing_is_checked_against_the_key() {
        use Language::{Greek, Hebrew};
        assert_eq!(differs(Greek, "noun dat sg fem", "noun dat sg fem"), None);
        assert_eq!(differs(Greek, " Noun  dat sg fem ", "noun dat sg fem"), None);
        assert_eq!(differs(Greek, "noun gen sg fem", "noun dat sg fem"), Some(vec!["Case"]));
        assert_eq!(differs(Greek, "verb pres act ind 3sg", "verb aor mid ind 3pl"), Some(vec!["Tense", "Voice", "Number"]));
        assert_eq!(differs(Greek, "adj nom sg masc", "noun nom sg masc"), Some(vec!["Part of speech"]));
        // What the key says beyond the choices is not held against it.
        assert_eq!(differs(Greek, "verb aor mid ind 3sg", "verb 2aor mid dep ind 3sg"), None);
        assert_eq!(differs(Greek, "noun acc sg masc", "noun acc sg masc title"), None);
        assert_eq!(differs(Greek, "noun acc pl masc", "noun acc sg masc title"), Some(vec!["Number"]));
        // Something left unsaid is something to look at.
        assert_eq!(differs(Greek, "noun dat", "noun dat sg fem"), Some(vec!["Number", "Gender"]));
        // Parts are compared in turn.
        assert_eq!(differs(Hebrew, "conj + qal wayyiqtol 3ms", "c + qal wayyiqtol 3ms"), None);
        assert_eq!(differs(Hebrew, "prep + noun ms abs", "prep + noun ms cstr"), Some(vec!["State"]));
        assert_eq!(differs(Hebrew, "noun ms cstr", "prep + noun ms cstr"), Some(vec!["how many parts the word has"]));
        // And what cannot be read is only known to differ.
        assert_eq!(differs(Greek, "something else", "noun dat sg fem"), Some(vec![]));
    }

}
