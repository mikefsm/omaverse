//! Sentence diagrams: a free canvas carrying the words of a passage and the
//! Reed-Kellogg strokes they sit on.
//!
//! Nothing here snaps or checks grammar. The diagram is a drawing: words have a
//! position, lines have two ends, and both are moved by hand. What the file
//! does keep is the link back to the interlinear — every placed word remembers
//! the word id it came from, so a diagram can be read against the sheet it was
//! made from even after the text has been glossed further.

use crate::interlinear::Interlinear;
use serde::{Deserialize, Serialize};

fn diagram_kind() -> String {
    "diagram".to_string()
}

/// Is this TOML a diagram rather than an interlinear? Both live in `.toml`
/// files, so the file says which it is in its first key.
pub fn is_diagram(head: &str) -> bool {
    head.lines().take(10).any(|line| {
        let line = line.trim();
        line.starts_with("kind")
            && line
                .split_once('=')
                .is_some_and(|(_, v)| v.trim().trim_matches('"').trim() == "diagram")
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stroke {
    Solid,
    /// Conjunctions and the lines joining a subordinate clause to what it
    /// modifies are drawn broken.
    Dotted,
}

/// Which of the two books a line type is drawn from.
///
/// The types and what they are called follow Thomas Schreiner's chapter on
/// diagramming Greek in *Interpreting the Pauline Epistles*, and Phillip
/// Marshall's notes for Hebrew on Kantenwein's *Diagrammatical Analysis*.
/// They agree on the frame of a clause and differ in what hangs from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Both,
    Greek,
    Hebrew,
}

impl Source {
    pub fn all() -> [Source; 3] {
        [Source::Both, Source::Greek, Source::Hebrew]
    }

    pub fn title(self) -> &'static str {
        match self {
            Source::Both => "In both",
            Source::Greek => "Greek, after Schreiner",
            Source::Hebrew => "Hebrew, after Marshall",
        }
    }
}

/// One stroke of a line type: where it runs from the point the type is
/// dropped at, how it is drawn, and which earlier stroke holds it — that
/// stroke's place in the list, how far along it, and how far along this one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub at: (f64, f64, f64, f64),
    pub stroke: Stroke,
    pub held: Option<(usize, f64, f64)>,
}

/// The line types, offered as a palette. Each is only a starting shape: once
/// placed, every stroke of it can be dragged and its ends pulled anywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// The horizontal line a clause sits on.
    Base,
    /// The full vertical between subject and verb, crossing the base.
    Divider,
    /// The shorter vertical before a direct object, which stands on the base
    /// without crossing it.
    Stop,
    /// The line before a predicate nominative, sloping back toward a
    /// subject on its left.
    Lean,
    /// What lifts a clause, participle or infinitive off the line.
    Stilts,
    /// The straight broken line joining compound parts.
    DottedDrop,
    /// A slant a modifier is written along.
    Slant,

    TwoSubjects,
    TwoObjects,
    Appositive,
    Diagonal,
    Vertical,
    Absolute,
    Subordinate,
    Relative,
    SubjectAccusative,
    Vocative,
    Coordinating,

    BrokenJagged,
    LeanHebrew,
    IndirectObject,
    Phrase,
    Step,
    Omitted,
    PrepMark,
    SuffixMark,
}

impl Preset {
    /// What it is called under its button.
    pub fn label(self) -> &'static str {
        match self {
            Preset::Base => "Base line",
            Preset::Divider => "Subject | verb",
            Preset::Stop => "Direct object",
            Preset::Lean => "Predicate",
            Preset::Stilts => "Stilts",
            Preset::DottedDrop => "Straight broken",
            Preset::Slant => "Slant",
            Preset::TwoSubjects => "Two subjects",
            Preset::TwoObjects => "Two objects",
            Preset::Appositive => "Appositive",
            Preset::Diagonal => "Diagonal",
            Preset::Vertical => "Adverbial",
            Preset::Absolute => "Genitive absolute",
            Preset::Subordinate => "Subordinate clause",
            Preset::Relative => "Relative clause",
            Preset::SubjectAccusative => "Subject accusative",
            Preset::Vocative => "Vocative",
            Preset::Coordinating => "Coordinating",
            Preset::BrokenJagged => "Jagged broken",
            Preset::LeanHebrew => "Predicate",
            Preset::IndirectObject => "Indirect object",
            Preset::Phrase => "Prepositional phrase",
            Preset::Step => "Construct",
            Preset::Omitted => "Omitted",
            Preset::PrepMark => "Preposition",
            Preset::SuffixMark => "Suffix",
        }
    }

    /// What it is for, as the book it comes from has it.
    pub fn hint(self) -> &'static str {
        match self {
            Preset::Base => "The horizontal line the subject and its verb are placed on",
            Preset::Divider => "A vertical line through the horizontal, separating the subject and the verb",
            Preset::Stop => "A vertical line above the horizontal, separating the verb and its direct object",
            Preset::Lean => {
                "A line sloping back toward the subject, before a predicate nominative or \
                 adjective; and before a predicate accusative, sloping toward its object"
            }
            Preset::Stilts => {
                "Lifts a clause off the line. Schreiner: subject and object clauses, \
                 complementary infinitives, supplementary participles. Marshall: participles \
                 used as nouns or adjectives, relative clauses, clauses used as nouns, direct speech"
            }
            Preset::DottedDrop => {
                "A straight broken line. Marshall: joins compound clauses at their beginning, \
                 with the conjunction on it. Schreiner: between compound parts"
            }
            Preset::Slant => "In neither book: a single slant with the modifier written along it",
            Preset::TwoSubjects => "Two subjects, or any two parts, coming together into one line, the conjunction between",
            Preset::TwoObjects => {
                "One line parting into two: an object of person and an object of thing, \
                 two verbs, or the two sides of a μέν–δέ construction"
            }
            Preset::Appositive => "The equal sign, between a word and what stands in apposition to it",
            Preset::Diagonal => {
                "A diagonal line under the word modified: a dative or indirect object, a genitive, \
                 a prepositional phrase, an attributive adjective or participle, an infinitive that modifies"
            }
            Preset::Vertical => {
                "A vertical line under the main verb: an adverbial participle, or an infinitive \
                 of purpose, result or time"
            }
            Preset::Absolute => "A vertical dashed line under the main verb, for a genitive absolute",
            Preset::Subordinate => {
                "A diagonal under the main verb, the conjunction beside it: causal, result, purpose, \
                 temporal, locative, comparative and conditional clauses, and a clause that explains a word"
            }
            Preset::Relative => "A dashed line drawn from a relative clause up to its antecedent",
            Preset::SubjectAccusative => {
                "Double lines, between the subject accusative of an infinitive and the infinitive"
            }
            Preset::Vocative => "A line of its own, disconnected from the main lines, for a vocative or exclamation",
            Preset::Coordinating => "A short line above and before the main clause, for a coordinating conjunction",
            Preset::BrokenJagged => {
                "A jagged broken line, joining a subordinate clause to the verb it depends on, \
                 with the conjunction on it"
            }
            Preset::LeanHebrew => "The predicate's line in Hebrew order, sloping toward a subject on its right",
            Preset::IndirectObject => {
                "On the base line, slanting away from the verb, in Hebrew order; \
                 pull an end across for Greek order"
            }
            Preset::Phrase => "A step under the word modified, in Hebrew order: the preposition, a stop, and its object",
            Preset::Step => "A further step down, for the next word of a construct chain",
            Preset::Omitted => "An x, where something is implied and left unstated",
            Preset::PrepMark => "Marks the preposition's place when the preposition cannot be separated from its word",
            Preset::SuffixMark => "Marks the place of a suffix that cannot be separated from its word",
        }
    }

    pub fn source(self) -> Source {
        match self {
            Preset::Base
            | Preset::Divider
            | Preset::Stop
            | Preset::Lean
            | Preset::Stilts
            | Preset::DottedDrop
            | Preset::Slant => Source::Both,
            Preset::TwoSubjects
            | Preset::TwoObjects
            | Preset::Appositive
            | Preset::Diagonal
            | Preset::Vertical
            | Preset::Absolute
            | Preset::Subordinate
            | Preset::Relative
            | Preset::SubjectAccusative
            | Preset::Vocative
            | Preset::Coordinating => Source::Greek,
            Preset::BrokenJagged
            | Preset::LeanHebrew
            | Preset::IndirectObject
            | Preset::Phrase
            | Preset::Step
            | Preset::Omitted
            | Preset::PrepMark
            | Preset::SuffixMark => Source::Hebrew,
        }
    }

    /// What is written, for the types that are a sign and not a stroke.
    pub fn mark(self) -> Option<&'static str> {
        match self {
            Preset::Appositive => Some("="),
            Preset::SubjectAccusative => Some("‖"),
            Preset::Omitted => Some("x"),
            Preset::PrepMark => Some("[prep]"),
            Preset::SuffixMark => Some("[sfx]"),
            _ => None,
        }
    }

    /// Whether it is understood against a base line, which its button shows.
    pub fn on_base(self) -> bool {
        !matches!(
            self,
            Preset::Base | Preset::Vocative | Preset::Coordinating | Preset::TwoSubjects | Preset::TwoObjects
        ) && self.mark().is_none()
    }

    /// The strokes it is made of, the first of which carries the rest.
    pub fn parts(self) -> Vec<Part> {
        let solid = |at| Part { at, stroke: Stroke::Solid, held: None };
        let dotted = |at| Part { at, stroke: Stroke::Dotted, held: None };
        let on = |part: Part, host: usize, t: f64, s: f64| Part { held: Some((host, t, s)), ..part };
        match self {
            Preset::Base => vec![solid((-90.0, 0.0, 90.0, 0.0))],
            Preset::Divider => vec![solid((0.0, -26.0, 0.0, 16.0))],
            Preset::Stop => vec![solid((0.0, -26.0, 0.0, 0.0))],
            // Up and to the left: back toward the subject.
            Preset::Lean | Preset::IndirectObject => vec![solid((8.0, 0.0, -8.0, -26.0))],
            Preset::LeanHebrew => vec![solid((-8.0, 0.0, 8.0, -26.0))],
            Preset::Stilts => vec![
                solid((0.0, 0.0, 0.0, -40.0)),
                on(solid((0.0, -10.0, -6.0, 0.0)), 0, 0.25, 0.0),
                on(solid((0.0, -10.0, 6.0, 0.0)), 0, 0.25, 0.0),
            ],
            Preset::DottedDrop => vec![dotted((0.0, -30.0, 0.0, 30.0))],
            Preset::Slant => vec![solid((0.0, 0.0, 24.0, 36.0))],
            Preset::TwoSubjects => vec![
                solid((-26.0, -22.0, 0.0, 0.0)),
                on(solid((-26.0, 22.0, 0.0, 0.0)), 0, 1.0, 1.0),
                on(solid((-96.0, -22.0, -26.0, -22.0)), 0, 0.0, 1.0),
                on(solid((-96.0, 22.0, -26.0, 22.0)), 1, 0.0, 1.0),
            ],
            Preset::TwoObjects => vec![
                solid((0.0, 0.0, 26.0, -22.0)),
                on(solid((0.0, 0.0, 26.0, 22.0)), 0, 0.0, 0.0),
                on(solid((26.0, -22.0, 96.0, -22.0)), 0, 1.0, 0.0),
                on(solid((26.0, 22.0, 96.0, 22.0)), 1, 1.0, 0.0),
            ],
            Preset::Diagonal => {
                vec![solid((10.0, 0.0, 0.0, 24.0)), on(solid((0.0, 24.0, 84.0, 24.0)), 0, 1.0, 0.0)]
            }
            Preset::Vertical => {
                vec![solid((0.0, 0.0, 0.0, 30.0)), on(solid((0.0, 30.0, 90.0, 30.0)), 0, 1.0, 0.0)]
            }
            Preset::Absolute => {
                vec![dotted((0.0, 0.0, 0.0, 34.0)), on(solid((0.0, 34.0, 110.0, 34.0)), 0, 1.0, 0.0)]
            }
            Preset::Subordinate => {
                vec![solid((22.0, 0.0, 0.0, 46.0)), on(solid((0.0, 46.0, 120.0, 46.0)), 0, 1.0, 0.0)]
            }
            Preset::Relative => vec![dotted((0.0, 0.0, 34.0, 40.0))],
            Preset::Vocative => vec![solid((-34.0, 0.0, 34.0, 0.0))],
            Preset::Coordinating => vec![solid((-16.0, 0.0, 16.0, 0.0))],
            Preset::BrokenJagged => vec![
                dotted((0.0, 0.0, 0.0, 18.0)),
                on(dotted((0.0, 18.0, -24.0, 18.0)), 0, 1.0, 0.0),
                on(dotted((-24.0, 18.0, -24.0, 36.0)), 1, 1.0, 0.0),
            ],
            // Hebrew is read from the right, so what hangs runs leftward.
            Preset::Phrase => vec![
                solid((0.0, 0.0, 0.0, 26.0)),
                on(solid((0.0, 26.0, -110.0, 26.0)), 0, 1.0, 0.0),
                on(solid((-44.0, 8.0, -44.0, 26.0)), 1, 0.4, 1.0),
            ],
            Preset::Step => {
                vec![solid((0.0, 0.0, 0.0, 22.0)), on(solid((0.0, 22.0, -70.0, 22.0)), 0, 1.0, 0.0)]
            }
            Preset::Appositive
            | Preset::SubjectAccusative
            | Preset::Omitted
            | Preset::PrepMark
            | Preset::SuffixMark => Vec::new(),
        }
    }

    /// The first stroke's shape, as offsets from the point it is dropped at.
    #[cfg(test)]
    pub fn offsets(self) -> (f64, f64, f64, f64) {
        self.parts().first().map_or((0.0, 0.0, 0.0, 0.0), |part| part.at)
    }

    /// Every line type, in the order they are offered.
    pub fn all() -> [Preset; 26] {
        [
            Preset::Base,
            Preset::Divider,
            Preset::Stop,
            Preset::Lean,
            Preset::Stilts,
            Preset::DottedDrop,
            Preset::Slant,
            Preset::TwoSubjects,
            Preset::TwoObjects,
            Preset::Appositive,
            Preset::Diagonal,
            Preset::Vertical,
            Preset::Absolute,
            Preset::Subordinate,
            Preset::Relative,
            Preset::SubjectAccusative,
            Preset::Vocative,
            Preset::Coordinating,
            Preset::BrokenJagged,
            Preset::LeanHebrew,
            Preset::IndirectObject,
            Preset::Phrase,
            Preset::Step,
            Preset::Omitted,
            Preset::PrepMark,
            Preset::SuffixMark,
        ]
    }
}

/// A line held to another line. `t` says where along the host they touch and
/// `s` says where along this line, so a divider can be held by its middle while
/// a slant is held by its head.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    pub host: String,
    pub t: f64,
    pub s: f64,
}

/// A word sitting on a line, at `t` along it. Its position is worked out from
/// the line rather than stored, so it cannot drift out of place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rest {
    pub host: String,
    pub t: f64,
}

/// A word carried over from the interlinear, whether placed yet or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankWord {
    /// The interlinear's word id. The link back to the sheet.
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gloss: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parse: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lemma: Option<String>,
    /// The verse it stands in, as `18:1`, where the sheet knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verse: Option<String>,
}

impl BankWord {
    /// A word as the sheet has it. What was written under the word on the
    /// sheet is what is carried; where nothing was, what the sheet's text
    /// says of the word stands in, since by the time a word is being placed
    /// in a diagram it is being looked up, not worked out.
    pub fn of(word: &crate::interlinear::Word) -> BankWord {
        let said = |own: &Option<String>, name: &str| {
            own.as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or(word.key(name))
                .map(str::to_string)
        };
        BankWord {
            id: word.id.clone(),
            text: word.text.clone(),
            gloss: said(&word.gloss, "gloss"),
            parse: said(&word.parse, "parse"),
            lemma: said(&word.lemma, "lemma"),
            verse: word.verse.clone(),
        }
    }

    /// What is known of the word, a line to each thing, for showing when it
    /// is pointed at. Nothing if nothing is known.
    pub fn about(&self) -> Option<String> {
        let mut lines: Vec<String> =
            [&self.gloss, &self.parse].into_iter().flatten().cloned().collect();
        let last: Vec<&str> = [self.lemma.as_deref(), self.verse.as_deref()].into_iter().flatten().collect();
        if !last.is_empty() {
            lines.push(last.join(" · "));
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
}

/// Something written on the canvas: a word from the bank, or a free label for
/// anything the words do not cover.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub text: String,
    /// The word in the bank this came from, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    /// Where the text sits when it is not on a line: the middle of its
    /// baseline. Ignored while `rest` is set.
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<Rest>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub id: String,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub stroke: Stroke,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagram {
    /// Always "diagram". Interlinears and diagrams are both TOML, and this is
    /// what tells them apart without parsing the whole file.
    #[serde(default = "diagram_kind")]
    pub kind: String,
    /// The passage, as `Romans 8:4`.
    pub reference: String,
    /// The interlinear this came from, as a file name beside it where possible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Every word of the passage, in order. Those not placed make up the bank.
    #[serde(default)]
    pub words: Vec<BankWord>,
    #[serde(default)]
    pub labels: Vec<Label>,
    #[serde(default)]
    pub lines: Vec<Line>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    next_id: Option<u32>,
}

impl Diagram {
    pub fn new(reference: impl Into<String>) -> Diagram {
        Diagram {
            kind: diagram_kind(),
            reference: reference.into(),
            source: None,
            words: Vec::new(),
            labels: Vec::new(),
            lines: Vec::new(),
            next_id: None,
        }
    }

    /// Start a diagram from a sheet: the same passage, every word to hand.
    pub fn from_interlinear(sheet: &Interlinear, source: Option<String>) -> Diagram {
        let mut d = Diagram::new(sheet.reference.clone());
        d.source = source;
        d.words = sheet
            .words
            .iter()
            .map(BankWord::of)
            .collect();
        d
    }

    /// What re-reading the sheet changed.
    pub fn sync_from(&mut self, sheet: &Interlinear) -> Sync {
        let mut report = Sync::default();

        // Follow the sheet's order, keeping each word's own text up to date.
        let mut fresh: Vec<BankWord> = Vec::new();
        for w in &sheet.words {
            let now = BankWord::of(w);
            match self.words.iter().find(|b| b.id == w.id) {
                Some(old) => {
                    if *old != now {
                        report.updated += 1;
                    }
                }
                None => report.added += 1,
            }
            fresh.push(now);
        }

        // A word taken out of the sheet is only dropped here if it was never
        // used. One already on the canvas stays: the drawing is the work, and
        // removing strokes from under it would be worse than a stale word.
        for old in &self.words {
            if sheet.word(&old.id).is_none() {
                if self.labels.iter().any(|l| l.word.as_deref() == Some(&old.id)) {
                    report.orphaned += 1;
                    fresh.push(old.clone());
                } else {
                    report.removed += 1;
                }
            }
        }

        self.words = fresh;

        // A word already placed shows the sheet's spelling, not the one it was
        // carried over with.
        let renames: Vec<(String, String)> = self
            .labels
            .iter()
            .filter_map(|l| {
                let id = l.word.as_deref()?;
                let now = sheet.word(id)?;
                (now.text != l.text).then(|| (l.id.clone(), now.text.clone()))
            })
            .collect();
        report.relabelled = renames.len();
        for (label, text) in renames {
            if let Some(l) = self.label_mut(&label) {
                l.text = text;
            }
        }
        report
    }

    pub fn parse(text: &str) -> Result<Diagram, toml::de::Error> {
        let mut d: Diagram = toml::from_str(text)?;
        d.tidy();
        // A file can be edited by hand, and a joint is the authority on where a
        // line sits, so put everything back where its joints say.
        d.reconcile();
        Ok(d)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).unwrap_or_default()
    }

    /// The words still waiting to be placed, in the order they read.
    #[cfg(test)]
    pub fn bank(&self) -> Vec<&BankWord> {
        self.words.iter().filter(|w| !self.is_placed(&w.id)).collect()
    }

    /// How many of the sheet's words are on the canvas, and how many there
    /// are.
    pub fn placed(&self) -> (usize, usize) {
        (self.words.iter().filter(|w| self.is_placed(&w.id)).count(), self.words.len())
    }

    pub fn is_placed(&self, word_id: &str) -> bool {
        self.labels.iter().any(|l| l.word.as_deref() == Some(word_id))
    }

    /// Put a word from the bank onto the canvas. A word is placed once; asking
    /// again gives back the label already there.
    pub fn place(&mut self, word_id: &str, x: f64, y: f64) -> Option<String> {
        if let Some(existing) = self
            .labels
            .iter()
            .find(|l| l.word.as_deref() == Some(word_id))
        {
            return Some(existing.id.clone());
        }
        let text = self.words.iter().find(|w| w.id == word_id)?.text.clone();
        let id = self.fresh_id();
        self.labels.push(Label {
            id: id.clone(),
            text,
            word: Some(word_id.to_string()),
            x,
            y,
            rest: None,
        });
        self.tidy();
        Some(id)
    }

    /// Write something that is not one of the passage's words.
    pub fn add_free_label(&mut self, text: impl Into<String>, x: f64, y: f64) -> String {
        let id = self.fresh_id();
        self.labels.push(Label {
            id: id.clone(),
            text: text.into(),
            word: None,
            x,
            y,
            rest: None,
        });
        self.tidy();
        id
    }

    /// Put a line type down at a point: every stroke of it, each held to
    /// the one that carries it, so that moving the first moves them all.
    /// Returns the first, or nothing for a type that is a sign and has no
    /// strokes.
    pub fn add_shape(&mut self, preset: Preset, x: f64, y: f64) -> Option<String> {
        let mut ids: Vec<String> = Vec::new();
        for part in preset.parts() {
            let (dx1, dy1, dx2, dy2) = part.at;
            let id = self.fresh_id();
            self.lines.push(Line {
                id: id.clone(),
                x1: x + dx1,
                y1: y + dy1,
                x2: x + dx2,
                y2: y + dy2,
                stroke: part.stroke,
                joint: part.held.map(|(host, t, s)| Joint { host: ids[host].clone(), t, s }),
            });
            ids.push(id);
        }
        self.tidy();
        ids.into_iter().next()
    }

    /// Put down a line type that has strokes, and say which is its first.
    pub fn add_line(&mut self, preset: Preset, x: f64, y: f64) -> String {
        self.add_shape(preset, x, y).expect("a line type with strokes")
    }

    pub fn label(&self, id: &str) -> Option<&Label> {
        self.labels.iter().find(|l| l.id == id)
    }

    pub fn label_mut(&mut self, id: &str) -> Option<&mut Label> {
        self.labels.iter_mut().find(|l| l.id == id)
    }

    pub fn line(&self, id: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.id == id)
    }

    pub fn line_mut(&mut self, id: &str) -> Option<&mut Line> {
        self.lines.iter_mut().find(|l| l.id == id)
    }

    /// Take a label off the canvas. A word returns to the bank by doing so.
    pub fn remove_label(&mut self, id: &str) -> Option<Label> {
        let at = self.labels.iter().position(|l| l.id == id)?;
        let high = self.high_water();
        let label = self.labels.remove(at);
        self.mark(high);
        Some(label)
    }

    pub fn remove_line(&mut self, id: &str) -> Option<Line> {
        let at = self.lines.iter().position(|l| l.id == id)?;
        let high = self.high_water();
        // What it held is let go where it stands rather than vanishing with it.
        // This has to happen while the line is still here, since that is the
        // only thing that knows where those words are.
        let orphans: Vec<String> = self
            .labels
            .iter()
            .filter(|l| l.rest.as_ref().is_some_and(|r| r.host == id))
            .map(|l| l.id.clone())
            .collect();
        for orphan in orphans {
            self.free_label(&orphan);
        }
        let line = self.lines.remove(at);
        for other in self.lines.iter_mut() {
            if other.joint.as_ref().is_some_and(|j| j.host == id) {
                other.joint = None;
            }
        }
        self.mark(high);
        Some(line)
    }

    /// How far the numbering has got, before anything is taken away.
    fn high_water(&self) -> u32 {
        self.next_id.unwrap_or(0).max(self.implied_next())
    }

    fn mark(&mut self, high: u32) {
        self.next_id = Some(high);
        self.tidy();
    }

    /// The line nearest a point, within `tol`. Ends are preferred over middles
    /// so a handle can be grabbed where two lines meet.
    pub fn line_at(&self, x: f64, y: f64, tol: f64) -> Option<&Line> {
        self.lines
            .iter()
            .rev()
            .map(|l| (l, distance_to_segment(x, y, l.x1, l.y1, l.x2, l.y2)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(l, _)| l)
    }

    /// Which end of a line a point is grabbing, if either.
    pub fn end_at(&self, line: &Line, x: f64, y: f64, tol: f64) -> Option<End> {
        let a = (x - line.x1).hypot(y - line.y1);
        let b = (x - line.x2).hypot(y - line.y2);
        if a <= tol && a <= b {
            Some(End::First)
        } else if b <= tol {
            Some(End::Second)
        } else {
            None
        }
    }

    // ---- attachment --------------------------------------------------------

    /// Every line held, directly or not, by this one.
    pub fn descendants(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut frontier = vec![id.to_string()];
        while let Some(current) = frontier.pop() {
            for line in &self.lines {
                let held = line.joint.as_ref().is_some_and(|j| j.host == current);
                if held && !out.iter().any(|x| x == &line.id) && line.id != id {
                    out.push(line.id.clone());
                    frontier.push(line.id.clone());
                }
            }
        }
        out
    }

    /// Would holding `child` to `host` close a loop?
    pub fn would_cycle(&self, child: &str, host: &str) -> bool {
        child == host || self.descendants(child).iter().any(|d| d == host)
    }

    /// Lines in an order where a host always comes before what it holds. A
    /// joint that forms a loop is dropped rather than followed.
    fn settled_order(&self) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();
        let mut left: Vec<&Line> = self.lines.iter().collect();
        while !left.is_empty() {
            let before = left.len();
            left.retain(|line| {
                let ready = match &line.joint {
                    None => true,
                    Some(j) => {
                        // A joint to a line that is not here holds nothing up.
                        self.line(&j.host).is_none() || order.iter().any(|x| x == &j.host)
                    }
                };
                if ready {
                    order.push(line.id.clone());
                }
                !ready
            });
            if left.len() == before {
                // Whatever is left is in a loop; leave it where it is.
                order.extend(left.iter().map(|l| l.id.clone()));
                break;
            }
        }
        order
    }

    /// Put every jointed line back where its host says it belongs.
    pub fn reconcile(&mut self) {
        for id in self.settled_order() {
            let Some(joint) = self.line(&id).and_then(|l| l.joint.clone()) else { continue };
            let Some(host) = self.line(&joint.host) else { continue };
            let (hx, hy) = point_at(host, joint.t);
            let Some(line) = self.line(&id) else { continue };
            let (cx, cy) = point_at(line, joint.s);
            let (dx, dy) = (hx - cx, hy - cy);
            if dx == 0.0 && dy == 0.0 {
                continue;
            }
            // Only this line: what it holds comes later in the order.
            if let Some(line) = self.line_mut(&id) {
                line.x1 += dx;
                line.y1 += dy;
                line.x2 += dx;
                line.y2 += dy;
            }
        }
    }

    /// Move a line and everything hanging off it.
    pub fn shift_line(&mut self, id: &str, dx: f64, dy: f64) {
        let mut moving = self.descendants(id);
        moving.push(id.to_string());
        for id in moving {
            if let Some(line) = self.line_mut(&id) {
                line.x1 += dx;
                line.y1 += dy;
                line.x2 += dx;
                line.y2 += dy;
            }
        }
    }

    // ---- several things at once -------------------------------------------

    /// The lines any part of which lies inside a box, whichever way round
    /// its corners are given.
    pub fn lines_in(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> Vec<String> {
        let (left, right) = (x1.min(x2), x1.max(x2));
        let (top, bottom) = (y1.min(y2), y1.max(y2));
        self.lines
            .iter()
            .filter(|l| crosses_box((l.x1, l.y1, l.x2, l.y2), (left, top, right, bottom)))
            .map(|l| l.id.clone())
            .collect()
    }

    /// These lines and everything hanging off them, each once.
    fn carried(&self, lines: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for id in lines {
            for one in std::iter::once(id.clone()).chain(self.descendants(id)) {
                if !out.contains(&one) {
                    out.push(one);
                }
            }
        }
        out
    }

    /// Before a group is moved, let go of whatever holds part of it and is
    /// not coming too. What is held within the group stays held.
    pub fn loosen_group(&mut self, lines: &[String], labels: &[String]) {
        let moving = self.carried(lines);
        for id in lines {
            let outside = self
                .line(id)
                .and_then(|l| l.joint.as_ref())
                .is_some_and(|j| !moving.contains(&j.host));
            if outside {
                self.free_line(id);
            }
        }
        for id in labels {
            let outside = self
                .label(id)
                .and_then(|l| l.rest.as_ref())
                .is_some_and(|r| !moving.contains(&r.host));
            if outside {
                self.free_label(id);
            }
        }
    }

    /// Move a group: its lines with all they carry, and those of its words
    /// that sit on no line. A word on a line goes where its line goes.
    pub fn shift_group(&mut self, lines: &[String], labels: &[String], dx: f64, dy: f64) {
        for id in self.carried(lines) {
            if let Some(line) = self.line_mut(&id) {
                line.x1 += dx;
                line.y1 += dy;
                line.x2 += dx;
                line.y2 += dy;
            }
        }
        for id in labels {
            if let Some(label) = self.label_mut(id).filter(|l| l.rest.is_none()) {
                label.x += dx;
                label.y += dy;
            }
        }
    }

    /// After a line has been dragged, hold it to whatever it came to rest
    /// against — or let it go if it came to rest against nothing.
    ///
    /// Returns where the joint was made.
    pub fn settle_line(&mut self, id: &str, tol: f64) -> Option<(f64, f64)> {
        let line = self.line(id).cloned()?;
        let mut best: Option<(String, f64, f64, f64)> = None;
        for host in &self.lines {
            // Never hold a line to itself or to anything it already holds.
            if self.would_cycle(id, &host.id) {
                continue;
            }
            let (s, t, d) = closest_params(
                (line.x1, line.y1, line.x2, line.y2),
                (host.x1, host.y1, host.x2, host.y2),
            );
            if d <= tol && best.as_ref().is_none_or(|(_, _, _, bd)| d < *bd) {
                best = Some((host.id.clone(), s, t, d));
            }
        }

        match best {
            Some((host_id, s, t, _)) => {
                let host = self.line(&host_id).expect("just found").clone();
                let (hx, hy) = point_at(&host, t);
                let (cx, cy) = point_at(&line, s);
                self.shift_line(id, hx - cx, hy - cy);
                if let Some(line) = self.line_mut(id) {
                    line.joint = Some(Joint { host: host_id, t, s });
                }
                Some((hx, hy))
            }
            None => {
                if let Some(line) = self.line_mut(id) {
                    line.joint = None;
                }
                None
            }
        }
    }

    /// After a word has been dragged, sit it on the nearest line, or leave it
    /// loose if there is none near.
    pub fn settle_label(&mut self, id: &str, tol: f64) -> bool {
        let Some((x, y)) = self.label(id).map(|l| (l.x, l.y)) else { return false };
        let mut best: Option<(String, f64, f64)> = None;
        for host in &self.lines {
            let (t, d) = nearest_param(host, x, y);
            if d <= tol && best.as_ref().is_none_or(|(_, _, bd)| d < *bd) {
                best = Some((host.id.clone(), t, d));
            }
        }
        let found = best.is_some();
        if let Some(label) = self.label_mut(id) {
            label.rest = best.map(|(host, t, _)| Rest { host, t });
        }
        found
    }

    /// Where a word is drawn: the middle of its baseline, and the angle to
    /// write it at. A word on a steep line stays upright, since nothing is
    /// read sideways.
    pub fn anchor_of(&self, label: &Label) -> (f64, f64, f64) {
        let Some(rest) = &label.rest else { return (label.x, label.y, 0.0) };
        let Some(host) = self.line(&rest.host) else { return (label.x, label.y, 0.0) };
        let (x, y) = point_at(host, rest.t);
        let mut angle = (host.y2 - host.y1).atan2(host.x2 - host.x1);
        // Read it left to right whichever way the line was drawn.
        if angle.abs() > std::f64::consts::FRAC_PI_2 {
            angle -= std::f64::consts::PI * angle.signum();
        }
        if angle.abs() > UPRIGHT_ABOVE {
            angle = 0.0;
        }
        (x, y, angle)
    }

    /// Hold a word to a line directly, as when it is dropped onto one.
    pub fn set_rest(&mut self, id: &str, host: &str, t: f64) {
        if self.line(host).is_none() {
            return;
        }
        if let Some(label) = self.label_mut(id) {
            label.rest = Some(Rest { host: host.to_string(), t });
        }
    }

    /// Let a stroke go, leaving it exactly where it is. What it holds stays
    /// held by it: only its own tie to a host is cut.
    pub fn free_line(&mut self, id: &str) -> bool {
        match self.line_mut(id) {
            Some(line) => line.joint.take().is_some(),
            None => false,
        }
    }

    /// Is this held by anything? Asked to decide whether letting go is offered.
    pub fn is_held(&self, id: &str) -> bool {
        self.line(id).is_some_and(|l| l.joint.is_some())
            || self.label(id).is_some_and(|l| l.rest.is_some())
    }

    /// Let a word go, leaving it where it was drawn.
    pub fn free_label(&mut self, id: &str) {
        let Some(label) = self.label(id) else { return };
        let (x, y, _) = self.anchor_of(label);
        if let Some(label) = self.label_mut(id) {
            label.x = x;
            label.y = y;
            label.rest = None;
        }
    }

    // ---- cleaning up --------------------------------------------------------

    /// Tidy the drawing without changing what it says: lines that were meant
    /// level or upright are made so, a line carrying words is made as long as
    /// its words want and they are spaced evenly along it, and the empty
    /// bands between one clause and the next are closed to a common gap.
    /// Nothing is detached and nothing changes places. `sizes` is how wide
    /// and tall each label is drawn, by its id.
    pub fn clean_up(&mut self, sizes: &std::collections::HashMap<String, (f64, f64)>) {
        self.reconcile();
        // What was left touching without being held is held now, so that it
        // is moved with what it touches and not taken for something in the way.
        let loose: Vec<String> = self.lines.iter().filter(|l| l.joint.is_none()).map(|l| l.id.clone()).collect();
        for id in loose {
            self.settle_line(&id, TOUCHING);
        }
        let loose: Vec<String> = self.labels.iter().filter(|l| l.rest.is_none()).map(|l| l.id.clone()).collect();
        for id in loose {
            self.settle_label(&id, TOUCHING);
        }
        self.straighten();
        self.reconcile();
        // What a line holds is set in order before the line is: a host comes
        // before its children in the settled order, so that order backwards.
        for id in self.settled_order().into_iter().rev() {
            if self.space_along(&id, sizes) {
                self.reconcile();
            }
        }
        self.part(sizes);
        self.close_bands(sizes);
        self.reconcile();
    }

    /// The line a line is held by, and that one's, and so on up: itself first.
    fn chain(&self, id: &str) -> Vec<String> {
        let mut chain = vec![id.to_string()];
        let mut at = id.to_string();
        while let Some(host) = self.line(&at).and_then(|l| l.joint.as_ref()).map(|j| j.host.clone()) {
            if chain.contains(&host) || self.line(&host).is_none() {
                break;
            }
            chain.push(host.clone());
            at = host;
        }
        chain
    }

    /// Everything drawn, as what could run into something else: each line,
    /// a little short of its ends, where it may fairly touch another; and
    /// each word, as the box it is written in. With each, the line it
    /// belongs to -- a word belonging to the line it rests on.
    fn drawn(&self, sizes: &std::collections::HashMap<String, (f64, f64)>) -> Vec<(Drawn, Option<String>, String)> {
        let mut all = Vec::new();
        for line in &self.lines {
            let (dx, dy) = (line.x2 - line.x1, line.y2 - line.y1);
            let len = dx.hypot(dy);
            if len < 1.0 {
                continue;
            }
            let off = SHY.min(len / 3.0) / len;
            all.push((
                Drawn::Stroke(line.x1 + dx * off, line.y1 + dy * off, line.x2 - dx * off, line.y2 - dy * off),
                Some(line.id.clone()),
                line.id.clone(),
            ));
        }
        for label in &self.labels {
            let (left, top, right, bottom) = self.label_box(label, sizes);
            // Its foot is on its line, and is let touch what hangs from it.
            let bottom = (bottom - 4.0).max(top + 1.0);
            let host = label.rest.as_ref().map(|r| r.host.clone()).filter(|h| self.line(h).is_some());
            all.push((Drawn::Word(left, top, right, bottom), host, label.id.clone()));
        }
        all
    }

    /// The room there must be between two lines. Two held to the same line
    /// at the same place are meant to meet there, and need only not lie
    /// along one another; any other two are to stand clear.
    fn clear_between(&self, a: &Option<String>, b: &Option<String>) -> f64 {
        let held = |id: &Option<String>| {
            let line = self.line(id.as_deref()?)?;
            let joint = line.joint.as_ref()?;
            Some((joint.host.clone(), point_at(self.line(&joint.host)?, joint.t)))
        };
        match (held(a), held(b)) {
            (Some((ha, pa)), Some((hb, pb))) if ha == hb && (pa.0 - pb.0).hypot(pa.1 - pb.1) < AT_END => 0.9,
            _ => LINE_CLEAR,
        }
    }

    /// The first two things that are drawn over one another and that can be
    /// parted: the lines they belong to, neither of which holds the other.
    fn clash(&self, sizes: &std::collections::HashMap<String, (f64, f64)>) -> Option<(Option<String>, Option<String>, String, String)> {
        let all = self.drawn(sizes);
        for (n, (a, of_a, name_a)) in all.iter().enumerate() {
            for (b, of_b, name_b) in &all[n + 1..] {
                if !a.over(b, self.clear_between(of_a, of_b)) {
                    continue;
                }
                match (of_a, of_b) {
                    (Some(x), Some(y)) => {
                        // A line and what it holds meet where they are held,
                        // and a word is on its own line: neither is a clash,
                        // and neither could be parted by moving one along.
                        if x == y || self.chain(x).contains(y) || self.chain(y).contains(x) {
                            continue;
                        }
                    }
                    (None, None) if matches!((a, b), (Drawn::Stroke(..), Drawn::Stroke(..))) => continue,
                    _ => {}
                }
                return Some((of_a.clone(), of_b.clone(), name_a.clone(), name_b.clone()));
            }
        }
        None
    }

    /// How many things are still drawn over one another.
    #[cfg(test)]
    fn clashes(&self, sizes: &std::collections::HashMap<String, (f64, f64)>) -> usize {
        let all = self.drawn(sizes);
        let mut count = 0;
        for (n, (a, of_a, _)) in all.iter().enumerate() {
            for (b, of_b, _) in &all[n + 1..] {
                let kin = match (of_a, of_b) {
                    (Some(x), Some(y)) => x == y || self.chain(x).contains(y) || self.chain(y).contains(x),
                    _ => false,
                };
                if !kin && a.over(b, self.clear_between(of_a, of_b)) {
                    count += 1;
                }
            }
        }
        count
    }

    /// Move apart whatever is drawn over something else, until nothing is.
    /// Two things that clash hang, somewhere above them, from the same line
    /// at two places: room is let into that line between the two, a little
    /// at a time, and everything further along it moves with the room. Two
    /// that hang from nothing in common are parted by moving the lower down.
    fn part(&mut self, sizes: &std::collections::HashMap<String, (f64, f64)>) {
        for _ in 0..PARTINGS {
            let Some((of_a, of_b, name_a, name_b)) = self.clash(sizes) else { return };
            let (chain_a, chain_b) = (
                of_a.as_deref().map(|id| self.chain(id)).unwrap_or_default(),
                of_b.as_deref().map(|id| self.chain(id)).unwrap_or_default(),
            );
            let shared = chain_a.iter().find(|id| chain_b.contains(id)).cloned();
            match shared {
                Some(host) => {
                    let under = |chain: &[String]| chain[chain.iter().position(|id| *id == host).unwrap_or(0).saturating_sub(1)].clone();
                    let (a, b) = (under(&chain_a), under(&chain_b));
                    self.let_room_in(&host, &a, &b);
                }
                None => {
                    // The lower of the two, by where its top is, goes down.
                    let top = |d: &Diagram, chain: &[String], name: &str| -> f64 {
                        match chain.last() {
                            Some(root) => {
                                let mut ids = d.descendants(root);
                                ids.push(root.clone());
                                ids.iter().filter_map(|id| d.line(id)).map(|l| l.y1.min(l.y2)).fold(f64::INFINITY, f64::min)
                            }
                            None => d.label(name).map_or(0.0, |l| l.y),
                        }
                    };
                    let (ta, tb) = (top(self, &chain_a, &name_a), top(self, &chain_b, &name_b));
                    // A word on no line gives way to anything on one.
                    let second = match (chain_a.is_empty(), chain_b.is_empty()) {
                        (true, false) => false,
                        (false, true) => true,
                        _ => tb >= ta,
                    };
                    let (chain, name) = if second { (&chain_b, &name_b) } else { (&chain_a, &name_a) };
                    match chain.last() {
                        Some(root) => self.shift_line(&root.clone(), 0.0, ROOM),
                        None => {
                            if let Some(label) = self.label_mut(name) {
                                label.y += ROOM;
                            }
                        }
                    }
                }
            }
            self.reconcile();
        }
    }

    /// Lengthen `host` between the places where `a` and `b` are held to it,
    /// so that the further of the two, and all that is further still, moves
    /// along. Held at the same place, the slighter of the two stays.
    fn let_room_in(&mut self, host: &str, a: &str, b: &str) {
        let Some(line) = self.line(host).cloned() else { return };
        let len = (line.x2 - line.x1).hypot(line.y2 - line.y1);
        if len == 0.0 {
            return;
        }
        let at = |d: &Diagram, id: &str| d.line(id).and_then(|l| l.joint.as_ref()).map_or(0.0, |j| j.t * len);
        let (pa, pb) = (at(self, a), at(self, b));
        let weight = |d: &Diagram, id: &str| {
            let under = d.descendants(id);
            under.len() + d.labels.iter().filter(|l| l.rest.as_ref().is_some_and(|r| r.host == id || under.contains(&r.host))).count()
        };
        let b_goes = if (pa - pb).abs() < AT_END { weight(self, b) >= weight(self, a) } else { pb > pa };
        let (stays, goes) = if b_goes { (a, b) } else { (b, a) };
        let split = (at(self, stays) + at(self, goes)) / 2.0;
        let (stays, goes) = (stays.to_string(), goes.to_string());
        let longer = len + ROOM;
        let moved = |d: f64, is_it: bool| (if is_it || d > split + 0.001 { d + ROOM } else { d }) / longer;
        for other in &mut self.lines {
            let is_it = other.id == goes;
            // The one that stays, stays, however little before the other it is.
            let d = if other.id == stays { f64::NEG_INFINITY } else { 0.0 };
            if let Some(joint) = other.joint.as_mut().filter(|j| j.host == host) {
                joint.t = if d.is_infinite() { joint.t * len / longer } else { moved(joint.t * len, is_it) };
            }
        }
        for label in &mut self.labels {
            if let Some(rest) = label.rest.as_mut().filter(|r| r.host == host) {
                rest.t = moved(rest.t * len, false);
            }
        }
        if let Some(own) = self.line_mut(host) {
            if let Some(joint) = own.joint.as_mut() {
                joint.s = moved(joint.s * len, false);
            }
            let (ux, uy) = ((own.x2 - own.x1) / len, (own.y2 - own.y1) / len);
            own.x2 = own.x1 + ux * longer;
            own.y2 = own.y1 + uy * longer;
        }
    }

    /// Make level what is nearly level, and upright what is nearly upright,
    /// each turned about the point it is held by.
    fn straighten(&mut self) {
        for line in &mut self.lines {
            let (dx, dy) = (line.x2 - line.x1, line.y2 - line.y1);
            let len = dx.hypot(dy);
            if len == 0.0 {
                continue;
            }
            let level = dy.abs() <= len * NEARLY && dy != 0.0;
            let upright = dx.abs() <= len * NEARLY && dx != 0.0;
            if !level && !upright {
                continue;
            }
            let s = line.joint.as_ref().map_or(0.0, |j| j.s);
            let (px, py) = (line.x1 + dx * s, line.y1 + dy * s);
            if level {
                let run = len * dx.signum();
                (line.x1, line.y1, line.x2, line.y2) = (px - run * s, py, px + run * (1.0 - s), py);
            } else {
                let run = len * dy.signum();
                (line.x1, line.y1, line.x2, line.y2) = (px, py - run * s, px, py + run * (1.0 - s));
            }
        }
    }

    /// Space the words on one line evenly, with room between them for the
    /// strokes that stand there, and make the line the length that comes to.
    /// What hangs from under a word stays under the same part of it. Says
    /// whether anything was moved.
    fn space_along(&mut self, id: &str, sizes: &std::collections::HashMap<String, (f64, f64)>) -> bool {
        let Some(line) = self.line(id).cloned() else { return false };
        let len = (line.x2 - line.x1).hypot(line.y2 - line.y1);
        if len == 0.0 {
            return false;
        }
        let angle = (line.y2 - line.y1).atan2(line.x2 - line.x1);
        // A word on a steep line is written upright, and so takes of the
        // line only its height.
        let lean = angle.abs().min(std::f64::consts::PI - angle.abs());
        let mut words: Vec<(f64, f64, String)> = self
            .labels
            .iter()
            .filter_map(|l| {
                let rest = l.rest.as_ref().filter(|r| r.host == id)?;
                let (w, h) = sizes.get(&l.id).copied().unwrap_or((40.0, 18.0));
                Some((rest.t * len, if lean > UPRIGHT_ABOVE { h } else { w }, l.id.clone()))
            })
            .collect();
        if words.is_empty() {
            return false;
        }
        words.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Everything else that touches the line: what it holds, and the
        // point it is itself held by.
        let mut points: Vec<f64> = self
            .lines
            .iter()
            .filter_map(|l| l.joint.as_ref().filter(|j| j.host == id).map(|j| j.t * len))
            .collect();
        if let Some(joint) = &line.joint {
            points.push(joint.s * len);
        }

        // Where each stretch of the line goes: pairs of where a point was
        // and where it is to be. A word keeps its width; the room between
        // two words is a gap, and a gap more for each stroke standing in it.
        let mut map: Vec<(f64, f64)> = vec![(0.0, 0.0)];
        let (mut was, mut to) = (0.0_f64, 0.0_f64);
        let between = |from: f64, until: f64| points.iter().filter(|p| **p > from + AT_END && **p < until - AT_END).count();
        // Each word's own place is kept by name: two that were written one
        // over the other are in the same place on the old line, and are not
        // to be on the new.
        let mut middles: Vec<(String, f64)> = Vec::new();
        for (n, (middle, wide, name)) in words.iter().enumerate() {
            let starts = (middle - wide / 2.0).max(was);
            let ends = (middle + wide / 2.0).max(starts);
            let standing = between(was, starts) as f64;
            to += if n == 0 { WORD_PAD + standing * WORD_GAP } else { WORD_GAP * (1.0 + standing) };
            map.push((starts, to));
            middles.push((name.clone(), to + wide / 2.0));
            to += wide;
            map.push((ends, to));
            was = ends;
        }
        let after = between(was, len + 2.0 * AT_END) as f64;
        to += WORD_PAD + after * WORD_GAP;
        let new_len = to;
        map.push((len.max(was), new_len));

        let place = |d: f64| -> f64 {
            if d <= AT_END {
                return 0.0;
            }
            if d >= len - AT_END {
                return 1.0;
            }
            let at = map.windows(2).find(|w| d <= w[1].0).map_or(new_len, |w| {
                let span = w[1].0 - w[0].0;
                if span <= 0.0 { w[1].1 } else { w[0].1 + (d - w[0].0) / span * (w[1].1 - w[0].1) }
            });
            (at / new_len).clamp(0.0, 1.0)
        };

        let mut moved = (new_len - len).abs() > 0.01;
        for label in &mut self.labels {
            let Some(at) = middles.iter().find(|(name, _)| *name == label.id).map(|(_, at)| *at) else { continue };
            if let Some(rest) = label.rest.as_mut() {
                let t = at / new_len;
                moved |= (t - rest.t).abs() > 1e-6;
                rest.t = t;
            }
        }
        for other in &mut self.lines {
            if let Some(joint) = other.joint.as_mut().filter(|j| j.host == id) {
                joint.t = place(joint.t * len);
            }
        }
        if let Some(own) = self.line_mut(id) {
            if let Some(joint) = own.joint.as_mut() {
                joint.s = place(joint.s * len);
            }
            let (ux, uy) = ((own.x2 - own.x1) / len, (own.y2 - own.y1) / len);
            own.x2 = own.x1 + ux * new_len;
            own.y2 = own.y1 + uy * new_len;
        }
        moved
    }

    /// The box a label is drawn in: left, top, right, bottom.
    fn label_box(&self, label: &Label, sizes: &std::collections::HashMap<String, (f64, f64)>) -> (f64, f64, f64, f64) {
        let (w, h) = sizes.get(&label.id).copied().unwrap_or((40.0, 18.0));
        let (x, y, angle) = self.anchor_of(label);
        let (sin, cos) = (angle.sin().abs(), angle.cos().abs());
        let across = w / 2.0 * cos + h * sin;
        (x - across, y - h * cos - w / 2.0 * sin, x + across, y + w / 2.0 * sin + 2.0)
    }

    /// Close up the empty bands that run right across the drawing, so that
    /// one clause follows another at a common distance. Only the uprights
    /// that cross such a band are shortened; everything else moves whole.
    fn close_bands(&mut self, sizes: &std::collections::HashMap<String, (f64, f64)>) {
        let upright = |l: &Line| (l.x2 - l.x1).abs() < 0.5;
        let mut taken: Vec<(f64, f64)> = self
            .lines
            .iter()
            .filter(|l| !upright(l))
            .map(|l| (l.y1.min(l.y2), l.y1.max(l.y2)))
            .chain(self.labels.iter().map(|l| {
                let (_, top, _, bottom) = self.label_box(l, sizes);
                (top, bottom)
            }))
            .collect();
        taken.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The bands with nothing in them, and how much each is to lose.
        let mut bands: Vec<(f64, f64)> = Vec::new();
        let mut floor = f64::NEG_INFINITY;
        for (top, bottom) in taken {
            if floor.is_finite() && top - floor > BAND {
                bands.push((floor, top));
            }
            floor = floor.max(bottom);
        }
        if bands.is_empty() {
            return;
        }
        let moved = |y: f64| -> f64 {
            let mut lost = 0.0;
            for (top, bottom) in &bands {
                let tall = bottom - top;
                if y >= *bottom {
                    lost += tall - BAND;
                } else if y > *top {
                    lost += (y - top) * (1.0 - BAND / tall);
                }
            }
            y - lost
        };

        // Where everything touches, before anything moves.
        let held: Vec<(String, f64, f64)> = self
            .lines
            .iter()
            .filter_map(|l| {
                let joint = l.joint.as_ref()?;
                let (x, y) = point_at(self.line(&joint.host)?, joint.t);
                Some((l.id.clone(), x, y))
            })
            .collect();
        let resting: Vec<(String, f64, f64)> = self
            .labels
            .iter()
            .filter(|l| l.rest.is_some())
            .map(|l| {
                let (x, y, _) = self.anchor_of(l);
                (l.id.clone(), x, y)
            })
            .collect();

        for line in &mut self.lines {
            line.y1 = moved(line.y1);
            line.y2 = moved(line.y2);
        }
        for label in &mut self.labels {
            label.y = moved(label.y);
        }
        for (id, x, y) in held {
            let y = moved(y);
            let Some(line) = self.line(&id) else { continue };
            let Some(host) = line.joint.as_ref().and_then(|j| self.line(&j.host)) else { continue };
            let (t, s) = (nearest_param(host, x, y).0, nearest_param(line, x, y).0);
            if let Some(joint) = self.line_mut(&id).and_then(|l| l.joint.as_mut()) {
                (joint.t, joint.s) = (t, s);
            }
        }
        for (id, x, y) in resting {
            let y = moved(y);
            let Some(host) = self.label(&id).and_then(|l| l.rest.as_ref()).and_then(|r| self.line(&r.host)) else {
                continue;
            };
            let t = nearest_param(host, x, y).0;
            if let Some(rest) = self.label_mut(&id).and_then(|l| l.rest.as_mut()) {
                rest.t = t;
            }
        }
    }

    /// The dots where things are held together.
    pub fn joints(&self) -> Vec<(f64, f64)> {
        self.lines
            .iter()
            .filter_map(|line| {
                let joint = line.joint.as_ref()?;
                let host = self.line(&joint.host)?;
                Some(point_at(host, joint.t))
            })
            .collect()
    }

    fn implied_next(&self) -> u32 {
        let ids = self
            .labels
            .iter()
            .map(|l| l.id.as_str())
            .chain(self.lines.iter().map(|l| l.id.as_str()));
        ids.filter_map(|id| id.strip_prefix('e')?.parse::<u32>().ok())
            .max()
            .map_or(1, |n| n + 1)
    }

    fn tidy(&mut self) {
        let implied = self.implied_next();
        self.next_id = self.next_id.filter(|&n| n > implied);
    }

    /// An id never used before in this diagram, so a line and the label on it
    /// can always be told apart.
    fn fresh_id(&mut self) -> String {
        let mut n = self.next_id.unwrap_or(0).max(self.implied_next());
        loop {
            let id = format!("e{n}");
            n += 1;
            if self.label(&id).is_none() && self.line(&id).is_none() {
                self.next_id = Some(n);
                return id;
            }
        }
    }
}

/// The result of re-reading the sheet a diagram came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sync {
    /// Words whose text or gloss the sheet has changed.
    pub updated: usize,
    /// Words the sheet has gained.
    pub added: usize,
    /// Words the sheet no longer has, which were never placed.
    pub removed: usize,
    /// Words the sheet no longer has, but which are on the canvas.
    pub orphaned: usize,
    /// Words already placed whose spelling on the canvas was corrected.
    pub relabelled: usize,
}

impl Sync {
    pub fn is_nothing(&self) -> bool {
        *self == Sync::default()
    }

    /// How it reads in a message.
    pub fn summary(&self) -> String {
        if self.is_nothing() {
            return "Already up to date with the sheet".to_string();
        }
        let mut parts = Vec::new();
        let plural = |n: usize| if n == 1 { "word" } else { "words" };
        if self.added > 0 {
            parts.push(format!("{} new {}", self.added, plural(self.added)));
        }
        if self.updated > 0 {
            parts.push(format!("{} changed", self.updated));
        }
        if self.removed > 0 {
            parts.push(format!("{} dropped", self.removed));
        }
        if self.orphaned > 0 {
            parts.push(format!(
                "{} no longer in the sheet but still drawn",
                self.orphaned
            ));
        }
        parts.join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    First,
    Second,
}

/// Beyond this angle a word is written upright rather than along its line:
/// nothing is read sideways, so a word on the subject divider stays level.
const UPRIGHT_ABOVE: f64 = 1.22; // ~70 degrees

/// How tall a word is written, in the diagram's own units. It is a measure
/// of the drawing and not of the screen: were it left to the screen, the
/// same diagram would have larger words on one machine than on another, and
/// words that had room where it was drawn would crowd where it was opened.
pub const WORD_SIZE: f64 = 15.0;

/// How near two things left loose must be to be counted as touching, and so
/// held together when the drawing is cleaned up.
const TOUCHING: f64 = 4.0;
/// How far short of its ends a line is taken to be, when asking whether it
/// runs into another: lines may fairly meet at their ends.
const SHY: f64 = 2.5;
/// How much room is let in at a time between two things that clash.
const ROOM: f64 = 4.0;
/// How many times room may be let in before the drawing is left as it is.
const PARTINGS: usize = 4000;

/// Something drawn, as what could run into something else.
enum Drawn {
    /// A line, end to end.
    Stroke(f64, f64, f64, f64),
    /// A word's box: left, top, right, bottom.
    Word(f64, f64, f64, f64),
}

impl Drawn {
    /// Is this drawn over that?
    /// `clear` is the room two lines must have between them; words keep
    /// room of their own.
    fn over(&self, other: &Drawn, clear: f64) -> bool {
        match (self, other) {
            (Drawn::Stroke(a, b, c, d), Drawn::Stroke(e, f, g, h)) => closest_params((*a, *b, *c, *d), (*e, *f, *g, *h)).2 < clear,
            (Drawn::Word(l, t, r, b), Drawn::Word(l2, t2, r2, b2)) => {
                l - WORD_CLEAR < *r2 && l2 - WORD_CLEAR < *r && t - 2.0 < *b2 && t2 - 2.0 < *b
            }
            (Drawn::Stroke(x1, y1, x2, y2), Drawn::Word(l, t, r, b)) | (Drawn::Word(l, t, r, b), Drawn::Stroke(x1, y1, x2, y2)) => {
                let (l, t, r, b) = (&(l - 2.0), &(t - 1.0), &(r + 2.0), b);
                let inside = |x: f64, y: f64| x > *l && x < *r && y > *t && y < *b;
                inside(*x1, *y1)
                    || inside(*x2, *y2)
                    || [(*l, *t, *r, *t), (*r, *t, *r, *b), (*r, *b, *l, *b), (*l, *b, *l, *t)]
                        .into_iter()
                        .any(|edge| closest_params((*x1, *y1, *x2, *y2), edge).2 < 0.01)
            }
        }
    }
}

/// The least room between two lines that are not meant to meet.
const LINE_CLEAR: f64 = 8.0;
/// The least room between one word and the next beside it.
const WORD_CLEAR: f64 = 4.0;

/// How far off true a line may be and still have been meant level or
/// upright: about six degrees, as the sine of it.
const NEARLY: f64 = 0.105;
/// The room between two words on a line, and again for each stroke standing
/// between them.
const WORD_GAP: f64 = 18.0;
/// The room at either end of a line, before its first word and after its last.
const WORD_PAD: f64 = 10.0;
/// How near the end of a line a thing must be to be counted as at the end.
const AT_END: f64 = 3.0;
/// The most empty room left between one part of a drawing and the next below.
const BAND: f64 = 30.0;

/// Does any part of a segment lie inside a box given as left, top, right,
/// bottom? The segment is cut down to the box a side at a time; if nothing
/// of it is left, it does not.
pub fn crosses_box(seg: (f64, f64, f64, f64), bounds: (f64, f64, f64, f64)) -> bool {
    let (x1, y1, x2, y2) = seg;
    let (left, top, right, bottom) = bounds;
    let (dx, dy) = (x2 - x1, y2 - y1);
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-dx, x1 - left), (dx, right - x1), (-dy, y1 - top), (dy, bottom - y1)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else if p < 0.0 {
            from = from.max(q / p);
        } else {
            to = to.min(q / p);
        }
    }
    from <= to
}

/// Where an end goes when it may only move one way from where it stood:
/// across if the pointer has gone further across, otherwise up or down. The
/// other measure stays exactly what it was.
pub fn along_one_axis(from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
    if (to.0 - from.0).abs() >= (to.1 - from.1).abs() {
        (to.0, from.1)
    } else {
        (from.0, to.1)
    }
}

/// A point along a line, by parameter.
pub fn point_at(line: &Line, t: f64) -> (f64, f64) {
    (
        line.x1 + (line.x2 - line.x1) * t,
        line.y1 + (line.y2 - line.y1) * t,
    )
}

/// Where along a line a point comes closest to it, and how far away it is.
pub fn nearest_param(line: &Line, px: f64, py: f64) -> (f64, f64) {
    let dx = line.x2 - line.x1;
    let dy = line.y2 - line.y1;
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return (0.0, (px - line.x1).hypot(py - line.y1));
    }
    let t = (((px - line.x1) * dx + (py - line.y1) * dy) / len2).clamp(0.0, 1.0);
    let (x, y) = (line.x1 + t * dx, line.y1 + t * dy);
    (t, (px - x).hypot(py - y))
}

/// Where two segments come closest, as a parameter along each and the distance
/// between those points. This is what lets a divider be held by its middle
/// while a slant is held by its head — the touching point is found, not assumed
/// to be an end.
pub fn closest_params(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> (f64, f64, f64) {
    const EPS: f64 = 1e-9;
    let (ax1, ay1, ax2, ay2) = a;
    let (bx1, by1, bx2, by2) = b;
    let (d1x, d1y) = (ax2 - ax1, ay2 - ay1);
    let (d2x, d2y) = (bx2 - bx1, by2 - by1);
    let (rx, ry) = (ax1 - bx1, ay1 - by1);
    let aa = d1x * d1x + d1y * d1y;
    let e = d2x * d2x + d2y * d2y;
    let f = d2x * rx + d2y * ry;

    let (s, t) = if aa <= EPS && e <= EPS {
        (0.0, 0.0)
    } else if aa <= EPS {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1x * rx + d1y * ry;
        if e <= EPS {
            ((-c / aa).clamp(0.0, 1.0), 0.0)
        } else {
            let b_ = d1x * d2x + d1y * d2y;
            let denom = aa * e - b_ * b_;
            let mut s = if denom.abs() > EPS {
                ((b_ * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b_ * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / aa).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b_ - c) / aa).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    let (px, py) = (ax1 + d1x * s, ay1 + d1y * s);
    let (qx, qy) = (bx1 + d2x * t, by1 + d2y * t);
    (s, t, (px - qx).hypot(py - qy))
}

/// How far a point lies from a line segment. Used for picking a line out from
/// under the pointer, so it has to be the true distance and not the distance to
/// the infinite line through it.
pub fn distance_to_segment(px: f64, py: f64, x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let len2 = dx * dx + dy * dy;
    if len2 == 0.0 {
        return (px - x1).hypot(py - y1);
    }
    let t = (((px - x1) * dx + (py - y1) * dy) / len2).clamp(0.0, 1.0);
    (px - (x1 + t * dx)).hypot(py - (y1 + t * dy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interlinear::Language;

    fn sheet() -> Interlinear {
        let mut s = Interlinear::new("John 1:1", Language::Greek);
        s.append_text("alpha beta gamma");
        s.word_mut("w1").unwrap().set_field("gloss", "first");
        s
    }

    #[test]
    fn a_diagram_starts_with_every_word_in_the_bank() {
        let d = Diagram::from_interlinear(&sheet(), Some("john_1_1.toml".into()));
        assert_eq!(d.reference, "John 1:1");
        assert_eq!(d.source.as_deref(), Some("john_1_1.toml"));
        let bank: Vec<&str> = d.bank().iter().map(|w| w.text.as_str()).collect();
        assert_eq!(bank, ["alpha", "beta", "gamma"]);
        assert_eq!(d.words[0].gloss.as_deref(), Some("first"), "the gloss comes too");
        assert!(d.labels.is_empty());
    }

    #[test]
    fn placing_a_word_takes_it_out_of_the_bank_and_putting_it_back_restores_order() {
        let mut d = Diagram::from_interlinear(&sheet(), None);
        let id = d.place("w2", 100.0, 50.0).expect("w2 is in the bank");
        let bank: Vec<&str> = d.bank().iter().map(|w| w.text.as_str()).collect();
        assert_eq!(bank, ["alpha", "gamma"]);
        assert_eq!(d.label(&id).unwrap().word.as_deref(), Some("w2"));

        d.remove_label(&id);
        let bank: Vec<&str> = d.bank().iter().map(|w| w.text.as_str()).collect();
        assert_eq!(bank, ["alpha", "beta", "gamma"], "back in its own place");
    }

    #[test]
    fn a_word_is_only_placed_once() {
        let mut d = Diagram::from_interlinear(&sheet(), None);
        let first = d.place("w1", 10.0, 10.0).unwrap();
        let again = d.place("w1", 90.0, 90.0).unwrap();
        assert_eq!(first, again, "the same label, not a second copy");
        assert_eq!(d.labels.len(), 1);
        assert_eq!(d.label(&first).unwrap().x, 10.0, "and it did not move");
    }

    #[test]
    fn a_word_that_is_not_in_the_bank_cannot_be_placed() {
        let mut d = Diagram::from_interlinear(&sheet(), None);
        assert!(d.place("w9", 0.0, 0.0).is_none());
        assert!(d.labels.is_empty());
    }

    #[test]
    fn free_labels_sit_alongside_words() {
        let mut d = Diagram::new("John 1:1");
        let id = d.add_free_label("(understood)", 20.0, 30.0);
        assert_eq!(d.label(&id).unwrap().word, None);
        assert!(d.bank().is_empty());
    }

    #[test]
    fn a_preset_lands_where_it_is_dropped() {
        let mut d = Diagram::new("John 1:1");
        let id = d.add_line(Preset::Base, 200.0, 100.0);
        let line = d.line(&id).unwrap();
        assert_eq!((line.x1, line.y1), (110.0, 100.0));
        assert_eq!((line.x2, line.y2), (290.0, 100.0));
        assert_eq!(line.stroke, Stroke::Solid);

        let id = d.add_line(Preset::DottedDrop, 50.0, 50.0);
        assert_eq!(d.line(&id).unwrap().stroke, Stroke::Dotted);
    }

    #[test]
    fn every_stroke_of_a_shape_touches_the_one_that_holds_it() {
        for preset in Preset::all() {
            let mut d = Diagram::new("John 1:1");
            let Some(first) = d.add_shape(preset, 300.0, 300.0) else {
                assert!(preset.mark().is_some(), "{preset:?} is neither strokes nor a sign");
                continue;
            };
            assert_eq!(d.lines.len(), preset.parts().len());
            for line in &d.lines {
                let Some(joint) = &line.joint else {
                    assert_eq!(line.id, first, "only the first stroke of {preset:?} is free");
                    continue;
                };
                let (hx, hy) = point_at(d.line(&joint.host).unwrap(), joint.t);
                let (cx, cy) = point_at(line, joint.s);
                assert!((hx - cx).abs() < 1e-9 && (hy - cy).abs() < 1e-9, "{preset:?} comes apart at {}", line.id);
            }
            // Moving the first stroke carries the whole shape.
            assert_eq!(d.descendants(&first).len(), d.lines.len() - 1, "{preset:?}");
            let before = d.clone();
            d.reconcile();
            assert_eq!(d, before, "{preset:?} is put down as its joints say");
        }
    }

    #[test]
    fn every_line_type_has_a_name_and_a_use() {
        let all = Preset::all();
        for (n, preset) in all.iter().enumerate() {
            assert!(!preset.label().is_empty() && !preset.hint().is_empty());
            assert!(!all[..n].contains(preset), "{preset:?} is offered twice");
        }
        // The same name may be used in two books, but not twice in one.
        for source in Source::all() {
            let names: Vec<&str> = all.iter().filter(|p| p.source() == source).map(|p| p.label()).collect();
            let mut once = names.clone();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), names.len(), "{}", source.title());
        }
    }

    #[test]
    fn a_box_takes_every_line_it_touches() {
        let mut d = Diagram::new("John 1:1");
        let base = d.add_line(Preset::Base, 200.0, 200.0); // (110,200)-(290,200)
        let far = d.add_line(Preset::Base, 200.0, 600.0);
        let slant = d.add_line(Preset::Slant, 400.0, 100.0); // (400,100)-(424,136)

        // Wholly inside, and dragged from the bottom right to the top left.
        assert_eq!(d.lines_in(300.0, 250.0, 100.0, 150.0), vec![base.clone()]);
        // Only passing through: neither end is in the box.
        assert_eq!(d.lines_in(180.0, 190.0, 220.0, 210.0), vec![base.clone()]);
        // A slant whose own box overlaps, but which does not itself cross.
        assert!(d.lines_in(415.0, 100.0, 424.0, 110.0).is_empty());
        assert_eq!(d.lines_in(405.0, 105.0, 415.0, 125.0), vec![slant.clone()]);
        assert_eq!(d.lines_in(0.0, 0.0, 1000.0, 1000.0), vec![base, far, slant]);
        assert!(d.lines_in(0.0, 0.0, 50.0, 50.0).is_empty());
    }

    #[test]
    fn a_group_moves_together_and_lets_go_only_of_what_stays_behind() {
        let (mut d, base, divider, slant) = clause();
        let word = d.add_free_label("x", 500.0, 500.0);
        let sitting = d.add_free_label("on", 0.0, 0.0);
        d.set_rest(&sitting, &base, 0.5);

        // The base and what it holds, and a loose word: nothing is let go,
        // and what is held is moved once and not twice.
        let before = d.clone();
        let lines = vec![base.clone(), divider.clone()];
        let labels = vec![word.clone(), sitting.clone()];
        d.loosen_group(&lines, &labels);
        assert_eq!(d, before);
        d.shift_group(&lines, &labels, 30.0, -10.0);
        for id in [&base, &divider, &slant] {
            let (was, now) = (before.line(id).unwrap(), d.line(id).unwrap());
            assert_eq!((now.x1 - was.x1, now.y1 - was.y1), (30.0, -10.0), "{id}");
            assert_eq!(now.joint, was.joint);
        }
        assert_eq!((d.label(&word).unwrap().x, d.label(&word).unwrap().y), (530.0, 490.0));
        assert!(d.label(&sitting).unwrap().rest.is_some(), "still on its line");
        let again = d.clone();
        d.reconcile();
        assert_eq!(d, again, "every joint still true");

        // The divider and the word on the base, without the base: both come
        // away from it, and the base stays where it is.
        let lines = vec![divider.clone()];
        let labels = vec![sitting.clone()];
        let (ax, ay, _) = d.anchor_of(d.label(&sitting).unwrap());
        d.loosen_group(&lines, &labels);
        d.shift_group(&lines, &labels, 0.0, 100.0);
        assert!(d.line(&divider).unwrap().joint.is_none());
        assert!(d.line(&slant).unwrap().joint.is_some());
        assert_eq!(d.line(&base).unwrap().y1, again.line(&base).unwrap().y1);
        let l = d.label(&sitting).unwrap();
        assert!(l.rest.is_none());
        assert_eq!((l.x, l.y), (ax, ay + 100.0));
    }

    #[test]
    fn the_complement_lean_slants_back_toward_the_subject() {
        // Its foot is to the right of its head, which is what distinguishes it
        // from an ordinary modifier slant.
        let (x1, y1, x2, y2) = Preset::Lean.offsets();
        assert!(x1 > x2, "foot right of head");
        assert!(y1 > y2, "foot below head");
        let (sx1, _, sx2, sy2) = Preset::Slant.offsets();
        assert!(sx2 > sx1 && sy2 > 0.0, "a modifier slant falls away instead");
    }

    #[test]
    fn lines_and_labels_never_share_an_id() {
        let mut d = Diagram::new("John 1:1");
        let a = d.add_free_label("x", 0.0, 0.0);
        let b = d.add_line(Preset::Base, 0.0, 0.0);
        let c = d.add_free_label("y", 0.0, 0.0);
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_ne!(a, c);
    }

    #[test]
    fn a_removed_id_is_not_handed_out_again() {
        let mut d = Diagram::new("John 1:1");
        let a = d.add_free_label("x", 0.0, 0.0);
        d.remove_label(&a);
        let b = d.add_free_label("y", 0.0, 0.0);
        assert_ne!(a, b, "ids are not recycled");

        // And the counter survives a save, since nothing on the canvas implies
        // it any more.
        let text = d.to_toml();
        let mut back = Diagram::parse(&text).expect("should parse");
        let c = back.add_free_label("z", 0.0, 0.0);
        assert_ne!(c, b);
        assert_ne!(c, a);
    }

    #[test]
    fn distance_is_to_the_segment_not_the_line_through_it() {
        // Straight out from the middle.
        assert!((distance_to_segment(50.0, 10.0, 0.0, 0.0, 100.0, 0.0) - 10.0).abs() < 1e-9);
        // Beyond the end: measured from the end, not from the projection.
        assert!((distance_to_segment(130.0, 0.0, 0.0, 0.0, 100.0, 0.0) - 30.0).abs() < 1e-9);
        // A segment of no length is just its point.
        assert!((distance_to_segment(3.0, 4.0, 0.0, 0.0, 0.0, 0.0) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn the_pointer_picks_the_nearest_line_and_then_its_end() {
        let mut d = Diagram::new("John 1:1");
        let base = d.add_line(Preset::Base, 100.0, 100.0); // (10,100)-(190,100)
        d.add_line(Preset::Base, 100.0, 300.0);

        assert_eq!(d.line_at(100.0, 104.0, 8.0).map(|l| l.id.clone()), Some(base.clone()));
        assert!(d.line_at(100.0, 200.0, 8.0).is_none(), "nothing within reach");

        let line = d.line(&base).unwrap().clone();
        assert_eq!(d.end_at(&line, 12.0, 100.0, 10.0), Some(End::First));
        assert_eq!(d.end_at(&line, 188.0, 100.0, 10.0), Some(End::Second));
        assert_eq!(d.end_at(&line, 100.0, 100.0, 10.0), None, "the middle is not an end");
    }

    /// A baseline with a divider across it and a slant hanging beneath.
    fn clause() -> (Diagram, String, String, String) {
        let mut d = Diagram::new("John 1:1");
        let base = d.add_line(Preset::Base, 200.0, 200.0); // (110,200)-(290,200)
        let divider = d.add_line(Preset::Divider, 180.0, 200.0);
        let slant = d.add_line(Preset::Slant, 140.0, 200.0);
        d.settle_line(&divider, 10.0);
        d.settle_line(&slant, 10.0);
        (d, base, divider, slant)
    }

    #[test]
    fn a_stroke_dropped_against_another_is_held_by_it() {
        let (d, base, divider, slant) = clause();
        assert_eq!(d.line(&divider).unwrap().joint.as_ref().unwrap().host, base);
        assert_eq!(d.line(&slant).unwrap().joint.as_ref().unwrap().host, base);

        // The divider crosses the baseline, so it is held by its middle; the
        // slant hangs from it, so it is held by its head.
        let across = d.line(&divider).unwrap().joint.as_ref().unwrap().s;
        assert!((0.3..0.8).contains(&across), "held mid-stroke, got {across}");
        assert_eq!(d.line(&slant).unwrap().joint.as_ref().unwrap().s, 0.0);
        assert_eq!(d.joints().len(), 2, "a dot for each");
    }

    #[test]
    fn a_stroke_too_far_from_anything_is_held_by_nothing() {
        let mut d = Diagram::new("John 1:1");
        d.add_line(Preset::Base, 200.0, 200.0);
        let loose = d.add_line(Preset::Slant, 200.0, 600.0);
        assert_eq!(d.settle_line(&loose, 10.0), None);
        assert!(d.line(&loose).unwrap().joint.is_none());
        assert!(d.joints().is_empty());
    }

    #[test]
    fn moving_a_host_carries_everything_it_holds() {
        let (mut d, base, divider, slant) = clause();
        let before = d.line(&slant).unwrap().clone();
        d.shift_line(&base, 40.0, -15.0);

        let after = d.line(&slant).unwrap();
        assert_eq!((after.x1 - before.x1, after.y1 - before.y1), (40.0, -15.0));
        assert_eq!(d.line(&divider).unwrap().x1, 180.0 + 40.0);
        // Still touching, exactly.
        let host = d.line(&base).unwrap();
        let joint = d.line(&slant).unwrap().joint.clone().unwrap();
        assert_eq!(point_at(host, joint.t), point_at(d.line(&slant).unwrap(), joint.s));
    }

    #[test]
    fn moving_what_is_held_slides_it_along_and_leaves_the_rest() {
        let (mut d, base, _divider, slant) = clause();
        let base_before = d.line(&base).unwrap().clone();
        let t_before = d.line(&slant).unwrap().joint.as_ref().unwrap().t;

        d.shift_line(&slant, 60.0, 3.0);
        d.settle_line(&slant, 10.0);

        assert_eq!(d.line(&base).unwrap(), &base_before, "the baseline stayed put");
        let joint = d.line(&slant).unwrap().joint.clone().unwrap();
        assert_eq!(joint.host, base, "still attached");
        assert!(joint.t > t_before, "and slid along it");
        assert_eq!(
            point_at(d.line(&base).unwrap(), joint.t),
            point_at(d.line(&slant).unwrap(), joint.s)
        );
    }

    #[test]
    fn dragging_what_is_held_right_away_lets_it_go() {
        let (mut d, _base, _divider, slant) = clause();
        d.shift_line(&slant, 0.0, 400.0);
        d.settle_line(&slant, 10.0);
        assert!(d.line(&slant).unwrap().joint.is_none());
    }

    #[test]
    fn a_chain_moves_from_the_top() {
        // baseline <- slant <- a second slant hanging off the first
        let (mut d, base, _divider, slant) = clause();
        let hanging = {
            let head = point_at(d.line(&slant).unwrap(), 1.0);
            let id = d.add_line(Preset::Slant, head.0, head.1);
            d.settle_line(&id, 10.0);
            id
        };
        assert_eq!(d.line(&hanging).unwrap().joint.as_ref().unwrap().host, slant);

        let before = d.line(&hanging).unwrap().clone();
        d.shift_line(&base, 25.0, 0.0);
        assert_eq!(d.line(&hanging).unwrap().x1 - before.x1, 25.0, "the chain came too");
    }

    #[test]
    fn a_loop_cannot_be_made() {
        let (d, base, _divider, slant) = clause();
        assert!(d.would_cycle(&base, &slant), "the baseline already holds the slant");
        assert!(d.would_cycle(&base, &base));
        assert!(!d.would_cycle(&slant, &base));
    }

    #[test]
    fn a_word_dropped_on_a_stroke_sits_on_it_and_travels_with_it() {
        let (mut d, base, _divider, _slant) = clause();
        d.words.push(BankWord { id: "w1".into(), text: "alpha".into(), gloss: None, parse: None, lemma: None, verse: None });
        let label = d.place("w1", 150.0, 203.0).unwrap();
        assert!(d.settle_label(&label, 10.0));

        let (x, y, angle) = d.anchor_of(d.label(&label).unwrap());
        assert_eq!(y, 200.0, "pulled onto the line");
        assert!((x - 150.0).abs() < 0.001, "and left where it was along it");
        assert_eq!(angle, 0.0);

        d.shift_line(&base, 0.0, 30.0);
        let (_, y, _) = d.anchor_of(d.label(&label).unwrap());
        assert_eq!(y, 230.0, "it moved with the line");
    }

    #[test]
    fn a_word_on_a_slant_is_written_along_it_but_never_sideways() {
        let mut d = Diagram::new("John 1:1");
        let slant = d.add_line(Preset::Slant, 100.0, 100.0);
        let upright = d.add_line(Preset::Divider, 400.0, 100.0);
        let on_slant = d.add_free_label("mod", 0.0, 0.0);
        let on_upright = d.add_free_label("and", 0.0, 0.0);
        d.set_rest(&on_slant, &slant, 0.5);
        d.set_rest(&on_upright, &upright, 0.5);

        let (_, _, a) = d.anchor_of(d.label(&on_slant).unwrap());
        assert!(a > 0.5 && a < 1.2, "written along the slant, got {a}");
        let (_, _, b) = d.anchor_of(d.label(&on_upright).unwrap());
        assert_eq!(b, 0.0, "but a steep line keeps its word level");
    }

    #[test]
    fn removing_a_stroke_lets_go_of_what_it_held_without_taking_it_away() {
        let (mut d, base, divider, slant) = clause();
        let label = d.add_free_label("alpha", 0.0, 0.0);
        d.set_rest(&label, &base, 0.25);
        let (x, y, _) = d.anchor_of(d.label(&label).unwrap());

        d.remove_line(&base);
        assert!(d.line(&divider).unwrap().joint.is_none());
        assert!(d.line(&slant).unwrap().joint.is_none());
        let still = d.label(&label).unwrap();
        assert!(still.rest.is_none());
        assert_eq!((still.x, still.y), (x, y), "the word stayed where it was");
    }

    #[test]
    fn joints_survive_a_save_and_a_hand_edit() {
        let (mut d, base, _divider, slant) = clause();
        let text = d.to_toml();
        let back = Diagram::parse(&text).expect("should parse");
        assert_eq!(back, d);

        // Someone moves the baseline in a text editor; the rest follows on load.
        if let Some(line) = d.line_mut(&base) {
            line.y1 += 100.0;
            line.y2 += 100.0;
        }
        let moved = Diagram::parse(&d.to_toml()).expect("should parse");
        let joint = moved.line(&slant).unwrap().joint.clone().unwrap();
        assert_eq!(
            point_at(moved.line(&base).unwrap(), joint.t),
            point_at(moved.line(&slant).unwrap(), joint.s),
            "put back against its host"
        );
    }

    #[test]
    fn two_segments_meet_where_they_are_nearest() {
        // A cross: nearest points are both mid-segment.
        let (s, t, d) = closest_params((0.0, 10.0, 20.0, 10.0), (10.0, 0.0, 10.0, 20.0));
        assert!((s - 0.5).abs() < 1e-9);
        assert!((t - 0.5).abs() < 1e-9);
        assert!(d < 1e-9);

        // Parallel and apart: distance is the gap.
        let (_, _, d) = closest_params((0.0, 0.0, 10.0, 0.0), (0.0, 5.0, 10.0, 5.0));
        assert!((d - 5.0).abs() < 1e-9);

        // End to end.
        let (s, t, d) = closest_params((0.0, 0.0, 10.0, 0.0), (13.0, 0.0, 23.0, 0.0));
        assert!((s - 1.0).abs() < 1e-9);
        assert!(t.abs() < 1e-9);
        assert!((d - 3.0).abs() < 1e-9);
    }

    #[test]
    fn letting_a_stroke_go_leaves_it_where_it_is_and_keeps_what_it_holds() {
        let (mut d, base, _divider, slant) = clause();
        let hanging = {
            let head = point_at(d.line(&slant).unwrap(), 1.0);
            let id = d.add_line(Preset::Slant, head.0, head.1);
            d.settle_line(&id, 10.0);
            id
        };
        let before = d.line(&slant).unwrap().clone();

        assert!(d.is_held(&slant));
        assert!(d.free_line(&slant));
        assert!(!d.is_held(&slant));
        assert_eq!(d.line(&slant).unwrap().x1, before.x1, "it did not budge");
        assert_eq!(d.line(&slant).unwrap().y1, before.y1);
        assert_eq!(
            d.line(&hanging).unwrap().joint.as_ref().unwrap().host,
            slant,
            "what it holds is still holding on"
        );

        // Letting go twice is not an error, it is simply nothing.
        assert!(!d.free_line(&slant));
        assert!(d.is_held(&base) == false);
    }

    #[test]
    fn letting_a_word_go_leaves_it_where_it_was_written() {
        let (mut d, base, _divider, _slant) = clause();
        let label = d.add_free_label("alpha", 0.0, 0.0);
        d.set_rest(&label, &base, 0.3);
        let (x, y, _) = d.anchor_of(d.label(&label).unwrap());

        assert!(d.is_held(&label));
        d.free_label(&label);
        assert!(!d.is_held(&label));
        let (fx, fy, angle) = d.anchor_of(d.label(&label).unwrap());
        assert_eq!((fx, fy), (x, y), "exactly where it was");
        assert_eq!(angle, 0.0);

        // And it no longer travels with the stroke it used to sit on.
        d.shift_line(&base, 0.0, 50.0);
        assert_eq!(d.anchor_of(d.label(&label).unwrap()).1, y);
    }

    #[test]
    fn re_reading_the_sheet_brings_the_diagram_up_to_date() {
        let mut s = sheet(); // alpha beta gamma, w1 glossed "first"
        let mut d = Diagram::from_interlinear(&s, Some("s.toml".into()));
        let placed = d.place("w2", 10.0, 10.0).unwrap();

        // The sheet moves on: a word is corrected, one is added, one removed.
        s.word_mut("w2").unwrap().text = "beta corrected".into();
        s.append_text("delta");
        s.remove_word("w3");

        let report = d.sync_from(&s);
        assert_eq!(report.updated, 1, "beta");
        assert_eq!(report.added, 1, "delta");
        assert_eq!(report.removed, 1, "gamma was never placed");
        assert_eq!(report.orphaned, 0);
        assert_eq!(report.relabelled, 1, "the placed word was respelled");

        let ids: Vec<&str> = d.words.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["w1", "w2", "w4"], "in the sheet's order");
        assert_eq!(d.label(&placed).unwrap().text, "beta corrected");
        let bank: Vec<&str> = d.bank().iter().map(|w| w.text.as_str()).collect();
        assert_eq!(bank, ["alpha", "delta"], "the placed word is not in the bank");
    }

    #[test]
    fn a_word_removed_from_the_sheet_but_drawn_is_kept() {
        let mut s = sheet();
        let mut d = Diagram::from_interlinear(&s, None);
        let placed = d.place("w3", 10.0, 10.0).unwrap();
        s.remove_word("w3");

        let report = d.sync_from(&s);
        assert_eq!(report.orphaned, 1);
        assert_eq!(report.removed, 0);
        assert!(d.label(&placed).is_some(), "the drawing is not disturbed");
        assert_eq!(d.words.len(), 3, "and the word it refers to is still known");
    }

    #[test]
    fn re_reading_an_unchanged_sheet_changes_nothing() {
        let s = sheet();
        let mut d = Diagram::from_interlinear(&s, None);
        let before = d.clone();
        let report = d.sync_from(&s);
        assert!(report.is_nothing(), "got {report:?}");
        assert_eq!(report.summary(), "Already up to date with the sheet");
        assert_eq!(d, before);
    }

    #[test]
    fn the_summary_says_what_happened() {
        let mut s = sheet();
        let mut d = Diagram::from_interlinear(&s, None);
        s.append_text("delta epsilon");
        let report = d.sync_from(&s);
        assert_eq!(report.summary(), "2 new words");
    }

    #[test]
    fn a_diagram_round_trips_through_toml() {
        let mut d = Diagram::from_interlinear(&sheet(), Some("john.toml".into()));
        d.place("w1", 40.0, 120.0);
        d.add_line(Preset::Base, 100.0, 120.0);
        d.add_line(Preset::DottedDrop, 100.0, 120.0);
        d.add_free_label("(you)", 10.0, 10.0);

        let text = d.to_toml();
        let back = Diagram::parse(&text).expect("should parse");
        assert_eq!(back, d);
        assert_eq!(back.to_toml(), text, "stable through a second pass");
    }

    #[test]
    fn a_diagram_file_announces_itself() {
        let d = Diagram::new("John 1:1");
        let text = d.to_toml();
        assert!(is_diagram(&text), "got: {text}");

        let sheet = sheet().to_toml();
        assert!(!is_diagram(&sheet), "an interlinear is not a diagram");
        assert!(!is_diagram(""), "and neither is nothing");
    }
    #[test]
    fn an_end_held_to_one_axis_goes_the_way_the_pointer_went_furthest() {
        let from = (100.0, 50.0);
        assert_eq!(along_one_axis(from, (180.0, 57.0)), (180.0, 50.0), "across, and level");
        assert_eq!(along_one_axis(from, (40.0, 44.0)), (40.0, 50.0), "back the other way too");
        assert_eq!(along_one_axis(from, (104.0, 120.0)), (100.0, 120.0), "down, and plumb");
        assert_eq!(along_one_axis(from, from), from, "not moved at all");
    }

    #[test]
    fn a_word_carries_what_the_sheet_says_of_it() {
        let mut word = crate::interlinear::Word::new("w1", "ἀρχῇ");
        word.key_gloss = Some("beginning".into());
        word.key_parse = Some("noun dat sg fem".into());
        word.key_lemma = Some("ἀρχή".into());
        word.verse = Some("1:1".into());
        // What was written under the word is preferred to what was looked up.
        word.gloss = Some("rule".into());
        word.parse = Some("  ".into());
        let carried = BankWord::of(&word);
        assert_eq!(carried.about().as_deref(), Some("rule\nnoun dat sg fem\nἀρχή · 1:1"));

        let bare = BankWord::of(&crate::interlinear::Word::new("w2", "καὶ"));
        assert_eq!(bare.about(), None);
    }

    #[test]
    fn the_words_placed_are_counted_against_the_words_there_are() {
        let mut sheet = Interlinear::new("Jude 4", crate::interlinear::Language::Greek);
        for (n, text) in ["alpha", "beta", "gamma"].iter().enumerate() {
            sheet.words.push(crate::interlinear::Word::new(format!("w{}", n + 1), *text));
        }
        let mut d = Diagram::from_interlinear(&sheet, None);
        assert_eq!(d.placed(), (0, 3));
        let label = d.place("w2", 10.0, 10.0).unwrap();
        d.place("w2", 50.0, 50.0);
        assert_eq!(d.placed(), (1, 3), "a word is placed once however often it is asked for");
        d.remove_label(&label);
        assert_eq!(d.placed(), (0, 3), "and is back to be placed when taken off");
    }


    #[test]
    fn cleaning_up_spaces_words_and_keeps_what_is_held() {
        let mut d = Diagram::new("Test");
        let base = d.add_line(Preset::Base, 200.0, 100.0);
        // Not quite level, and far longer than its words want.
        {
            let l = d.line_mut(&base).unwrap();
            (l.x1, l.y1, l.x2, l.y2) = (100.0, 100.0, 700.0, 104.0);
        }
        let a = d.add_free_label("one", 0.0, 0.0);
        let b = d.add_free_label("two", 0.0, 0.0);
        d.set_rest(&a, &base, 0.10);
        d.set_rest(&b, &base, 0.30);
        let divider = d.add_line(Preset::Divider, 170.0, 100.0);
        d.line_mut(&divider).unwrap().joint = Some(Joint { host: base.clone(), t: 0.2, s: 0.6 });
        let sizes = [(a.clone(), (40.0, 18.0)), (b.clone(), (60.0, 18.0))].into_iter().collect();
        d.clean_up(&sizes);

        let line = d.line(&base).unwrap().clone();
        assert_eq!(line.y1, line.y2, "made level");
        let len = line.x2 - line.x1;
        // pad, a word, a gap either side of the divider, a word, pad.
        assert!((len - (10.0 + 40.0 + 36.0 + 60.0 + 10.0)).abs() < 0.01, "{len}");
        let (ax, _, _) = d.anchor_of(d.label(&a).unwrap());
        let (bx, _, _) = d.anchor_of(d.label(&b).unwrap());
        assert!((ax - (line.x1 + 30.0)).abs() < 0.01 && (bx - (line.x1 + 116.0)).abs() < 0.01, "{ax} {bx}");
        // The divider is still held, and stands between the two words.
        let held = d.line(&divider).unwrap();
        assert_eq!(held.joint.as_ref().unwrap().host, base);
        assert!(held.x1 > ax + 20.0 && held.x1 < bx - 30.0, "{}", held.x1);
        // Done twice, it changes nothing more.
        let once = d.clone();
        d.clean_up(&sizes);
        for (x, y) in once.lines.iter().zip(&d.lines) {
            assert!((x.x1 - y.x1).abs() < 0.01 && (x.x2 - y.x2).abs() < 0.01 && (x.y1 - y.y1).abs() < 0.01);
        }
    }

    #[test]
    fn cleaning_up_closes_an_empty_band() {
        let mut d = Diagram::new("Test");
        let spine = d.add_line(Preset::DottedDrop, 50.0, 100.0);
        {
            let l = d.line_mut(&spine).unwrap();
            (l.x1, l.y1, l.x2, l.y2) = (50.0, 100.0, 50.0, 500.0);
        }
        let upper = d.add_line(Preset::Base, 140.0, 100.0);
        let lower = d.add_line(Preset::Base, 140.0, 500.0);
        d.line_mut(&upper).unwrap().joint = Some(Joint { host: spine.clone(), t: 0.0, s: 0.0 });
        d.line_mut(&lower).unwrap().joint = Some(Joint { host: spine.clone(), t: 1.0, s: 0.0 });
        d.reconcile();
        d.clean_up(&std::collections::HashMap::new());
        let (up, low, sp) = (d.line(&upper).unwrap(), d.line(&lower).unwrap(), d.line(&spine).unwrap());
        assert!((low.y1 - up.y1 - 30.0).abs() < 0.01, "{}", low.y1 - up.y1);
        assert!((sp.y2 - low.y1).abs() < 0.01 && (sp.y1 - up.y1).abs() < 0.01, "the spine still reaches both");
    }

    #[test]
    fn cleaning_up_leaves_nothing_drawn_over_anything_else() {
        let mut d = Diagram::new("Test");
        let spine = d.add_line(Preset::DottedDrop, 50.0, 100.0);
        {
            let l = d.line_mut(&spine).unwrap();
            (l.x1, l.y1, l.x2, l.y2) = (50.0, 100.0, 50.0, 200.0);
        }
        let mut sizes = std::collections::HashMap::new();
        // Two clauses hung from the same place on the spine, one over the
        // other, and each with something hanging under its first word.
        for n in 0..2 {
            let base = d.add_line(Preset::Base, 140.0, 200.0);
            d.line_mut(&base).unwrap().joint = Some(Joint { host: spine.clone(), t: 1.0, s: 0.0 });
            for (m, t) in [0.3, 0.7].into_iter().enumerate() {
                let word = d.add_free_label(format!("word{n}{m}"), 0.0, 0.0);
                d.set_rest(&word, &base, t);
                sizes.insert(word, (50.0, 18.0));
            }
            let slant = d.add_line(Preset::Slant, 100.0, 200.0);
            d.line_mut(&slant).unwrap().joint = Some(Joint { host: base.clone(), t: 0.3, s: 0.0 });
            let shelf = d.add_line(Preset::Base, 200.0, 240.0);
            d.line_mut(&shelf).unwrap().joint = Some(Joint { host: slant.clone(), t: 1.0, s: 0.0 });
            let under = d.add_free_label(format!("under{n}"), 0.0, 0.0);
            d.set_rest(&under, &shelf, 0.5);
            sizes.insert(under, (120.0, 18.0));
        }
        d.reconcile();
        assert!(d.clashes(&sizes) > 0);
        d.clean_up(&sizes);
        assert_eq!(d.clashes(&sizes), 0);
        // And nothing was let go of to do it.
        assert_eq!(d.lines.iter().filter(|l| l.joint.is_some()).count(), 6);
    }

    /// Clean up a real diagram and write it beside itself, to be looked at:
    /// `OMAVERSE_DIAGRAM` names it and `OMAVERSE_OUT` where the result goes.
    /// Words are taken as so wide a letter, there being no screen to ask.
    #[test]
    #[ignore]
    fn a_diagram_is_cleaned_to_a_file() {
        let (Ok(from), Ok(to)) = (std::env::var("OMAVERSE_DIAGRAM"), std::env::var("OMAVERSE_OUT")) else { return };
        let mut d = Diagram::parse(&std::fs::read_to_string(from).unwrap()).unwrap();
        let sizes = d.labels.iter().map(|l| (l.id.clone(), (l.text.chars().count() as f64 * 7.6 + 4.0, 20.0))).collect();
        println!("drawn over one another before: {}", d.clashes(&sizes));
        d.clean_up(&sizes);
        println!("and after: {}", d.clashes(&sizes));
        std::fs::write(to, d.to_toml()).unwrap();
    }
}
