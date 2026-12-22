//! The interlinear surface: every word a separate element, with its annotations
//! stacked beneath it.
//!
//! A text view will not do here: each word has to be its own thing that can be
//! clicked and annotated. A grid will not do either, because a grid gives every
//! word the room the longest one needs. So the words are set as a printed
//! interlinear sets them: each as wide as itself and what is written under it,
//! one after another until the line is full, then the next line.

use crate::interlinear::Interlinear;
use gtk4 as gtk;
use gtk4::glib;
use gtk4::pango;
use gtk4::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Called with a word's id.
type OnWord = Rc<RefCell<Option<Box<dyn Fn(String)>>>>;

pub struct WordGrid {
    pub root: gtk::ScrolledWindow,
    /// The lines of the passage, one box to a line.
    lines: gtk::Box,
    /// Every word, in order: the button it is, and how wide it wants to be.
    cells: Rc<RefCell<Vec<(gtk::Button, i32)>>>,
    /// Word ids in the order they were laid out.
    ids: Rc<RefCell<Vec<String>>>,
    /// Where each line ends, so the words are only moved when that changes.
    breaks: Rc<RefCell<Vec<usize>>>,
    rtl: Rc<Cell<bool>>,
    on_activate: OnWord,
}

/// Room left either side of the passage, and between one word and the next.
const MARGIN: i32 = 24;
const GAP: i32 = 4;

impl WordGrid {
    pub fn new() -> WordGrid {
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 10);
        lines.set_margin_top(20);
        lines.set_margin_bottom(40);
        lines.set_margin_start(MARGIN);
        lines.set_margin_end(MARGIN);
        lines.set_valign(gtk::Align::Start);

        let root = gtk::ScrolledWindow::builder()
            // The passage is fitted to the window, never the window to the
            // passage: with no bar and no say, a long line cannot hold the
            // window open.
            .hscrollbar_policy(gtk::PolicyType::External)
            .vexpand(true)
            .child(&lines)
            .build();

        let grid = WordGrid {
            root,
            lines,
            cells: Rc::new(RefCell::new(Vec::new())),
            ids: Rc::new(RefCell::new(Vec::new())),
            breaks: Rc::new(RefCell::new(Vec::new())),
            rtl: Rc::new(Cell::new(false)),
            on_activate: Rc::new(RefCell::new(None)),
        };

        // The lines are made again whenever the window is a different width.
        let reflow = grid.reflower();
        grid.root.hadjustment().connect_page_size_notify(move |_| reflow());
        grid
    }

    /// Break the words into lines that fit the width there is, as text is
    /// broken: each word takes the room it needs and no more, and a line ends
    /// when the next word would not fit.
    fn reflower(&self) -> impl Fn() + 'static {
        let (root, lines) = (self.root.clone(), self.lines.clone());
        let (cells, breaks, rtl) = (self.cells.clone(), self.breaks.clone(), self.rtl.clone());
        move || {
            let room = root.hadjustment().page_size() as i32 - 2 * MARGIN;
            if room <= 0 {
                return;
            }
            let cells = cells.borrow();
            let mut ends = Vec::new();
            let mut used = 0;
            for (n, (_, width)) in cells.iter().enumerate() {
                if used > 0 && used + GAP + width > room {
                    ends.push(n);
                    used = 0;
                }
                used += if used > 0 { GAP + width } else { *width };
            }
            ends.push(cells.len());
            if *breaks.borrow() == ends && lines.first_child().is_some() {
                return;
            }

            // Whichever word the keyboard is on keeps it.
            let focused = cells.iter().position(|(cell, _)| cell.has_focus());
            while let Some(line) = lines.first_child() {
                let line = line.downcast::<gtk::Box>().expect("a line is a box");
                while let Some(cell) = line.first_child() {
                    line.remove(&cell);
                }
                lines.remove(&line);
            }
            let direction =
                if rtl.get() { gtk::TextDirection::Rtl } else { gtk::TextDirection::Ltr };
            let mut from = 0;
            for end in &ends {
                let line = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
                // Hebrew runs right to left, which is a property of the line
                // rather than of any word in it.
                line.set_direction(direction);
                line.set_halign(gtk::Align::Start);
                for (cell, _) in &cells[from..*end] {
                    line.append(cell);
                }
                lines.append(&line);
                from = *end;
            }
            *breaks.borrow_mut() = ends;
            if let Some((cell, _)) = focused.and_then(|at| cells.get(at)) {
                cell.grab_focus();
            }
        }
    }

    /// Lay out a sheet: the words running on as text does, each with what has
    /// been written about it close beneath.
    pub fn show(&self, sheet: &Interlinear) {
        while let Some(line) = self.lines.first_child() {
            if let Some(line) = line.downcast_ref::<gtk::Box>() {
                while let Some(cell) = line.first_child() {
                    line.remove(&cell);
                }
            }
            self.lines.remove(&line);
        }
        self.breaks.borrow_mut().clear();
        self.rtl.set(sheet.language.right_to_left());
        let direction = if sheet.language.right_to_left() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        };
        self.lines.set_direction(direction);

        let mut ids = Vec::new();
        let mut cells = Vec::new();
        // A sheet filled in from a text knows its verses, and marks where
        // each begins. The line is kept on every word so the words stay level.
        let versed = sheet.words.iter().any(|w| w.verse.is_some());
        let mut last: Option<&str> = None;
        for word in &sheet.words {
            let column = gtk::Box::new(gtk::Orientation::Vertical, 0);

            if versed {
                let verse = word.verse.as_deref();
                let begins = verse.is_some() && verse != last;
                // The chapter is given where it changes, and at the start.
                let mark = match (begins, verse, last) {
                    (true, Some(now), Some(before))
                        if now.split(':').next() == before.split(':').next() =>
                    {
                        now.split(':').nth(1).unwrap_or(now)
                    }
                    (true, Some(now), _) => now,
                    _ => "",
                };
                let number = gtk::Label::new(Some(mark));
                number.add_css_class("oma-verse");
                if !mark.is_empty() {
                    number.add_css_class("oma-badge");
                }
                number.set_halign(gtk::Align::Start);
                // The number sits where the verse begins: on the right in Hebrew.
                number.set_direction(direction);
                column.append(&number);
                if verse.is_some() {
                    last = verse;
                }
            }

            let text = gtk::Label::new(Some(&word.text));
            text.add_css_class("oma-word");
            text.set_halign(gtk::Align::Center);
            column.append(&text);

            // One row per annotation the sheet asks for, in order. A row with
            // nothing in it still takes its line, so the rows of one word are
            // level with the rows of the next.
            for row in &sheet.rows {
                let value = word.field(row).unwrap_or("");
                let label = gtk::Label::new(Some(value));
                label.add_css_class("oma-annot");
                // The gloss and the parsing are each set in their own way,
                // and a row not yet written is a line waiting to be.
                if row == "gloss" || row == "parse" {
                    label.add_css_class(row);
                }
                if value.is_empty() {
                    label.add_css_class("oma-blank");
                }
                label.set_halign(gtk::Align::Center);
                label.set_ellipsize(pango::EllipsizeMode::End);
                label.set_max_width_chars(22);
                label.set_tooltip_text((!value.is_empty()).then_some(value));
                column.append(&label);
            }

            let cell = gtk::Button::new();
            cell.set_child(Some(&column));
            cell.add_css_class("flat");
            cell.add_css_class("oma-cell");
            let (on_activate, id) = (self.on_activate.clone(), word.id.clone());
            cell.connect_clicked(move |_| {
                if let Some(f) = on_activate.borrow().as_ref() {
                    f(id.clone());
                }
            });
            let (_, width, _, _) = cell.measure(gtk::Orientation::Horizontal, -1);
            cells.push((cell, width));
            ids.push(word.id.clone());
        }
        *self.ids.borrow_mut() = ids;
        *self.cells.borrow_mut() = cells;
        (self.reflower())();
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.ids.borrow().iter().position(|w| w == id)
    }

    /// Put the keyboard on a word, so working through a passage never needs the
    /// mouse.
    pub fn focus_word(&self, index: usize) {
        if let Some((cell, _)) = self.cells.borrow().get(index) {
            cell.grab_focus();
        }
    }

    /// The word the keyboard is on.
    pub fn focused(&self) -> Option<usize> {
        self.cells.borrow().iter().position(|(cell, _)| cell.has_focus())
    }

    /// Delete and Backspace remove the word the keyboard is on, so a run of
    /// verse numbers can be cleared without reaching for the mouse.
    pub fn connect_delete(&self, f: impl Fn(String) + 'static) {
        let (ids, cells) = (self.ids.clone(), self.cells.clone());
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key != gtk4::gdk::Key::Delete && key != gtk4::gdk::Key::BackSpace {
                return glib::Propagation::Proceed;
            }
            let at = cells.borrow().iter().position(|(cell, _)| cell.has_focus());
            let id = at.and_then(|at| ids.borrow().get(at).cloned());
            match id {
                Some(id) => {
                    f(id);
                    glib::Propagation::Stop
                }
                None => glib::Propagation::Proceed,
            }
        });
        self.lines.add_controller(keys);
    }

    pub fn connect_activated(&self, f: impl Fn(String) + 'static) {
        *self.on_activate.borrow_mut() = Some(Box::new(f));
    }

    /// Where a word sits on screen, for anchoring a popover to it.
    pub fn rect_for(&self, index: usize) -> Option<gtk4::gdk::Rectangle> {
        let cells = self.cells.borrow();
        let (cell, _) = cells.get(index)?;
        let bounds = cell.compute_bounds(&self.root)?;
        Some(gtk4::gdk::Rectangle::new(
            bounds.x() as i32,
            bounds.y() as i32,
            bounds.width() as i32,
            bounds.height() as i32,
        ))
    }
}
