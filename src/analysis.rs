//! A sermon read by Claude before it is preached.
//!
//! The sermon is sent, with the passage's outline, its notes and its
//! details, to Anthropic's API, and what comes back is kept in the passage's
//! folder: a summary, remarks under five heads, and small changes that can
//! be made to the page one at a time. Nothing is sent until it is asked for.
//!
//! A suggested change names the words it is about by quoting them, and is
//! found in the sermon by those words. So it stays true to the page as the
//! page is written on: a change whose words are gone no longer applies, and
//! one whose new words are there has been made, whoever made it.

use gtk4 as gtk;
use gtk4::pango;
use gtk4::prelude::*;
use serde::{Deserialize, Serialize};
use gtk4::glib;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

/// The file in a passage's folder the analysis is kept in. Like the reading
/// notes it is neither Markdown nor TOML by its name, so that it is not
/// taken for a document of the passage.
pub const FILE: &str = "analysis.json";

/// The models there are to choose from: what the API calls each, and what
/// it is called on the page. The first is the one used unless another is
/// chosen.
pub const MODELS: [(&str, &str, &str); 3] = [
    ("claude-fable-5-2", "Claude Fable 5.2", "the most capable, and the dearest"),
    ("claude-opus-5-5", "Claude Opus 5.5", "about half the cost"),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5", "quicker, and about a quarter of the cost"),
];

/// What a model is called on the page.
pub fn model_name(id: &str) -> String {
    MODELS.iter().find(|(known, _, _)| *known == id).map(|(_, name, _)| name.to_string()).unwrap_or_else(|| id.to_string())
}

/// The heads a sermon is read under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Faithfulness,
    Structure,
    Clarity,
    Application,
    Doctrine,
}

impl Area {
    pub const ALL: [Area; 5] = [Area::Faithfulness, Area::Structure, Area::Clarity, Area::Application, Area::Doctrine];

    pub fn title(self) -> &'static str {
        match self {
            Area::Faithfulness => "Faithfulness to the text",
            Area::Structure => "Structure and flow",
            Area::Clarity => "Clarity for listeners",
            Area::Application => "Illustration and application",
            Area::Doctrine => "Doctrine",
        }
    }
}

/// Something said of the sermon, and the words of it that are meant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remark {
    pub area: Area,
    pub remark: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub quote: String,
    /// What has been said about it since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat: Vec<Turn>,
}

/// Who said something in a conversation about a remark or a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    You,
    Claude,
}

/// One thing said in such a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub who: Who,
    pub text: String,
    /// Whether Claude offered new wording with it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub revised: bool,
}

/// What a conversation is about: a remark or a suggested change, by where
/// it is in the analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Item {
    Remark(usize),
    Suggestion(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Other words in place of the ones quoted.
    Replace,
    /// New words after the ones quoted.
    InsertAfter,
}

/// A small change to the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub area: Area,
    pub kind: Kind,
    /// The sermon's own words: those to be replaced, or those the new
    /// words go after.
    pub original: String,
    pub replacement: String,
    pub reason: String,
    /// Whether it was looked at and not wanted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dismissed: bool,
    /// What has been said about it since.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chat: Vec<Turn>,
}

/// New wording that came of talking a remark or a change over.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Revision {
    pub kind: Kind,
    pub original: String,
    pub replacement: String,
    pub reason: String,
}

/// What Claude says back in a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Reply {
    pub reply: String,
    #[serde(default)]
    pub revision: Option<Revision>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Analysis {
    pub summary: String,
    #[serde(default)]
    pub remarks: Vec<Remark>,
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    /// Which model wrote it, when, and of how many words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub when: String,
    #[serde(default)]
    pub words: usize,
}

impl Analysis {
    pub fn chat(&self, item: Item) -> Option<&Vec<Turn>> {
        match item {
            Item::Remark(at) => self.remarks.get(at).map(|r| &r.chat),
            Item::Suggestion(at) => self.suggestions.get(at).map(|s| &s.chat),
        }
    }

    /// Add something to the conversation about an item. Says whether the
    /// item was there to be talked about.
    pub fn say(&mut self, item: Item, turn: Turn) -> bool {
        let chat = match item {
            Item::Remark(at) => self.remarks.get_mut(at).map(|r| &mut r.chat),
            Item::Suggestion(at) => self.suggestions.get_mut(at).map(|s| &mut s.chat),
        };
        chat.map(|chat| chat.push(turn)).is_some()
    }

    /// Take Claude's answer into the conversation. New wording for a change
    /// becomes the change, taken up again if it had been put aside; new
    /// wording that comes of a remark becomes a change under the same head.
    pub fn answer(&mut self, item: Item, reply: Reply) -> bool {
        let revised = reply.revision.is_some();
        if !self.say(item, Turn { who: Who::Claude, text: reply.reply.trim().to_string(), revised }) {
            return false;
        }
        let Some(new) = reply.revision else { return true };
        match item {
            Item::Suggestion(at) => {
                let s = &mut self.suggestions[at];
                (s.kind, s.original, s.replacement, s.reason) = (new.kind, new.original, new.replacement, new.reason);
                s.dismissed = false;
            }
            Item::Remark(at) => self.suggestions.push(Suggestion {
                area: self.remarks[at].area,
                kind: new.kind,
                original: new.original,
                replacement: new.replacement,
                reason: new.reason,
                dismissed: false,
                chat: Vec::new(),
            }),
        }
        true
    }
}

pub fn file_in(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(dir: &Path) -> Option<Analysis> {
    serde_json::from_str(&std::fs::read_to_string(file_in(dir)).ok()?).ok()
}

pub fn save(dir: &Path, analysis: &Analysis) -> std::io::Result<()> {
    let body = serde_json::to_string_pretty(analysis).map_err(std::io::Error::other)?;
    crate::atomic_write(&file_in(dir), body.as_bytes())
}

// ---- finding a suggestion's place in the sermon -----------------------------

/// A text as it is compared: quotation marks and dashes of every kind taken
/// as one, and any run of white space as a single space. With each
/// character goes where in the text it came from.
fn compared(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut chars = Vec::new();
    let mut places = Vec::new();
    let mut spaced = true;
    for (at, c) in text.char_indices() {
        let c = match c {
            '\u{2018}' | '\u{2019}' | '\u{02bc}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            '\u{2013}' | '\u{2014}' => '-',
            '\u{00a0}' => ' ',
            c => c,
        };
        if c.is_whitespace() {
            if !spaced {
                chars.push(' ');
                places.push(at);
            }
            spaced = true;
        } else {
            chars.push(c);
            places.push(at);
            spaced = false;
        }
    }
    if chars.last() == Some(&' ') {
        chars.pop();
        places.pop();
    }
    (chars, places)
}

/// Where these words are in the sermon, in bytes, if they are there once
/// and only once. A difference of spacing, or of one kind of quotation mark
/// for another, is no difference.
pub fn locate(sermon: &str, words: &str) -> Option<(usize, usize)> {
    let (hay, places) = compared(sermon);
    let (needle, _) = compared(words);
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    let mut found = None;
    for start in 0..=hay.len() - needle.len() {
        if hay[start..start + needle.len()] == needle[..] {
            if found.is_some() {
                return None;
            }
            found = Some(start);
        }
    }
    let start = found?;
    let last = places[start + needle.len() - 1];
    let end = last + sermon[last..].chars().next().map_or(0, char::len_utf8);
    Some((places[start], end))
}

/// Whether the sermon has these words in it at all.
fn has(sermon: &str, words: &str) -> bool {
    let (hay, _) = compared(sermon);
    let (needle, _) = compared(words);
    !needle.is_empty() && hay.windows(needle.len()).any(|w| w == &needle[..])
}

/// How a suggestion stands with the sermon as it now is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Its words are there and it can be made.
    Open,
    /// Its new words are in the sermon.
    Made,
    /// It was not wanted.
    Dismissed,
    /// The words it was about have changed.
    Gone,
}

pub fn standing(sermon: &str, s: &Suggestion) -> Standing {
    if s.dismissed {
        Standing::Dismissed
    } else if has(sermon, &s.replacement) {
        Standing::Made
    } else if locate(sermon, &s.original).is_some() {
        Standing::Open
    } else {
        Standing::Gone
    }
}

/// The change a suggestion makes: the bytes of the sermon it takes out, and
/// what it puts there. `None` if its words cannot be found.
pub fn change(sermon: &str, s: &Suggestion) -> Option<(usize, usize, String)> {
    let (from, to) = locate(sermon, &s.original)?;
    let new = s.replacement.trim();
    match s.kind {
        Kind::Replace => Some((from, to, new.to_string())),
        Kind::InsertAfter => {
            // After the end of a paragraph the new words are a paragraph of
            // their own; inside one they follow on in it.
            let rest = &sermon[to..];
            let ends_paragraph = rest.is_empty() || rest.starts_with('\n');
            let joined = if ends_paragraph { format!("\n\n{new}") } else { format!(" {new}") };
            Some((to, to, joined))
        }
    }
}

// ---- what is asked ----------------------------------------------------------

/// Everything that is sent.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    pub model: String,
    /// What the preacher holds to, in his own words; empty if he has not said.
    pub standard: String,
    pub sermon: String,
    pub reference: String,
    /// What kind of teaching it is, where it is not a sermon.
    pub form: Option<String>,
    pub title: Option<String>,
    pub series: Option<String>,
    pub readings: Vec<String>,
    pub words: usize,
    pub goal: Option<u32>,
    pub outline: Option<String>,
    pub notes: Option<String>,
}

const SYSTEM: &str = "\
You are reading a sermon manuscript for the preacher who wrote it, before he preaches it. He has asked for a candid review from a careful, theologically literate reader, and he will act on what you say, so say what is true of this sermon and not what could be said of any sermon.

The manuscript is written to be heard, not read. Judge sentences by how they sound to someone who hears them once, cannot look back, and has no page in front of them.

Review it under five heads:
- faithfulness: whether the sermon says what the passage says. Is the main point of the sermon the main point of the text? Is anything asserted that the text does not support, or anything central to the text left out? Where the preacher's outline of the passage or his study notes are given, check the sermon against them too, and say where it departs from his own work on the text.
- structure: whether a hearer could say afterwards what the sermon was about; whether the parts follow from one another; the introduction, the transitions and the ending; proportion between the parts; and its length against the length it is meant to run to, if one is given.
- clarity: sentences too long or too tangled to follow by ear, terms used before they are explained, jargon, abstractions with nothing concrete beside them, places where a hearer would lose the thread.
- application: where explanation runs long with nothing to picture; where application is missing, vague, or the same for every hearer; where an illustration would help or where one overpowers the point it serves.
- doctrine: see below.

Remarks are for what needs judgement: name the place, quote a few of its words, and say what is wrong and what would mend it. Do not pad with praise, and do not invent a concern to fill a head; a head with nothing worth saying gets no remarks. Say what is strong only where knowing it would change how he revises.

Suggestions are for what can be mended in place: a small rewrite of a sentence or short paragraph, or a small addition such as a transition, a sentence of application, or a clause that explains a term. Offer one only where you would stand behind the exact words. Write them in the preacher's own voice and register, so that they would not stand out when spoken; do not rewrite for taste. Anything larger than a short paragraph belongs in a remark, for him to write himself. A dozen suggestions is plenty.

For each suggestion:
- `original` must be copied from the sermon exactly, character for character, including any Markdown marks inside it, and must lie within a single paragraph. Make it long enough that it occurs only once in the sermon.
- For kind `replace`, `replacement` is what takes the place of `original`.
- For kind `insert_after`, `original` is the sentence, paragraph or heading the new words go after, and `replacement` is only the new words. If `original` ends its paragraph the new words become a paragraph of their own; otherwise they continue the same paragraph.
- `reason` says in a sentence or two why the change helps.

For each remark, `quote` is a few words copied exactly from the place in the sermon it is about, so that the place can be found, or empty if the remark is about the sermon as a whole.

`summary` is a short paragraph: what the sermon is saying, whether it is ready, and the one or two things that most need attention.

The manuscript is Markdown. Headings mark its sections, `[^name]` is a footnote, and `<u>` marks underlining. These are not faults; do not remark on formatting.";

fn doctrine(standard: &str) -> String {
    let standard = standard.trim();
    if standard.is_empty() {
        "Doctrine: the preacher has not named a confessional standard. Under this head, remark only where the sermon contradicts itself, or says of God, Christ, salvation or Scripture something the historic Christian creeds plainly deny. Do not press the distinctives of any one tradition.".to_string()
    } else {
        format!(
            "Doctrine: the preacher holds to this standard, in his own words:\n\n<standard>\n{standard}\n</standard>\n\nRead the sermon as one who shares it. Under this head, say where a statement departs from that standard, could be heard as departing from it, or is looser than the standard's own language where precision matters; and name the chapter and paragraph, or the article, that bears on it when you can do so accurately. Do not argue with the standard itself, and do not fault the sermon for holding what the standard teaches."
        )
    }
}

fn tagged(out: &mut String, tag: &str, body: &str) {
    out.push_str(&format!("<{tag}>\n{}\n</{tag}>\n\n", body.trim()));
}

/// The instructions and the message that are sent for a sermon.
pub fn prompt(asked: &Asked) -> (String, String) {
    let system = format!("{SYSTEM}\n\n{}", doctrine(&asked.standard));

    let mut details = match asked.reference.trim() {
        "" => "Passage: none in particular; it is on a topic".to_string(),
        reference => format!("Passage: {reference}"),
    };
    if let Some(form) = asked.form.as_deref().filter(|f| !f.trim().is_empty()) {
        details = format!(
            "Kind: {form}. This is not a sermon. Wherever these instructions say \"sermon\", read this {form}, and judge it as what it is:              how it will be taught or led, and to whom, and not as a sermon preached to a congregation.\n{details}"
        );
    }
    if let Some(title) = asked.title.as_deref().filter(|t| !t.trim().is_empty()) {
        details.push_str(&format!("\nTitle: {title}"));
    }
    if let Some(series) = asked.series.as_deref().filter(|s| !s.trim().is_empty()) {
        details.push_str(&format!("\nSeries: {series}"));
    }
    for reading in &asked.readings {
        details.push_str(&format!("\nScripture reading in the service: {reading}"));
    }
    details.push_str(&format!("\nLength now: {} words, not counting headings", asked.words));
    if let Some(goal) = asked.goal {
        details.push_str(&format!("\nLength it is meant to run to: {goal} words"));
    }

    let mut user = String::new();
    tagged(&mut user, "details", &details);
    if let Some(outline) = asked.outline.as_deref().filter(|o| !o.trim().is_empty()) {
        tagged(&mut user, "outline_of_the_passage", outline);
    }
    if let Some(notes) = asked.notes.as_deref().filter(|n| !n.trim().is_empty()) {
        tagged(&mut user, "study_notes", notes);
    }
    tagged(&mut user, "sermon", &asked.sermon);
    (system, user)
}

const TALKING: &str = "\
You read a preacher's sermon manuscript and gave him an analysis of it. He is now talking one item of that analysis over with you: a remark you made, or a small change you suggested. He wrote the sermon and will preach it, and he may know things about the passage, his people or his purpose that you do not.

Answer as a colleague would across a desk: directly, in a few sentences of plain prose. No headings, lists or Markdown, since your reply is shown as plain text. If he is right, say so and change your mind; if you still think the point stands, say why, once, without repeating your first reasons. If he asks a question about the text or about doctrine, answer it.

The sermon you are given is the sermon as it stands now. It may have changed since your analysis, so read it afresh before saying what it does or does not say. It is written to be heard, not read.

`reply` is what you say to him. `revision` is new wording, and is null unless the conversation calls for it: he asks for another version or a different approach, or you concede something that changes what you would suggest, or a remark has come to a point where exact words would help. Do not repeat a suggestion unchanged as a revision. When you give one:
- Keep it small: a sentence or short paragraph rewritten, or a sentence or two added, in his own voice and register.
- `original` must be copied from the sermon as it now stands, exactly, character for character, including any Markdown marks inside it; it must lie within a single paragraph and be long enough to occur only once.
- For kind `replace`, `replacement` takes the place of `original`.
- For kind `insert_after`, `original` is the sentence, paragraph or heading the new words go after, and `replacement` is only the new words. If `original` ends its paragraph the new words become a paragraph of their own; otherwise they continue the same paragraph.
- `reason` says in a sentence why this wording.
Say in `reply` that you have offered new wording, without quoting all of it again.";

/// The request that carries a conversation about one item on by a turn.
/// `None` if there is no such item, or nothing has been said of it.
pub fn talk_body(asked: &Asked, analysis: &Analysis, item: Item) -> Option<serde_json::Value> {
    let chat = analysis.chat(item).filter(|chat| !chat.is_empty())?;
    let system = format!("{TALKING}\n\n{}", doctrine(&asked.standard));
    let (_, mut user) = prompt(asked);
    tagged(&mut user, "your_summary_of_the_sermon", &analysis.summary);
    let about = match item {
        Item::Remark(at) => {
            let r = &analysis.remarks[at];
            let mut about = format!("A remark you made under \"{}\":\n{}", r.area.title(), r.remark);
            if !r.quote.trim().is_empty() {
                about.push_str(&format!("\nThe words of the sermon it was about: {}", r.quote));
            }
            about
        }
        Item::Suggestion(at) => {
            let s = &analysis.suggestions[at];
            let (did, old, new) = match s.kind {
                Kind::Replace => ("replace", "In place of", "Put"),
                Kind::InsertAfter => ("insert_after", "After", "Add"),
            };
            let stands = match standing(&asked.sermon, s) {
                Standing::Open => "It has not been made in the sermon.",
                Standing::Made => "Its new words are now in the sermon.",
                Standing::Dismissed => "He put it aside.",
                Standing::Gone => "The words it was about are no longer in the sermon as you quoted them.",
            };
            format!(
                "A change you suggested under \"{}\", of kind {did}:\n{old}: {}\n{new}: {}\nYour reason: {}\n{stands}",
                s.area.title(),
                s.original,
                s.replacement,
                s.reason
            )
        }
    };
    tagged(&mut user, "item_under_discussion", &about);
    let said: Vec<String> = chat
        .iter()
        .map(|turn| format!("{}: {}", if turn.who == Who::You { "Preacher" } else { "You" }, turn.text.trim()))
        .collect();
    tagged(&mut user, "conversation_so_far", &said.join("\n\n"));
    user.push_str("Answer the preacher's last message.");
    Some(serde_json::json!({
        "model": asked.model,
        "max_tokens": 16000,
        "stream": true,
        "system": system,
        "messages": [{"role": "user", "content": user}],
        "output_config": {
            "effort": "medium",
            "format": {"type": "json_schema", "schema": {
                "type": "object",
                "properties": {
                    "reply": {"type": "string"},
                    "revision": {"anyOf": [
                        {"type": "null"},
                        {
                            "type": "object",
                            "properties": {
                                "kind": {"type": "string", "enum": ["replace", "insert_after"]},
                                "original": {"type": "string"},
                                "replacement": {"type": "string"},
                                "reason": {"type": "string"}
                            },
                            "required": ["kind", "original", "replacement", "reason"],
                            "additionalProperties": false
                        }
                    ]}
                },
                "required": ["reply", "revision"],
                "additionalProperties": false
            }}
        },
        "fallbacks": "default"
    }))
}

fn schema() -> serde_json::Value {
    let areas = serde_json::json!(["faithfulness", "structure", "clarity", "application", "doctrine"]);
    serde_json::json!({
        "type": "object",
        "properties": {
            "summary": {"type": "string"},
            "remarks": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "area": {"type": "string", "enum": areas},
                        "remark": {"type": "string"},
                        "quote": {"type": "string"}
                    },
                    "required": ["area", "remark", "quote"],
                    "additionalProperties": false
                }
            },
            "suggestions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "area": {"type": "string", "enum": areas},
                        "kind": {"type": "string", "enum": ["replace", "insert_after"]},
                        "original": {"type": "string"},
                        "replacement": {"type": "string"},
                        "reason": {"type": "string"}
                    },
                    "required": ["area", "kind", "original", "replacement", "reason"],
                    "additionalProperties": false
                }
            }
        },
        "required": ["summary", "remarks", "suggestions"],
        "additionalProperties": false
    })
}

/// The request, as it is sent.
pub fn body(asked: &Asked) -> serde_json::Value {
    let (system, mut user) = prompt(asked);
    user.push_str("Review the sermon.");
    serde_json::json!({
        "model": asked.model,
        "max_tokens": 32000,
        "stream": true,
        "system": system,
        "messages": [{"role": "user", "content": user}],
        "output_config": {
            "effort": "high",
            "format": {"type": "json_schema", "schema": schema()}
        },
        // Should the model decline, the same request is answered by another
        // in the one call.
        "fallbacks": "default"
    })
}

// ---- asking -----------------------------------------------------------------

/// What comes back while a sermon is being read, and at the end of it.
#[derive(Debug)]
pub enum Heard<T> {
    /// How many characters of the answer have come so far.
    Writing(usize),
    Done(Result<T, String>),
}

/// What a stream of events came to.
#[derive(Debug, Default, PartialEq, Eq)]
struct Told {
    text: String,
    stop: Option<String>,
    /// The model that answered, if it was not the one asked.
    answered_by: Option<String>,
    error: Option<String>,
}

/// Take one line of the stream into account. Returns whether the text grew.
fn hear(told: &mut Told, line: &str) -> bool {
    let Some(data) = line.strip_prefix("data:") else { return false };
    let Ok(event) = serde_json::from_str::<serde_json::Value>(data.trim()) else { return false };
    match event["type"].as_str() {
        Some("content_block_start") => {
            // Another model taking over begins the answer again.
            if event["content_block"]["type"] == "fallback" {
                told.text.clear();
                told.answered_by = event["content_block"]["to"]["model"].as_str().map(str::to_string);
            }
            false
        }
        Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
            told.text.push_str(event["delta"]["text"].as_str().unwrap_or(""));
            true
        }
        Some("message_delta") => {
            if let Some(stop) = event["delta"]["stop_reason"].as_str() {
                told.stop = Some(stop.to_string());
            }
            false
        }
        Some("error") => {
            told.error = Some(event["error"]["message"].as_str().unwrap_or("the stream broke off").to_string());
            false
        }
        _ => false,
    }
}

/// What a refusal by the API to answer means, said plainly.
fn refused(status: u16, body: &str) -> String {
    let said = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .unwrap_or_default();
    match status {
        401 => "The API key was not accepted. Check it in Claude settings.".to_string(),
        403 => format!("This key may not do that. {said}"),
        413 => "The sermon and its notes are too long to send at once.".to_string(),
        429 => format!("Too many requests, or the account's limit is reached. {said}"),
        500..=599 => "Anthropic's service is busy or unwell. Try again in a little while.".to_string(),
        _ if said.is_empty() => format!("The request was turned away ({status})."),
        _ => said,
    }
}

fn base() -> String {
    std::env::var("ANTHROPIC_BASE_URL")
        .ok()
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| "https://api.anthropic.com".to_string())
}

/// Send a request and gather its answer. An error says first whether it is
/// worth asking again.
fn send_once(key: &str, body: &serde_json::Value, stop: &AtomicBool, so_far: &dyn Fn(usize)) -> Result<Told, (bool, String)> {
    use std::time::Duration;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(30)))
        // A long sermon read closely is some minutes in the answering, so
        // there is no limit on the whole of it.
        .timeout_recv_response(Some(Duration::from_secs(900)))
        .build()
        .into();
    let sent = agent
        .post(format!("{}/v1/messages", base().trim_end_matches('/')))
        .header("content-type", "application/json")
        .header("x-api-key", key)
        .header("anthropic-version", "2026-10-21")
        .header("anthropic-beta", "server-side-fallback-2026-07-01")
        .send(body.to_string());
    let mut response = match sent {
        Ok(response) => response,
        Err(e) => return Err((false, format!("Could not reach Anthropic — check the connection. ({e})"))),
    };
    let status = response.status().as_u16();
    if status != 200 {
        let text = response.body_mut().read_to_string().unwrap_or_default();
        return Err((status == 429 || status >= 500, refused(status, &text)));
    }

    let mut told = Told::default();
    for line in BufReader::new(response.into_body().into_reader()).lines() {
        if stop.load(Ordering::Relaxed) {
            return Err((false, String::new()));
        }
        let Ok(line) = line else {
            return Err((false, "The connection was lost before the analysis was finished.".to_string()));
        };
        if hear(&mut told, &line) {
            so_far(told.text.chars().count());
        }
    }
    if let Some(error) = told.error.take() {
        return Err((false, format!("Anthropic's service broke off: {error}")));
    }
    match told.stop.as_deref() {
        Some("refusal") => return Err((false, "Claude declined to analyse this sermon.".to_string())),
        Some("max_tokens") => return Err((false, "The analysis ran too long and was cut off. Try again.".to_string())),
        None => return Err((false, "The connection was lost before the analysis was finished.".to_string())),
        _ => {}
    }
    Ok(told)
}

/// Send a request away from the window. What is heard comes back down the
/// channel, ending in a `Done`; setting `stop` gives it up, and then nothing
/// more is sent. `read` makes of the answer's text, and the name of the
/// model if another answered than was asked, what was wanted.
fn run<T: Send + 'static>(
    key: String,
    body: serde_json::Value,
    stop: Arc<AtomicBool>,
    read: impl FnOnce(&str, Option<String>) -> Result<T, String> + Send + 'static,
) -> mpsc::Receiver<Heard<T>> {
    let (send, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let mut tries = 0;
        let outcome = loop {
            tries += 1;
            let so_far = |chars: usize| {
                let _ = send.send(Heard::Writing(chars));
            };
            match send_once(&key, &body, &stop, &so_far) {
                // A busy service is worth one more knock at the door.
                Err((true, _)) if tries < 2 && !stop.load(Ordering::Relaxed) => {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                }
                Err((_, why)) => break Err(why),
                Ok(told) => break read(told.text.trim(), told.answered_by),
            }
        };
        if !stop.load(Ordering::Relaxed) {
            let _ = send.send(Heard::Done(outcome));
        }
    });
    heard
}

/// Send a sermon to be read.
pub fn ask(key: String, asked: Asked, stop: Arc<AtomicBool>) -> mpsc::Receiver<Heard<Analysis>> {
    run(key, body(&asked), stop, move |text, answered_by| {
        let mut analysis: Analysis =
            serde_json::from_str(text).map_err(|e| format!("The answer could not be read ({e})."))?;
        analysis.model = answered_by.unwrap_or(asked.model);
        analysis.words = asked.words;
        Ok(analysis)
    })
}

/// Carry a conversation about one item of an analysis on by a turn.
pub fn talk(key: String, body: serde_json::Value, stop: Arc<AtomicBool>) -> mpsc::Receiver<Heard<Reply>> {
    run(key, body, stop, |text, _| {
        serde_json::from_str(text).map_err(|e| format!("The answer could not be read ({e})."))
    })
}

// ---- the key ----------------------------------------------------------------

/// Where the API key is kept: the desktop's keyring, where there is one,
/// and otherwise a file of the user's own beside the configuration. It is
/// never in the Library, and so never carried to another machine.
pub mod key {
    use std::path::PathBuf;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kept {
        Keyring,
        File,
        Environment,
    }

    impl Kept {
        pub fn describe(self) -> &'static str {
            match self {
                Kept::Keyring => "A key is kept in this machine's keyring.",
                Kept::File => "A key is kept in a file only you can read, as no keyring was found.",
                Kept::Environment => "Using the key in ANTHROPIC_API_KEY.",
            }
        }
    }

    fn entry() -> Option<keyring::Entry> {
        keyring::Entry::new("omaverse", "anthropic-api-key").ok()
    }

    fn file() -> PathBuf {
        crate::config::config_path().with_file_name("anthropic-api-key")
    }

    fn read_file() -> Option<String> {
        let key = std::fs::read_to_string(file()).ok()?.trim().to_string();
        (!key.is_empty()).then_some(key)
    }

    /// The key, and where it was found.
    pub fn get() -> Option<(String, Kept)> {
        if let Some(key) = entry().and_then(|e| e.get_password().ok()).filter(|k| !k.trim().is_empty()) {
            return Some((key.trim().to_string(), Kept::Keyring));
        }
        if let Some(key) = read_file() {
            return Some((key, Kept::File));
        }
        let key = std::env::var("ANTHROPIC_API_KEY").ok()?.trim().to_string();
        (!key.is_empty()).then_some((key, Kept::Environment))
    }

    /// Keep this key, in the keyring if it will have it.
    pub fn set(key: &str) -> Result<Kept, String> {
        let key = key.trim();
        if entry().is_some_and(|e| e.set_password(key).is_ok()) {
            let _ = std::fs::remove_file(file());
            return Ok(Kept::Keyring);
        }
        let path = file();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Made for the owner alone before anything is written in it.
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        use std::io::Write;
        options
            .open(&path)
            .and_then(|mut f| f.write_all(key.as_bytes()))
            .map_err(|e| format!("Could not keep the key — {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(Kept::File)
    }

    /// Forget the key, wherever Omaverse kept it.
    pub fn forget() {
        if let Some(entry) = entry() {
            let _ = entry.delete_credential();
        }
        let _ = std::fs::remove_file(file());
    }
}

// ---- the analysis beside the sermon ------------------------------------------

pub const CSS: &str = "
.oma-analysis-head { font-weight: 700; margin-top: 14px; }
.oma-analysis-summary { font-family: 'Source Serif 4','SBL BibLit','Noto Serif',serif; }
.oma-analysis-remark { padding: 4px 0 4px 10px; border-left: 2px solid alpha(currentColor, 0.18); }
.oma-analysis-card { padding: 9px 11px 8px 11px; border-radius: 8px; background: alpha(currentColor, 0.06); }
.oma-analysis-kind { font-size: 0.72em; font-weight: 700; opacity: 0.6; }
.oma-analysis-old { opacity: 0.62; }
.oma-analysis-new { font-family: 'Source Serif 4','SBL BibLit','Noto Serif',serif; }
.oma-analysis-why { font-size: 0.86em; opacity: 0.7; }
.oma-analysis-done { font-size: 0.8em; font-weight: 700; color: #3a9a5c; }
.oma-analysis-off { opacity: 0.5; }
.oma-analysis-error { color: @error_color; }
.oma-analysis-thread { margin-top: 4px; padding: 6px 0 2px 10px; border-left: 2px solid alpha(@accent_bg_color, 0.55); }
.oma-analysis-you { font-style: italic; }
.oma-analysis-thread entry { min-height: 0; padding: 3px 8px; font-size: 0.92em; }
.oma-analysis button, button.oma-analysis-run { min-height: 0; padding: 4px 11px; font-size: 0.86em; }
";

/// What the pane says before anything has been asked.
const BEFORE: &str = "Claude reads the sermon and says where it leaves the text, is hard to follow by ear, is thin in illustration or application, or is loose in doctrine. It also offers small changes, which you can apply one at a time.\n\nPressing Analyse sends the sermon to Anthropic, with the outline of this passage, its notes and its details. Nothing is sent before then.";

type Told1<T> = RefCell<Option<Box<dyn Fn(T)>>>;

struct Inner {
    status: gtk::Label,
    error: gtk::Label,
    run: gtk::Button,
    spinner: gtk::Spinner,
    page: gtk::Box,
    analysis: RefCell<Option<Analysis>>,
    /// How each suggestion stood when last the sermon was looked at.
    standings: RefCell<Vec<Standing>>,
    busy: Cell<bool>,
    keyed: Cell<bool>,
    /// The conversations that are open, the one an answer is awaited in,
    /// and the one whose line is to be typed in next.
    open: RefCell<HashSet<Item>>,
    waiting: Cell<Option<Item>>,
    refocus: Cell<Option<Item>>,
    on_say: Told1<(Item, String)>,
    on_hush: Told1<()>,
    on_run: Told1<bool>,
    on_apply: Told1<usize>,
    on_dismiss: Told1<(usize, bool)>,
    on_find: Told1<String>,
    on_settings: Told1<()>,
}

fn tell<T>(told: &Told1<T>, what: T) {
    if let Some(f) = told.borrow().as_ref() {
        f(what);
    }
}

fn words(text: &str, class: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(pango::WrapMode::WordChar)
        .selectable(false)
        .build();
    label.add_css_class(class);
    label
}

fn small(label: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.set_tooltip_text(Some(tip));
    b.add_css_class("flat");
    b.add_css_class("caption");
    b
}

/// A sermon's analysis as a page of remarks and cards.
pub struct Panel {
    pub root: gtk::Box,
    inner: Rc<Inner>,
}

impl Panel {
    pub fn new() -> Panel {
        let status = gtk::Label::builder().xalign(0.0).hexpand(true).wrap(true).build();
        status.add_css_class("dim-label");
        status.add_css_class("caption");
        let spinner = gtk::Spinner::new();
        spinner.set_visible(false);
        let run = gtk::Button::with_label("Analyse");
        run.add_css_class("suggested-action");
        run.add_css_class("oma-analysis-run");
        run.set_valign(gtk::Align::Center);
        let bar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bar.set_margin_start(12);
        bar.set_margin_end(8);
        bar.set_margin_bottom(6);
        bar.append(&spinner);
        bar.append(&status);
        bar.append(&run);
        let error = words("", "oma-analysis-error");
        error.set_margin_start(12);
        error.set_margin_end(12);
        error.set_margin_bottom(6);
        error.set_selectable(true);
        error.set_visible(false);
        let page = gtk::Box::new(gtk::Orientation::Vertical, 8);
        page.set_margin_start(12);
        page.set_margin_end(12);
        page.set_margin_bottom(24);
        page.add_css_class("oma-analysis");
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&page)
            .build();
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&bar);
        root.append(&error);
        root.append(&scroll);

        let inner = Rc::new(Inner {
            status,
            error,
            run,
            spinner,
            page,
            analysis: RefCell::new(None),
            standings: RefCell::new(Vec::new()),
            busy: Cell::new(false),
            keyed: Cell::new(false),
            open: RefCell::new(HashSet::new()),
            waiting: Cell::new(None),
            refocus: Cell::new(None),
            on_say: RefCell::new(None),
            on_hush: RefCell::new(None),
            on_run: RefCell::new(None),
            on_apply: RefCell::new(None),
            on_dismiss: RefCell::new(None),
            on_find: RefCell::new(None),
            on_settings: RefCell::new(None),
        });
        {
            // The one button asks, and while an answer is coming gives it up.
            let i = inner.clone();
            inner.run.connect_clicked(move |_| tell(&i.on_run, !i.busy.get()));
        }
        Panel { root, inner }
    }

    /// What to do when asked to analyse (`true`) or to stop (`false`).
    pub fn connect_run(&self, f: impl Fn(bool) + 'static) {
        *self.inner.on_run.borrow_mut() = Some(Box::new(f));
    }

    /// What to do when a suggestion is to be made in the sermon.
    pub fn connect_apply(&self, f: impl Fn(usize) + 'static) {
        *self.inner.on_apply.borrow_mut() = Some(Box::new(f));
    }

    /// What to do when a suggestion is put aside, or taken up again.
    pub fn connect_dismiss(&self, f: impl Fn((usize, bool)) + 'static) {
        *self.inner.on_dismiss.borrow_mut() = Some(Box::new(f));
    }

    /// What to do when the place some words are at is wanted.
    pub fn connect_find(&self, f: impl Fn(String) + 'static) {
        *self.inner.on_find.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_settings(&self, f: impl Fn(()) + 'static) {
        *self.inner.on_settings.borrow_mut() = Some(Box::new(f));
    }

    /// What to do when something is said in a conversation about an item.
    pub fn connect_say(&self, f: impl Fn((Item, String)) + 'static) {
        *self.inner.on_say.borrow_mut() = Some(Box::new(f));
    }

    /// What to do when an answer is no longer to be waited for.
    pub fn connect_hush(&self, f: impl Fn(()) + 'static) {
        *self.inner.on_hush.borrow_mut() = Some(Box::new(f));
    }

    /// Say which conversation an answer is awaited in, if any. When one has
    /// come, its line is where the caret goes.
    pub fn set_waiting(&self, item: Option<Item>) {
        let was = self.inner.waiting.replace(item);
        if item.is_none() {
            self.inner.refocus.set(was);
        }
        self.inner.fill();
    }

    /// Put away every open conversation: another sermon's analysis is to
    /// be shown.
    pub fn close_threads(&self) {
        self.inner.open.borrow_mut().clear();
    }

    pub fn suggestion(&self, at: usize) -> Option<Suggestion> {
        self.inner.analysis.borrow().as_ref()?.suggestions.get(at).cloned()
    }

    /// Show this analysis against the sermon as it stands. `keyed` is
    /// whether there is an API key to ask with.
    pub fn show(&self, analysis: Option<Analysis>, sermon: &str, keyed: bool) {
        self.inner.keyed.set(keyed);
        *self.inner.standings.borrow_mut() =
            analysis.iter().flat_map(|a| a.suggestions.iter().map(|s| standing(sermon, s))).collect();
        *self.inner.analysis.borrow_mut() = analysis;
        self.inner.error.set_visible(false);
        self.inner.fill();
        self.inner.say();
    }

    /// Look again at how the suggestions stand, as the sermon is written.
    pub fn mark(&self, sermon: &str) {
        let now: Vec<Standing> = match self.inner.analysis.borrow().as_ref() {
            Some(a) => a.suggestions.iter().map(|s| standing(sermon, s)).collect(),
            None => return,
        };
        if *self.inner.standings.borrow() == now {
            return;
        }
        *self.inner.standings.borrow_mut() = now;
        self.inner.fill();
        self.inner.say();
    }

    /// Say that an answer is being waited for, or that it no longer is.
    pub fn set_busy(&self, doing: Option<&str>) {
        let i = &self.inner;
        i.busy.set(doing.is_some());
        i.spinner.set_visible(doing.is_some());
        i.spinner.set_spinning(doing.is_some());
        match doing {
            Some(doing) => {
                i.error.set_visible(false);
                i.status.set_text(doing);
                i.run.set_label("Stop");
                i.run.remove_css_class("suggested-action");
                i.run.set_sensitive(true);
            }
            None => self.inner.say(),
        }
    }

    /// Say why there is no answer.
    pub fn fail(&self, why: &str) {
        self.inner.error.set_text(why);
        self.inner.error.set_visible(true);
    }
}

impl Inner {
    /// The line at the top, and what the button offers.
    fn say(&self) {
        let i = self;
        if i.busy.get() {
            return;
        }
        let analysis = i.analysis.borrow();
        i.run.set_label(if analysis.is_some() { "Analyse again" } else { "Analyse" });
        if analysis.is_some() {
            i.run.remove_css_class("suggested-action");
        } else {
            i.run.add_css_class("suggested-action");
        }
        i.run.set_sensitive(i.keyed.get());
        i.status.set_text(&match analysis.as_ref() {
            None if !i.keyed.get() => "An API key is needed first".to_string(),
            None => "Not yet analysed".to_string(),
            Some(a) => {
                let open = i.standings.borrow().iter().filter(|s| **s == Standing::Open).count();
                let mut said = vec![model_name(&a.model)];
                if !a.when.is_empty() {
                    said.push(a.when.clone());
                }
                said.push(match open {
                    0 => "no changes left to make".to_string(),
                    1 => "1 change to consider".to_string(),
                    n => format!("{n} changes to consider"),
                });
                said.join(" · ")
            }
        });
    }

    fn fill(self: &Rc<Self>) {
        let i = self;
        while let Some(child) = i.page.first_child() {
            i.page.remove(&child);
        }
        let analysis = i.analysis.borrow();
        let Some(analysis) = analysis.as_ref() else {
            i.page.append(&words(BEFORE, "dim-label"));
            if !i.keyed.get() {
                let add = gtk::Button::with_label("Add an API key…");
                add.set_halign(gtk::Align::Start);
                add.set_margin_top(6);
                let inner = i.clone();
                add.connect_clicked(move |_| tell(&inner.on_settings, ()));
                i.page.append(&add);
            }
            return;
        };
        i.page.append(&words(&analysis.summary, "oma-analysis-summary"));
        let standings = i.standings.borrow();
        for area in Area::ALL {
            let remarks: Vec<(usize, &Remark)> =
                analysis.remarks.iter().enumerate().filter(|(_, r)| r.area == area).collect();
            let changes: Vec<(usize, &Suggestion)> =
                analysis.suggestions.iter().enumerate().filter(|(_, s)| s.area == area).collect();
            if remarks.is_empty() && changes.is_empty() {
                continue;
            }
            i.page.append(&words(area.title(), "oma-analysis-head"));
            for (at, remark) in remarks {
                let line = gtk::Box::new(gtk::Orientation::Vertical, 2);
                line.add_css_class("oma-analysis-remark");
                line.append(&words(&remark.remark, "oma-analysis-said"));
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
                if !remark.quote.trim().is_empty() {
                    let find = small("Show the place", "Go to these words in the sermon");
                    let (inner, quote) = (i.clone(), remark.quote.clone());
                    find.connect_clicked(move |_| tell(&inner.on_find, quote.clone()));
                    row.append(&find);
                }
                row.append(&i.discuss(Item::Remark(at), remark.chat.len()));
                line.append(&row);
                if let Some(thread) = i.thread(Item::Remark(at), &remark.chat) {
                    line.append(&thread);
                }
                i.page.append(&line);
            }
            for (at, s) in changes {
                let stands = standings.get(at).copied().unwrap_or(Standing::Gone);
                i.page.append(&i.card(at, s, stands));
            }
        }
    }

    /// The button that opens the conversation about an item, and shuts it.
    fn discuss(self: &Rc<Self>, item: Item, said: usize) -> gtk::Button {
        let label = match said {
            0 => "Discuss".to_string(),
            n => format!("Discuss · {n}"),
        };
        let b = small(&label, "Talk this over with Claude");
        let inner = self.clone();
        b.connect_clicked(move |_| {
            let opened = {
                let mut open = inner.open.borrow_mut();
                if open.remove(&item) {
                    false
                } else {
                    open.insert(item)
                }
            };
            inner.refocus.set(opened.then_some(item));
            // Once the click is done with: the button is part of what is
            // made again.
            let inner = inner.clone();
            glib::idle_add_local_once(move || inner.fill());
        });
        b
    }

    /// What has been said about an item, and the line to say more on, if
    /// its conversation is open.
    fn thread(self: &Rc<Self>, item: Item, chat: &[Turn]) -> Option<gtk::Box> {
        if !self.open.borrow().contains(&item) {
            return None;
        }
        let thread = gtk::Box::new(gtk::Orientation::Vertical, 4);
        thread.add_css_class("oma-analysis-thread");
        for turn in chat {
            let (who, class) = match turn.who {
                Who::You => ("YOU", "oma-analysis-you"),
                Who::Claude => ("CLAUDE", "oma-analysis-claude"),
            };
            thread.append(&words(who, "oma-analysis-kind"));
            let said = words(&turn.text, class);
            said.set_selectable(true);
            thread.append(&said);
            if turn.revised {
                thread.append(&words(
                    match item {
                        Item::Suggestion(_) => "Claude changed the suggestion above to its new wording",
                        Item::Remark(_) => "Claude added a suggested change under this head",
                    },
                    "oma-analysis-done",
                ));
            }
        }
        if self.waiting.get() == Some(item) {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let spinner = gtk::Spinner::new();
            spinner.set_spinning(true);
            row.append(&spinner);
            let thinking = words("Claude is thinking…", "oma-analysis-why");
            thinking.set_hexpand(true);
            row.append(&thinking);
            let hush = small("Stop", "Give up waiting for this answer");
            let inner = self.clone();
            hush.connect_clicked(move |_| tell(&inner.on_hush, ()));
            row.append(&hush);
            thread.append(&row);
            return Some(thread);
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        let free = self.keyed.get() && self.waiting.get().is_none();
        let entry = gtk::Entry::builder()
            .hexpand(true)
            .placeholder_text(match (self.keyed.get(), self.waiting.get().is_some(), chat.is_empty()) {
                (false, _, _) => "An API key is needed first",
                (_, true, _) => "Claude is answering elsewhere",
                (_, _, true) => "Ask about this, or push back",
                _ => "Say more",
            })
            .sensitive(free)
            .build();
        let send = small("Send", "Send this to Claude (Enter)");
        send.set_sensitive(free);
        let say = {
            let (inner, entry) = (self.clone(), entry.clone());
            move || {
                let typed = entry.text().trim().to_string();
                if !typed.is_empty() {
                    tell(&inner.on_say, (item, typed));
                }
            }
        };
        {
            let say = say.clone();
            entry.connect_activate(move |_| say());
        }
        send.connect_clicked(move |_| say());
        row.append(&entry);
        row.append(&send);
        thread.append(&row);
        if self.refocus.get() == Some(item) {
            self.refocus.set(None);
            let entry = entry.clone();
            glib::idle_add_local_once(move || {
                entry.grab_focus();
            });
        }
        Some(thread)
    }

    fn card(self: &Rc<Self>, at: usize, s: &Suggestion, stands: Standing) -> gtk::Box {
        let i = self;
        let card = gtk::Box::new(gtk::Orientation::Vertical, 5);
        card.add_css_class("oma-analysis-card");
        let body = gtk::Box::new(gtk::Orientation::Vertical, 5);
        if stands != Standing::Open {
            body.add_css_class("oma-analysis-off");
        }
        body.append(&words(if s.kind == Kind::Replace { "IN PLACE OF" } else { "AFTER" }, "oma-analysis-kind"));
        let was = words(&s.original, "oma-analysis-old");
        if s.kind == Kind::Replace {
            let struck = pango::AttrList::new();
            struck.insert(pango::AttrInt::new_strikethrough(true));
            was.set_attributes(Some(&struck));
        }
        body.append(&was);
        body.append(&words(if s.kind == Kind::Replace { "PUT" } else { "ADD" }, "oma-analysis-kind"));
        body.append(&words(&s.replacement, "oma-analysis-new"));
        body.append(&words(&s.reason, "oma-analysis-why"));
        card.append(&body);

        let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        row.set_margin_top(2);
        match stands {
            Standing::Open => {
                let apply = gtk::Button::with_label("Apply");
                apply.set_tooltip_text(Some("Make this change in the sermon — Ctrl+Z takes it back"));
                apply.add_css_class("suggested-action");
                apply.add_css_class("caption");
                let inner = i.clone();
                apply.connect_clicked(move |_| tell(&inner.on_apply, at));
                row.append(&apply);
                let find = small("Show", "Go to these words in the sermon");
                let (inner, place) = (i.clone(), s.original.clone());
                find.connect_clicked(move |_| tell(&inner.on_find, place.clone()));
                row.append(&find);
                let dismiss = small("Dismiss", "Put this suggestion aside");
                let inner = i.clone();
                dismiss.connect_clicked(move |_| tell(&inner.on_dismiss, (at, true)));
                row.append(&dismiss);
            }
            Standing::Made => {
                row.append(&words("✓ In the sermon", "oma-analysis-done"));
                let find = small("Show", "Go to these words in the sermon");
                let (inner, place) = (i.clone(), s.replacement.clone());
                find.connect_clicked(move |_| tell(&inner.on_find, place.clone()));
                row.append(&find);
            }
            Standing::Dismissed => {
                row.append(&words("Dismissed", "oma-analysis-kind"));
                let back = small("Restore", "Take this suggestion up again");
                let inner = i.clone();
                back.connect_clicked(move |_| tell(&inner.on_dismiss, (at, false)));
                row.append(&back);
            }
            Standing::Gone => {
                row.append(&words("No longer applies: the sermon has changed here", "oma-analysis-kind"));
            }
        }
        row.append(&i.discuss(Item::Suggestion(at), s.chat.len()));
        card.append(&row);
        if let Some(thread) = i.thread(Item::Suggestion(at), &s.chat) {
            card.append(&thread);
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suggestion(kind: Kind, original: &str, replacement: &str) -> Suggestion {
        Suggestion {
            area: Area::Clarity,
            kind,
            original: original.to_string(),
            replacement: replacement.to_string(),
            reason: String::new(),
            dismissed: false,
            chat: Vec::new(),
        }
    }

    const SERMON: &str = "# The Flood\n\nGod saw that the wickedness of man was great. It grieved him to his heart.\n\nBut Noah found favour — he \u{201c}walked with God.\u{201d}\n";

    #[test]
    fn words_are_found_whatever_their_quotation_marks_and_spacing() {
        let (from, to) = locate(SERMON, "he \"walked  with\nGod.\"").expect("found");
        assert_eq!(&SERMON[from..to], "he \u{201c}walked with God.\u{201d}");
        assert_eq!(locate(SERMON, "found favour - he").map(|(a, b)| &SERMON[a..b]), Some("found favour — he"));
        assert_eq!(locate(SERMON, "nowhere in it"), None);
    }

    #[test]
    fn words_that_are_there_twice_are_not_guessed_at() {
        assert_eq!(locate("Grace. And again, grace.", "race"), None);
        assert!(locate("Grace. And again, grace.", "And again").is_some());
    }

    #[test]
    fn a_replacement_takes_the_place_of_its_words() {
        let s = suggestion(Kind::Replace, "It grieved him to his heart.", "And it grieved him.");
        let (from, to, new) = change(SERMON, &s).expect("placed");
        let after = format!("{}{new}{}", &SERMON[..from], &SERMON[to..]);
        assert!(after.contains("was great. And it grieved him.\n\nBut Noah"));
        assert_eq!(standing(SERMON, &s), Standing::Open);
        assert_eq!(standing(&after, &s), Standing::Made);
    }

    #[test]
    fn an_addition_follows_on_or_stands_alone_as_its_place_asks() {
        let within = suggestion(Kind::InsertAfter, "God saw that the wickedness of man was great.", "He saw all of it.");
        let (from, to, new) = change(SERMON, &within).expect("placed");
        assert_eq!((from, new.as_str()), (to, " He saw all of it."));

        let after = suggestion(Kind::InsertAfter, "It grieved him to his heart.", "Why should that be?");
        let (_, _, new) = change(SERMON, &after).expect("placed");
        assert_eq!(new, "\n\nWhy should that be?");

        let heading = suggestion(Kind::InsertAfter, "# The Flood", "Hear the word of the Lord.");
        let (at, _, new) = change(SERMON, &heading).expect("placed");
        assert_eq!((&SERMON[..at], new.as_str()), ("# The Flood", "\n\nHear the word of the Lord."));
    }

    #[test]
    fn a_suggestion_whose_words_have_changed_no_longer_applies() {
        let mut s = suggestion(Kind::Replace, "It grieved him deeply.", "It grieved him.");
        assert_eq!(standing(SERMON, &s), Standing::Gone);
        assert_eq!(change(SERMON, &s), None);
        s.dismissed = true;
        assert_eq!(standing(SERMON, &s), Standing::Dismissed);
    }

    #[test]
    fn the_standard_is_sent_when_there_is_one_and_only_then() {
        let mut asked = Asked { sermon: "Grace.".into(), reference: "Genesis 6:9-22".into(), words: 1, ..Asked::default() };
        let (system, user) = prompt(&asked);
        assert!(system.contains("has not named a confessional standard"));
        assert!(user.contains("<sermon>\nGrace.\n</sermon>"));
        assert!(!user.contains("<study_notes>") && !user.contains("meant to run to"));

        asked.standard = "Reformed Baptist, 1689 Second London Confession".into();
        asked.goal = Some(3000);
        asked.notes = Some("The ark is a box.".into());
        let (system, user) = prompt(&asked);
        assert!(system.contains("<standard>\nReformed Baptist, 1689 Second London Confession\n</standard>"));
        assert!(user.contains("meant to run to: 3000 words"));
        assert!(user.contains("<study_notes>\nThe ark is a box.\n</study_notes>"));
    }

    #[test]
    fn an_answer_is_gathered_from_the_stream_it_comes_in() {
        let mut told = Told::default();
        let lines = [
            "event: content_block_delta",
            r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hm"}}"#,
            r#"data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"{\"summary\""}}"#,
            r#"data: {"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":":\"Ready.\"}"}}"#,
            r#"data: {"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":9}}"#,
        ];
        let grew: Vec<bool> = lines.iter().map(|l| hear(&mut told, l)).collect();
        assert_eq!(grew, [false, false, true, true, false]);
        assert_eq!(told.stop.as_deref(), Some("end_turn"));
        let read: Analysis = serde_json::from_str(&told.text).expect("an analysis");
        assert_eq!(read.summary, "Ready.");
    }

    #[test]
    fn another_model_taking_over_begins_the_answer_again() {
        let mut told = Told::default();
        hear(&mut told, r#"data: {"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"{\"sum"}}"#);
        hear(&mut told, r#"data: {"type":"content_block_start","index":1,"content_block":{"type":"fallback","from":{"model":"claude-fable-5-2"},"to":{"model":"claude-opus-4-8"}}}"#);
        hear(&mut told, r#"data: {"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":"{}"}}"#);
        assert_eq!(told.text, "{}");
        assert_eq!(told.answered_by.as_deref(), Some("claude-opus-4-8"));
    }

    #[test]
    fn a_refusal_to_answer_is_said_plainly() {
        assert!(refused(401, "{}").contains("key was not accepted"));
        let low = r#"{"type":"error","error":{"type":"invalid_request_error","message":"Your credit balance is too low."}}"#;
        assert_eq!(refused(400, low), "Your credit balance is too low.");
        assert!(refused(529, "").contains("busy"));
    }

    /// Run by hand, with `cargo test -- --ignored`: it goes to Anthropic
    /// with a key that is no key, and is turned away at the door.
    #[test]
    #[ignore]
    fn the_door_is_reached_and_a_bad_key_is_turned_away() {
        let asked = Asked { model: MODELS[0].0.into(), sermon: "Grace.".into(), ..Asked::default() };
        let (again, why) = send_once("not-a-key", &body(&asked), &AtomicBool::new(false), &|_| {}).unwrap_err();
        assert!(!again && why.contains("key was not accepted"), "{why}");
    }

    /// Run by hand as well: it puts a key in the desktop's keyring under a
    /// name of its own, reads it back, and takes it out again.
    #[test]
    #[ignore]
    fn the_keyring_keeps_what_it_is_given() {
        let entry = keyring::Entry::new("omaverse-selftest", "anthropic-api-key").expect("an entry");
        entry.set_password("kept").expect("kept");
        assert_eq!(entry.get_password().expect("read"), "kept");
        entry.delete_credential().expect("removed");
        assert!(entry.get_password().is_err());
    }

    fn talked_over() -> Analysis {
        let mut analysis = Analysis { summary: "Not ready.".into(), ..Analysis::default() };
        analysis.suggestions.push(suggestion(Kind::Replace, "It grieved him to his heart.", "And it grieved him."));
        analysis.remarks.push(Remark {
            area: Area::Doctrine,
            remark: "Impassibility wants guarding here.".into(),
            quote: "It grieved him".into(),
            chat: Vec::new(),
        });
        analysis
    }

    #[test]
    fn a_conversation_is_sent_with_the_sermon_as_it_stands_and_what_was_said() {
        let asked = Asked { model: "m".into(), sermon: SERMON.into(), reference: "Genesis 6".into(), ..Asked::default() };
        let mut analysis = talked_over();
        assert_eq!(talk_body(&asked, &analysis, Item::Suggestion(0)), None, "nothing has been said yet");
        analysis.say(Item::Suggestion(0), Turn { who: Who::You, text: "Too curt.".into(), revised: false });
        let body = talk_body(&asked, &analysis, Item::Suggestion(0)).expect("a request");
        let sent = body["messages"][0]["content"].as_str().unwrap();
        assert!(sent.contains("<sermon>\n# The Flood"));
        assert!(sent.contains("In place of: It grieved him to his heart.\nPut: And it grieved him."));
        assert!(sent.contains("It has not been made in the sermon."));
        assert!(sent.contains("<conversation_so_far>\nPreacher: Too curt.\n</conversation_so_far>"));
        assert!(!sent.contains("Review the sermon."));
        assert_eq!(talk_body(&asked, &analysis, Item::Suggestion(7)), None);
    }

    #[test]
    fn new_wording_for_a_change_becomes_the_change() {
        let mut analysis = talked_over();
        analysis.suggestions[0].dismissed = true;
        let reply: Reply = serde_json::from_str(
            r#"{"reply":"Fair. Try this.","revision":{"kind":"replace","original":"It grieved him to his heart.","replacement":"And it grieved him, to the heart.","reason":"Keeps the weight."}}"#,
        )
        .unwrap();
        assert!(analysis.answer(Item::Suggestion(0), reply));
        let s = &analysis.suggestions[0];
        assert_eq!((s.replacement.as_str(), s.dismissed), ("And it grieved him, to the heart.", false));
        assert_eq!(s.chat, [Turn { who: Who::Claude, text: "Fair. Try this.".into(), revised: true }]);
        assert_eq!(analysis.suggestions.len(), 1);
    }

    #[test]
    fn new_wording_that_comes_of_a_remark_is_a_change_under_its_head() {
        let mut analysis = talked_over();
        let plain: Reply = serde_json::from_str(r#"{"reply":"It stands.","revision":null}"#).unwrap();
        assert!(analysis.answer(Item::Remark(0), plain));
        assert_eq!(analysis.suggestions.len(), 1);
        let reply = Reply {
            reply: "Here is a clause.".into(),
            revision: Some(Revision {
                kind: Kind::InsertAfter,
                original: "It grieved him to his heart.".into(),
                replacement: "Not that God suffers as we do.".into(),
                reason: "Guards it.".into(),
            }),
        };
        assert!(analysis.answer(Item::Remark(0), reply));
        assert_eq!(analysis.suggestions[1].area, Area::Doctrine);
        assert_eq!(analysis.remarks[0].chat.iter().map(|t| t.revised).collect::<Vec<_>>(), [false, true]);
        assert!(!analysis.answer(Item::Remark(9), Reply { reply: String::new(), revision: None }));
    }

    #[test]
    fn a_study_is_sent_as_a_study_and_a_topic_as_having_no_passage() {
        let sermon = Asked { sermon: "Grace.".into(), reference: "Jude 3-4".into(), ..Asked::default() };
        let (_, user) = prompt(&sermon);
        assert!(user.contains("Passage: Jude 3-4") && !user.contains("Kind:"));

        let study = Asked { form: Some("Bible study".into()), ..sermon.clone() };
        let (_, user) = prompt(&study);
        assert!(user.contains("Kind: Bible study. This is not a sermon."));
        assert!(user.contains("Passage: Jude 3-4"));

        let topic = Asked { reference: " ".into(), ..study };
        assert!(prompt(&topic).1.contains("Passage: none in particular"));
    }

    #[test]
    fn an_analysis_is_kept_and_read_back() {
        let dir = std::env::temp_dir().join(format!("omaverse-analysis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut kept = Analysis { summary: "Ready.".into(), model: "claude-fable-5-2".into(), ..Analysis::default() };
        kept.suggestions.push(suggestion(Kind::InsertAfter, "a", "b"));
        kept.remarks.push(Remark { area: Area::Doctrine, remark: "Sound.".into(), quote: String::new(), chat: Vec::new() });
        kept.say(Item::Remark(0), Turn { who: Who::You, text: "Is it?".into(), revised: false });
        save(&dir, &kept).unwrap();
        assert_eq!(load(&dir), Some(kept));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
