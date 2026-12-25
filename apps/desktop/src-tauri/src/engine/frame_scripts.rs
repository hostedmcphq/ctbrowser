//! Which script of one kind a WebView2 tab has in its frames (windows.rs). WebView2 adds a script
//! some time after it is asked to and takes one off at once, so the one before goes only when the
//! new one is in: no page loads without both.

use std::sync::atomic::{AtomicU64, Ordering};

/// Counted over all tabs: the answer to a view that closed must not count for the one that took its
/// place, which gives its scripts the same ids.
static TURN: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct Held {
    /// The script wanted, empty for none.
    source: String,
    /// The scripts on their way, by turn.
    coming: Vec<(u64, String)>,
    /// The scripts that are in, by the id WebView2 gave them: the one wanted or, until that is in,
    /// those it takes the place of.
    ids: Vec<(String, String)>,
}

/// What to do for the script wanted.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// The scripts to take off now.
    pub remove: Vec<String>,
    /// The turn to add the source under (`added`); `None` when there is nothing to add.
    pub add: Option<u64>,
}

impl Held {
    /// `source` is the script wanted from now on, empty for none.
    pub fn want(&mut self, source: &str) -> Change {
        self.source = source.to_string();
        let mut change = Change::default();
        if source.is_empty() || self.is_in() {
            change.remove = self.take_others();
        } else if !self.coming.iter().any(|(_, s)| s == source) {
            let turn = TURN.fetch_add(1, Ordering::Relaxed);
            self.coming.push((turn, source.to_string()));
            change.add = Some(turn);
        }
        change
    }

    /// The script of `turn` is in, as `id`: the scripts to take off now.
    pub fn added(&mut self, turn: u64, id: String) -> Vec<String> {
        let Some(at) = self.coming.iter().position(|(t, _)| *t == turn) else {
            return vec![id];
        };
        let (_, source) = self.coming.remove(at);
        if self.source.is_empty() || self.is_in() {
            return vec![id];
        }
        self.ids.push((id, source));
        if self.is_in() {
            self.take_others()
        } else {
            // Another one is on its way: this one stays until that is in.
            Vec::new()
        }
    }

    /// A script is on its way: a page that starts now has the one before, or none.
    #[cfg_attr(not(windows), allow(dead_code))] // Only Windows keeps its scripts this way.
    pub fn waiting(&self) -> bool {
        !self.coming.is_empty()
    }

    fn is_in(&self) -> bool {
        self.ids.iter().any(|(_, s)| *s == self.source)
    }

    fn take_others(&mut self) -> Vec<String> {
        let (stay, go) = std::mem::take(&mut self.ids)
            .into_iter()
            .partition(|(_, s)| *s == self.source);
        self.ids = stay;
        go.into_iter().map(|(id, _)| id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wants `source`, which is not there and not on its way either.
    fn add(held: &mut Held, source: &str) -> u64 {
        let change = held.want(source);
        assert!(change.remove.is_empty(), "{change:?}");
        change.add.expect("a script to add")
    }

    fn gone(ids: &[&str]) -> Change {
        Change {
            remove: ids.iter().map(|id| id.to_string()).collect(),
            add: None,
        }
    }

    #[test]
    fn the_script_before_goes_when_the_new_one_is_in() {
        let mut held = Held::default();
        assert_eq!(held.want(""), gone(&[]));
        let a = add(&mut held, "a");
        assert!(held.added(a, "1".into()).is_empty());
        assert_eq!(held.want("a"), gone(&[]));
        let b = add(&mut held, "b");
        assert_eq!(held.added(b, "2".into()), ["1"]);
        assert_eq!(held.want("b"), gone(&[]));
    }

    #[test]
    fn none_wanted_takes_it_off_at_once_even_one_on_its_way() {
        let mut held = Held::default();
        let a = add(&mut held, "a");
        held.added(a, "1".into());
        assert_eq!(held.want(""), gone(&["1"]));
        let late = add(&mut held, "a");
        assert_eq!(held.want(""), gone(&[]));
        assert_eq!(held.added(late, "2".into()), ["2"]);
    }

    #[test]
    fn one_that_was_overtaken_stays_until_the_newest_is_in() {
        let mut held = Held::default();
        let a = add(&mut held, "a");
        held.added(a, "1".into());
        let b = add(&mut held, "b");
        let c = add(&mut held, "c");
        assert!(held.added(b, "2".into()).is_empty());
        assert_eq!(held.added(c, "3".into()), ["1", "2"]);
    }

    #[test]
    fn off_and_on_again_never_puts_it_in_twice() {
        // Before WebView2 answered the first time: that one is for both.
        let mut held = Held::default();
        let a = add(&mut held, "a");
        assert_eq!(held.want(""), gone(&[]));
        assert_eq!(held.want("a"), gone(&[]));
        assert!(held.added(a, "1".into()).is_empty());
        assert_eq!(held.want(""), gone(&["1"]));
        // Back to the one that is in, while another is on its way.
        let mut held = Held::default();
        let a = add(&mut held, "a");
        held.added(a, "1".into());
        let b = add(&mut held, "b");
        assert_eq!(held.want("a"), gone(&[]));
        assert_eq!(held.added(b, "2".into()), ["2"]);
        assert_eq!(held.want(""), gone(&["1"]));
    }

    #[test]
    fn a_late_answer_to_a_closed_view_touches_nothing() {
        let mut old = Held::default();
        let late = add(&mut old, "a");
        // The tab slept and woke: its new view has an id "1" of its own.
        let mut held = Held::default();
        let a = add(&mut held, "a");
        assert_eq!(held.added(late, "1".into()), ["1"]);
        assert!(held.added(a, "1".into()).is_empty());
        assert_eq!(held.want(""), gone(&["1"]));
    }
}
