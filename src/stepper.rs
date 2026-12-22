//! Working through a passage a word at a time.
//!
//! The sheet shows the whole passage, which is the wrong thing to look at while
//! parsing: one word is being worked out, and eight hundred are on screen. Here
//! there is one word, large, with its neighbours faint either side so it is
//! still a word in a sentence, and beneath it what is to be said of it.
//!
//! The parsing is chosen rather than typed. A part of speech is picked, and
//! then what that part of speech has is asked for; `parsing` knows what
//! follows from what. What is chosen is written into the parsing as it goes,
//! and the parsing can still be typed into, for whatever the choices do not
//! reach.

use crate::interlinear::{Interlinear, Language, Word};
use crate::parsing::{self, Picks};
use gtk4 as gtk;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita as adw;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Called with a word's id, a field's name, and what the field now says.
type OnChange = RefCell<Option<Box<dyn Fn(&str, &str, &str)>>>;

pub struct Stepper {
    pub root: gtk::ScrolledWindow,
    inner: Rc<Inner>,
}

struct Inner {
    words: RefCell<Vec<Word>>,
    language: Cell<Language>,
    rows: RefCell<Vec<String>>,
    at: Cell<usize>,

    place: gtk::Label,
    bar: gtk::ProgressBar,
    /// The verse the word is in, with the word marked.
    context: gtk::Label,
    now: gtk::Label,
    /// At the foot of the card: the parsing as written, the same in words,
    /// and what of it is still to choose.
    summary: gtk::Label,
    /// The fields of the word in hand, made again for each word.
    fields: gtk::Box,
    previous: gtk::Button,
    next: gtk::Button,

    /// The parts of the parsing already settled -- a prefix, say -- and the
    /// answers given for the part being worked on.
    earlier: RefCell<Vec<String>>,
    picks: RefCell<Picks>,
    parse: RefCell<Option<gtk::Entry>>,
    chips: gtk::Box,
    /// Set while the parsing is being written from the choices, so that
    /// writing it is not taken for typing.
    writing: Cell<bool>,
    /// What is said when the parsing is not the text's, and whether it has
    /// been said of this word as it stands: asked again, it gives way.
    verdict: gtk::Label,
    warned: Cell<bool>,
    on_change: OnChange,
}

impl Stepper {
    pub fn new() -> Stepper {
        // How far through, at the right above everything.
        let place = gtk::Label::new(None);
        place.add_css_class("oma-figures");
        place.add_css_class("oma-sub");
        place.set_hexpand(true);
        place.set_halign(gtk::Align::End);
        place.set_ellipsize(gtk::pango::EllipsizeMode::Start);
        let bar = gtk::ProgressBar::new();
        bar.add_css_class("oma-meter");
        bar.add_css_class("cyan");
        bar.set_valign(gtk::Align::Center);
        bar.set_size_request(150, -1);
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        top.append(&place);
        top.append(&bar);

        // The verse the word stands in, and then the word itself, large.
        let context = gtk::Label::new(None);
        context.add_css_class("oma-step-verse");
        context.set_wrap(true);
        context.set_justify(gtk::Justification::Center);
        context.set_margin_top(14);
        context.set_tooltip_text(Some("The verse the word is in. Page Up and Page Down go from word to word"));
        let now = gtk::Label::new(None);
        now.add_css_class("oma-step-word");
        now.set_selectable(true);
        now.set_margin_bottom(10);

        let summary = gtk::Label::new(None);
        summary.set_wrap(true);
        summary.set_xalign(0.0);
        summary.set_margin_top(10);
        summary.add_css_class("oma-step-summary");

        let fields = gtk::Box::new(gtk::Orientation::Vertical, 6);
        fields.add_css_class("oma-card");
        let chips = gtk::Box::new(gtk::Orientation::Vertical, 4);

        let previous = gtk::Button::with_label("Previous");
        previous.add_css_class("oma-plain");
        previous.set_tooltip_text(Some("The word before (Page Up)"));
        let restart = gtk::Button::with_label("Start this word over");
        restart.add_css_class("oma-ghost");
        restart.set_tooltip_text(Some("Clear the parsing chosen for this word, every part of it"));
        let unfinished = gtk::Button::with_label("Next unfinished");
        unfinished.set_tooltip_text(Some("The next word with no gloss or no parsing"));
        unfinished.add_css_class("oma-plain");
        let next = gtk::Button::with_label("Next");
        next.add_css_class("oma-primary");
        next.set_tooltip_text(Some("The word after (Enter)"));
        let steps = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        steps.set_margin_top(14);
        steps.append(&previous);
        steps.append(&restart);
        let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        gap.set_hexpand(true);
        steps.append(&gap);
        steps.append(&unfinished);
        steps.append(&next);

        let verdict = gtk::Label::new(None);
        verdict.add_css_class("oma-step-verdict");
        verdict.set_halign(gtk::Align::Start);
        verdict.set_wrap(true);
        verdict.set_xalign(0.0);
        verdict.set_visible(false);

        let column = gtk::Box::new(gtk::Orientation::Vertical, 6);
        column.add_css_class("oma-stepper");
        column.set_margin_top(18);
        column.set_margin_bottom(32);
        column.set_margin_start(18);
        column.set_margin_end(18);
        column.append(&top);
        column.append(&context);
        column.append(&now);
        column.append(&fields);
        column.append(&steps);

        let clamp = adw::Clamp::builder().maximum_size(760).child(&column).build();
        let root = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&clamp)
            .build();

        let inner = Rc::new(Inner {
            words: RefCell::new(Vec::new()),
            language: Cell::new(Language::Greek),
            rows: RefCell::new(Vec::new()),
            at: Cell::new(0),
            place,
            bar,
            context,
            now,
            summary,
            fields,
            previous: previous.clone(),
            next: next.clone(),
            earlier: RefCell::new(Vec::new()),
            picks: RefCell::new(Vec::new()),
            parse: RefCell::new(None),
            chips,
            writing: Cell::new(false),
            verdict,
            warned: Cell::new(false),
            on_change: RefCell::new(None),
        });

        {
            let me = inner.clone();
            previous.connect_clicked(move |_| me.step(-1));
        }
        {
            let me = inner.clone();
            restart.connect_clicked(move |_| {
                me.earlier.borrow_mut().clear();
                me.picks.borrow_mut().clear();
                me.write_parse();
                let me = me.clone();
                glib::idle_add_local_once(move || me.fill_chips());
            });
        }
        {
            let me = inner.clone();
            next.connect_clicked(move |_| me.done());
        }
        {
            let me = inner.clone();
            unfinished.connect_clicked(move |_| me.next_unfinished());
        }
        {
            // Page Up and Page Down move between words from anywhere, a field
            // included, where the arrows already mean something.
            let me = inner.clone();
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            keys.connect_key_pressed(move |_, key, _, _| {
                match key {
                    gtk4::gdk::Key::Page_Down => me.step(1),
                    gtk4::gdk::Key::Page_Up => me.step(-1),
                    _ => return glib::Propagation::Proceed,
                }
                glib::Propagation::Stop
            });
            root.add_controller(keys);
        }

        Stepper { root, inner }
    }

    /// Take up a sheet at one of its words.
    pub fn show(&self, sheet: &Interlinear, at: usize) {
        *self.inner.words.borrow_mut() = sheet.words.clone();
        *self.inner.rows.borrow_mut() = sheet.rows.clone();
        self.inner.language.set(sheet.language);
        let direction = if sheet.language.right_to_left() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        };
        self.inner.context.set_direction(direction);
        self.inner.load(at.min(sheet.words.len().saturating_sub(1)));
    }

    /// The word in hand.
    pub fn current(&self) -> usize {
        self.inner.at.get()
    }

    /// Called as each field is changed, so nothing typed here waits to be
    /// kept.
    pub fn connect_changed(&self, f: impl Fn(&str, &str, &str) + 'static) {
        *self.inner.on_change.borrow_mut() = Some(Box::new(f));
    }
}

/// The first word with something still to be said of it.
pub fn first_unfinished(words: &[Word], from: usize) -> Option<usize> {
    let bare = |w: &Word| w.gloss.is_none() || w.parse.is_none();
    (from..words.len()).find(|n| bare(&words[*n]))
}

impl Inner {
    /// The word is done: go on, if its parsing is the text's. If it is not,
    /// say so, and what to look at; asked a second time, go on anyway.
    fn done(self: &Rc<Self>) {
        let wrong = {
            let words = self.words.borrow();
            words.get(self.at.get()).and_then(|word| {
                let mine = word.parse.as_deref().unwrap_or("").trim();
                let key = word.key("parse")?;
                if mine.is_empty() {
                    return None;
                }
                parsing::differs(self.language.get(), mine, key)
            })
        };
        let Some(wrong) = wrong else { return self.step(1) };
        if self.warned.replace(true) {
            return self.step(1);
        }
        let look = match wrong.as_slice() {
            [] => String::new(),
            // With the wrong part of speech the rest is beside the point.
            many if many.contains(&"Part of speech") => " Look again at the part of speech.".to_string(),
            [one] => format!(" Look again at {}.", one.to_lowercase()),
            many => {
                let names: Vec<String> = many.iter().map(|n| n.to_lowercase()).collect();
                let (last, rest) = names.split_last().expect("more than one");
                format!(" Look again at {} and {last}.", rest.join(", "))
            }
        };
        self.verdict.set_text(&format!("That is not how the text is parsed.{look}"));
        self.verdict.set_visible(true);
        self.next.set_label("Go on anyway");
    }

    /// Nothing has been said against the word as it now stands.
    fn forgive(&self) {
        self.warned.set(false);
        self.verdict.set_visible(false);
        self.next.set_label("Next");
    }

    fn step(self: &Rc<Self>, by: isize) {
        let to = self.at.get() as isize + by;
        if to >= 0 && (to as usize) < self.words.borrow().len() {
            self.load(to as usize);
        }
    }

    fn next_unfinished(self: &Rc<Self>) {
        let found = {
            let words = self.words.borrow();
            first_unfinished(&words, self.at.get() + 1).or_else(|| first_unfinished(&words, 0))
        };
        if let Some(at) = found {
            self.load(at);
        }
    }

    /// Show one word: itself, its neighbours, and its fields.
    fn load(self: &Rc<Self>, at: usize) {
        self.at.set(at);
        self.forgive();
        // The dictionary form is looked up, not worked out: it is filled in
        // from the key the first time the word is come to.
        let filled = {
            let mut words = self.words.borrow_mut();
            words.get_mut(at).and_then(|word| {
                let key = word.key("lemma")?.to_string();
                if word.lemma.as_deref().unwrap_or("").trim().is_empty() {
                    word.set_field("lemma", &key);
                    Some((word.id.clone(), key))
                } else {
                    None
                }
            })
        };
        if let Some((id, key)) = filled {
            if let Some(f) = self.on_change.borrow().as_ref() {
                f(&id, "lemma", &key);
            }
        }
        let (word, count, verse_markup) = {
            let words = self.words.borrow();
            let Some(word) = words.get(at).cloned() else { return };
            // The words of the same verse, or where the sheet has no verses
            // the few either side.
            let near: Vec<usize> = match &word.verse {
                Some(verse) => (0..words.len()).filter(|n| words[*n].verse.as_ref() == Some(verse)).collect(),
                None => (at.saturating_sub(6)..(at + 7).min(words.len())).collect(),
            };
            let markup: Vec<String> = near
                .iter()
                .map(|n| {
                    let text = glib::markup_escape_text(&words[*n].text).to_string();
                    match *n == at {
                        true => format!("<span weight='bold' underline='single'>{text}</span>"),
                        false => format!("<span alpha='78%'>{text}</span>"),
                    }
                })
                .collect();
            (word, words.len(), markup.join(" "))
        };

        let verse = word.verse.as_deref().map(|v| format!(" · {v}")).unwrap_or_default();
        self.place.set_text(&format!("Word {} of {count}{verse}", at + 1));
        self.bar.set_fraction((at + 1) as f64 / count.max(1) as f64);
        self.now.set_text(&word.text);
        self.context.set_markup(&verse_markup);
        self.previous.set_sensitive(at > 0);

        // What is kept from word to word is taken out of the old card first.
        for kept in [self.verdict.upcast_ref::<gtk::Widget>(), self.chips.upcast_ref(), self.summary.upcast_ref()] {
            if let Some(parent) = kept.parent().and_downcast::<gtk::Box>() {
                parent.remove(kept);
            }
        }
        while let Some(child) = self.fields.first_child() {
            self.fields.remove(&child);
        }
        *self.parse.borrow_mut() = None;

        // Gloss, parsing and dictionary form are always asked; after them,
        // whatever else the sheet shows.
        let mut names: Vec<String> = ["gloss", "parse", "lemma"].map(String::from).to_vec();
        for row in self.rows.borrow().iter() {
            if !names.contains(row) {
                names.push(row.clone());
            }
        }
        let mut first: Option<gtk::Entry> = None;
        // The gloss and the dictionary form side by side, and the rest under.
        let pair = gtk::Box::new(gtk::Orientation::Horizontal, 14);
        pair.set_homogeneous(true);
        self.fields.append(&pair);
        for name in names {
            let cell = gtk::Box::new(gtk::Orientation::Vertical, 4);
            if name == "gloss" || name == "lemma" {
                pair.append(&cell);
            } else {
                self.fields.append(&cell);
            }
            let caption = gtk::Label::new(Some(&caption_for(&name)));
            caption.add_css_class("oma-eyebrow");
            caption.set_halign(gtk::Align::Start);
            caption.set_margin_top(4);
            cell.append(&caption);

            let entry = gtk::Entry::builder()
                .text(word.field(&name).unwrap_or(""))
                .hexpand(true)
                .build();
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            line.append(&entry);
            cell.append(&line);

            // The dictionary form is there already, and out of sight until
            // it is asked for, so that it can be thought of first.
            if name == "lemma" && word.key("lemma").is_some() {
                entry.set_visible(false);
                let hidden = gtk::Label::new(Some("Filled in from the text"));
                hidden.add_css_class("oma-sub");
                hidden.set_halign(gtk::Align::Start);
                hidden.set_hexpand(true);
                line.prepend(&hidden);
                let reveal = gtk::Button::builder()
                    .icon_name("view-reveal-symbolic")
                    .tooltip_text("Show or hide the dictionary form")
                    .build();
                reveal.add_css_class("flat");
                reveal.set_focus_on_click(false);
                line.append(&reveal);
                let shown = entry.clone();
                reveal.connect_clicked(move |_| {
                    let show = hidden.is_visible();
                    shown.set_visible(show);
                    hidden.set_visible(!show);
                });
            } else if let Some(answer) = word.key(&name) {
                // The sheet knows the answer. It is shown when asked for, one
                // field at a time, and is out of sight again at the next word.
                let said = gtk::Label::new(Some(answer));
                said.add_css_class("oma-key");
                said.set_halign(gtk::Align::Start);
                said.set_wrap(true);
                said.set_xalign(0.0);
                said.set_selectable(true);
                said.set_visible(false);
                let reveal = gtk::Button::builder()
                    .icon_name("view-reveal-symbolic")
                    .tooltip_text("Show the answer")
                    .build();
                reveal.add_css_class("flat");
                line.append(&reveal);
                cell.append(&said);
                reveal.connect_clicked(move |_| said.set_visible(!said.is_visible()));
            }

            {
                let (me, name, id) = (self.clone(), name.clone(), word.id.clone());
                entry.connect_changed(move |entry| {
                    let value = entry.text();
                    if let Some(word) = me.words.borrow_mut().get_mut(me.at.get()) {
                        word.set_field(&name, &value);
                    }
                    if let Some(f) = me.on_change.borrow().as_ref() {
                        f(&id, &name, &value);
                    }
                    if name == "parse" {
                        me.forgive();
                    }
                    // A parsing typed into is read again for what was chosen.
                    if name == "parse" && !me.writing.get() {
                        me.read_parse(&value);
                        me.fill_chips();
                    }
                });
            }
            {
                let me = self.clone();
                entry.connect_activate(move |_| me.done());
            }

            if name == "parse" {
                *self.parse.borrow_mut() = Some(entry.clone());
                // What is said of the parsing goes under it, where it is
                // being looked at.
                cell.append(&self.verdict);
                cell.append(&self.chips);
                cell.append(&self.summary);
                self.read_parse(word.parse.as_deref().unwrap_or(""));
                self.fill_chips();
            }
            if first.is_none() {
                first = Some(entry);
            }
        }

        if let Some(entry) = first {
            glib::idle_add_local_once(move || {
                entry.grab_focus();
            });
        }
    }

    /// Work out from a parsing what was chosen. The last part is the one
    /// being worked on; the parts before it are settled.
    fn read_parse(&self, text: &str) {
        let mut parts: Vec<String> =
            text.split(" + ").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
        let picks = parts.last().and_then(|last| parsing::read(self.language.get(), last));
        if picks.is_some() {
            parts.pop();
        }
        *self.picks.borrow_mut() = picks.unwrap_or_default();
        *self.earlier.borrow_mut() = parts;
    }

    /// Write the parsing from what has been chosen.
    fn write_parse(&self) {
        let mut parts = self.earlier.borrow().clone();
        let now = parsing::spell(self.language.get(), &self.picks.borrow());
        if !now.is_empty() {
            parts.push(now);
        }
        if let Some(entry) = self.parse.borrow().as_ref() {
            self.writing.set(true);
            entry.set_text(&parts.join(" + "));
            self.writing.set(false);
        }
    }

    /// Lay out the questions there are to ask, with what has been answered
    /// marked.
    fn fill_chips(self: &Rc<Self>) {
        while let Some(child) = self.chips.first_child() {
            self.chips.remove(&child);
        }
        let language = self.language.get();
        if language == Language::Other {
            return;
        }
        let picks = self.picks.borrow().clone();
        self.say_summary();
        for group in parsing::groups(language, &picks) {
            let caption = gtk::Label::new(Some(group.name));
            caption.add_css_class("oma-step-ask");
            caption.set_halign(gtk::Align::Start);
            caption.set_margin_top(6);
            self.chips.append(&caption);

            let chosen = picks.iter().find(|(n, _)| *n == group.name).map(|(_, say)| *say);
            let flow = gtk::FlowBox::builder()
                .selection_mode(gtk::SelectionMode::None)
                .max_children_per_line(12)
                .min_children_per_line(if chosen.is_some() && group.name == "Part of speech" { 1 } else { 3 })
                .halign(gtk::Align::Start)
                .column_spacing(4)
                .row_spacing(4)
                .homogeneous(false)
                .build();
            for choice in group.choices {
                // Once the part of speech is settled the rest of them only
                // push what follows off the screen. The one chosen stays, and
                // choosing it again brings the others back.
                if group.name == "Part of speech" && chosen.is_some_and(|c| c != choice.say) {
                    continue;
                }
                let chip = gtk::ToggleButton::with_label(choice.label);
                chip.set_active(chosen == Some(choice.say));
                chip.set_focus_on_click(false);
                chip.add_css_class("oma-chip-pick");
                let (me, name, say) = (self.clone(), group.name, choice.say);
                chip.connect_clicked(move |_| {
                    parsing::choose(me.language.get(), &mut me.picks.borrow_mut(), name, say);
                    me.write_parse();
                    // The chips are made again, this one among them, so wait
                    // until it has finished being clicked.
                    let me = me.clone();
                    glib::idle_add_local_once(move || me.fill_chips());
                });
                flow.insert(&chip, -1);
            }
            self.chips.append(&flow);
        }

        // A word can be more than one thing -- a preposition and its noun,
        // a verb and its suffix -- and each is parsed in turn.
        let more = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        more.set_margin_top(8);
        let another = gtk::Button::with_label("+ Another part");
        another.set_tooltip_text(Some(
            "Keep what is chosen and parse another part of the same word, as for a prefix or a suffix",
        ));
        another.set_sensitive(!picks.is_empty());
        another.add_css_class("flat");
        another.set_focus_on_click(false);
        more.append(&another);
        self.chips.append(&more);
        {
            let me = self.clone();
            another.connect_clicked(move |_| {
                let done = parsing::spell(me.language.get(), &me.picks.borrow());
                if !done.is_empty() {
                    me.earlier.borrow_mut().push(done);
                }
                me.picks.borrow_mut().clear();
                let me = me.clone();
                glib::idle_add_local_once(move || me.fill_chips());
            });
        }
    }

    /// The parsing as it is written, the same in words, and what there is
    /// still to choose.
    fn say_summary(&self) {
        let language = self.language.get();
        let picks = self.picks.borrow();
        let code = parsing::spell(language, &picks);
        if language == Language::Other || (code.is_empty() && self.earlier.borrow().is_empty()) {
            self.summary.set_visible(false);
            return;
        }
        let escape = |text: &str| glib::markup_escape_text(text).to_string();
        let mut parts = self.earlier.borrow().clone();
        if !code.is_empty() {
            parts.push(code.clone());
        }
        let mut said = format!("<tt>{}</tt>", escape(&parts.join(" + ")));
        if let Some(words) = parsing::in_words(language, &code) {
            said.push_str(&format!("   {}", escape(&words)));
        }
        let left: Vec<String> = parsing::groups(language, &picks)
            .iter()
            .filter(|group| !picks.iter().any(|(name, _)| *name == group.name))
            .map(|group| group.name.to_lowercase())
            .collect();
        if !picks.is_empty() && !left.is_empty() {
            said.push_str(&format!(
                "   <span weight='bold' foreground='{}'>{} still to choose</span>",
                self.amber(),
                escape(&left.join(", "))
            ));
        }
        self.summary.set_markup(&said);
        self.summary.set_visible(true);
    }

    /// The theme's amber, as markup wants it.
    fn amber(&self) -> String {
        #[allow(deprecated)]
        let found = self.summary.style_context().lookup_color("oma_amber");
        match found {
            Some(c) => format!(
                "#{:02x}{:02x}{:02x}",
                (c.red() * 255.0) as u8,
                (c.green() * 255.0) as u8,
                (c.blue() * 255.0) as u8
            ),
            None => "#b58900".to_string(),
        }
    }
}

/// What a field is called above its box.
fn caption_for(name: &str) -> String {
    match name {
        "gloss" => "GLOSS".into(),
        "parse" => "PARSING".into(),
        "lemma" => "DICTIONARY FORM".into(),
        other => other.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_unfinished_word_lacks_a_gloss_or_a_parsing() {
        let mut words: Vec<Word> = (1..=4).map(|n| Word::new(format!("w{n}"), "λόγος")).collect();
        words[0].gloss = Some("word".into());
        words[0].parse = Some("noun nom sg masc".into());
        words[1].gloss = Some("word".into());
        words[3].parse = Some("noun".into());
        assert_eq!(first_unfinished(&words, 0), Some(1), "glossed but not parsed");
        assert_eq!(first_unfinished(&words, 2), Some(2));
        words[1].parse = Some("noun".into());
        words[2] = words[0].clone();
        words[3].gloss = Some("word".into());
        assert_eq!(first_unfinished(&words, 0), None, "nothing left to do");
    }
}
