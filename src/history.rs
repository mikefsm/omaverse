//! The history of an outline, for undo and redo.
//!
//! The text view's own history cannot be used for an outline. Closing a
//! toggle lifts its section out of the buffer and restructuring rewrites the
//! buffer whole, and the view forgets everything it knew each time either
//! happens. So the history is kept here instead, as the whole text of the
//! document at each step: an outline is small, and nothing done to the buffer
//! can lose it.

use std::collections::HashSet;
use std::time::{Duration, Instant};

/// How many steps back are kept.
const STEPS: usize = 300;
/// Changes closer together than this are one step: a burst of typing is
/// taken back together.
const PAUSE: Duration = Duration::from_millis(900);

/// The document at one moment: all of its text, and which toggles were shut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    pub text: String,
    pub collapsed: HashSet<String>,
}

pub struct History {
    back: Vec<Moment>,
    forward: Vec<Moment>,
    now: Moment,
    /// When the document last changed, if that change may still be added to.
    typing: Option<Instant>,
}

impl History {
    pub fn new(now: Moment) -> History {
        History { back: Vec::new(), forward: Vec::new(), now, typing: None }
    }

    /// The document is now this. `whole` says the change is a step by
    /// itself, a section moved or removed, and not typing to be gathered up.
    pub fn note(&mut self, moment: Moment, whole: bool, at: Instant) {
        if moment.text == self.now.text {
            // Only toggles opened or shut: remembered, but not a step.
            self.now.collapsed = moment.collapsed;
            return;
        }
        let gathered = !whole && self.typing.is_some_and(|last| at.duration_since(last) < PAUSE);
        let was = std::mem::replace(&mut self.now, moment);
        if !gathered {
            self.back.push(was);
            if self.back.len() > STEPS {
                self.back.remove(0);
            }
        }
        self.forward.clear();
        self.typing = (!whole).then_some(at);
    }

    /// Step back: the document to return to.
    pub fn undo(&mut self) -> Option<Moment> {
        let then = self.back.pop()?;
        self.forward.push(std::mem::replace(&mut self.now, then.clone()));
        self.typing = None;
        Some(then)
    }

    pub fn redo(&mut self) -> Option<Moment> {
        let then = self.forward.pop()?;
        self.back.push(std::mem::replace(&mut self.now, then.clone()));
        self.typing = None;
        Some(then)
    }
}

/// The one change that turns `a` into `b`: the characters of `a` to take
/// out, from and to, and what goes in their place. Only what differs is
/// touched, so the page around it stays as it is and where it is.
pub fn change(a: &str, b: &str) -> (usize, usize, String) {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let most = a.len().min(b.len()) - head;
    let tail = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(x, y)| x == y).count();
    (head, a.len() - tail, b[head..b.len() - tail].iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(text: &str) -> Moment {
        Moment { text: text.to_string(), collapsed: HashSet::new() }
    }

    #[test]
    fn typing_is_gathered_and_a_pause_ends_the_step() {
        let start = Instant::now();
        let mut h = History::new(moment(""));
        h.note(moment("a"), false, start);
        h.note(moment("ab"), false, start + Duration::from_millis(200));
        h.note(moment("abc"), false, start + Duration::from_millis(400));
        h.note(moment("abc d"), false, start + Duration::from_secs(5));
        assert_eq!(h.undo().unwrap().text, "abc");
        assert_eq!(h.undo().unwrap().text, "");
        assert!(h.undo().is_none());
        assert_eq!(h.redo().unwrap().text, "abc");
        assert_eq!(h.redo().unwrap().text, "abc d");
        assert!(h.redo().is_none());
    }

    #[test]
    fn a_whole_change_is_a_step_of_its_own() {
        let start = Instant::now();
        let mut h = History::new(moment("# A\n# B\n"));
        h.note(moment("# A\n## B\n"), true, start);
        h.note(moment("# A\n### B\n"), true, start + Duration::from_millis(50));
        // Typing straight after is not gathered into the move before it.
        h.note(moment("# A\n### Bx\n"), false, start + Duration::from_millis(100));
        assert_eq!(h.undo().unwrap().text, "# A\n### B\n");
        assert_eq!(h.undo().unwrap().text, "# A\n## B\n");
        assert_eq!(h.undo().unwrap().text, "# A\n# B\n");
    }

    #[test]
    fn a_new_change_forgets_what_was_undone_and_toggles_are_no_step() {
        let start = Instant::now();
        let mut h = History::new(moment("a"));
        h.note(moment("b"), true, start);
        h.undo();
        h.note(moment("c"), true, start);
        assert!(h.redo().is_none());
        let mut shut = moment("c");
        shut.collapsed.insert("0".to_string());
        h.note(shut, true, start);
        assert_eq!(h.undo().unwrap().text, "a");
        // Going forward again, the toggle is shut as it was left.
        assert!(h.redo().unwrap().collapsed.contains("0"));
    }

    #[test]
    fn only_what_differs_is_changed() {
        assert_eq!(change("one two three", "one ten three"), (5, 7, "en".to_string()));
        assert_eq!(change("αβγ", "αγ"), (1, 2, String::new()));
        assert_eq!(change("ab", "aXb"), (1, 1, "X".to_string()));
        // A repeat is not counted from both ends.
        assert_eq!(change("aa", "a"), (1, 2, String::new()));
        assert_eq!(change("same", "same"), (4, 4, String::new()));
        assert_eq!(change("", "new"), (0, 0, "new".to_string()));
    }
}
