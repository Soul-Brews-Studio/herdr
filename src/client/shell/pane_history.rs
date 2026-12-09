//! Browser-style pane history: `pane_back` / `pane_forward` walk the panes you focused, in order,
//! like a browser's back and forward. `last_pane` still flips between the two most recent.
//!
//! Every focus change is a visit. A visit made by `back`/`forward` itself moves the cursor and is
//! not recorded again; any other visit cuts the forward part off, as a browser does after a click.
//! Panes that are gone are skipped, never focused.
//!
//! A run of workspace steps (`next_workspace` / `previous_workspace`, shift + side button on Nat's
//! mouse) is one *walk*, like Cmd+Tab: the spaces passed on the way are not remembered, only where
//! the walk started and where it landed. The terminal never says when Shift is released (LinearMouse
//! sends a bare F-key), so a walk ends on any other action, or after `WALK_SETTLE` with no step.

use std::time::{Duration, Instant};

const LIMIT: usize = 100;
pub(super) const WALK_SETTLE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Walk {
    origin: String,
    origin_index: usize,
    last_step: Instant,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct PaneHistory {
    stack: Vec<String>,
    cursor: usize,
    /// The pane `back`/`forward` asked the server to focus; its visit only confirms the move.
    pending: Option<String>,
    walk: Option<Walk>,
}

impl PaneHistory {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Every keybinding action passes here first. `step` = a workspace step; `focused` = the pane in
    /// focus before the action runs.
    pub(super) fn note_action(&mut self, step: bool, focused: Option<&str>, now: Instant) {
        if self
            .walk
            .as_ref()
            .is_some_and(|walk| now.duration_since(walk.last_step) > WALK_SETTLE)
        {
            self.walk = None;
        }
        if !step {
            self.walk = None;
            return;
        }
        if let Some(walk) = self.walk.as_mut() {
            walk.last_step = now;
            return;
        }
        if let Some(origin) = focused {
            self.visit(origin);
            self.walk = Some(Walk {
                origin: origin.to_string(),
                origin_index: self.cursor,
                last_step: now,
            });
        }
    }

    /// While a walk runs, the pane `last_pane` goes back to: where the walk started.
    pub(super) fn walk_origin(&self) -> Option<&str> {
        self.walk.as_ref().map(|walk| walk.origin.as_str())
    }

    fn current(&self) -> Option<&str> {
        self.stack.get(self.cursor).map(String::as_str)
    }

    /// The pane in focus now. Calling it again with the same pane changes nothing.
    pub(super) fn visit(&mut self, pane_id: &str) {
        if self.pending.as_deref() == Some(pane_id) {
            self.pending = None;
            return;
        }
        self.pending = None;
        if self.current() == Some(pane_id) {
            return;
        }
        if let Some(walk) = &self.walk {
            // one entry for the whole walk: the landing replaces the space passed before it
            self.stack.truncate(walk.origin_index + 1);
            if walk.origin != pane_id {
                self.stack.push(pane_id.to_string());
            }
            self.cursor = self.stack.len() - 1;
            return;
        }
        if !self.stack.is_empty() {
            self.stack.truncate(self.cursor + 1);
        }
        self.stack.push(pane_id.to_string());
        if self.stack.len() > LIMIT {
            self.stack.remove(0);
        }
        self.cursor = self.stack.len() - 1;
    }

    /// One step back to a pane that still exists and is not the one in focus.
    pub(super) fn back(&mut self, alive: impl Fn(&str) -> bool) -> Option<String> {
        let current = self.current().map(str::to_string);
        let index = (0..self.cursor)
            .rev()
            .find(|&i| alive(&self.stack[i]) && Some(&self.stack[i]) != current.as_ref())?;
        self.go(index)
    }

    /// One step forward, after a `back`.
    pub(super) fn forward(&mut self, alive: impl Fn(&str) -> bool) -> Option<String> {
        let current = self.current().map(str::to_string);
        let index = (self.cursor + 1..self.stack.len())
            .find(|&i| alive(&self.stack[i]) && Some(&self.stack[i]) != current.as_ref())?;
        self.go(index)
    }

    fn go(&mut self, index: usize) -> Option<String> {
        self.cursor = index;
        let target = self.stack[index].clone();
        self.pending = Some(target.clone());
        Some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::PaneHistory;

    fn walk(panes: &[&str]) -> PaneHistory {
        let mut h = PaneHistory::default();
        for p in panes {
            h.visit(p);
        }
        h
    }

    #[test]
    fn back_and_forward_walk_the_visits_in_order() {
        let mut h = walk(&["a", "b", "c"]);
        let all = |_: &str| true;
        assert_eq!(h.back(all).as_deref(), Some("b"));
        h.visit("b");
        assert_eq!(h.back(all).as_deref(), Some("a"));
        h.visit("a");
        assert_eq!(h.back(all), None);
        assert_eq!(h.forward(all).as_deref(), Some("b"));
        h.visit("b");
        assert_eq!(h.forward(all).as_deref(), Some("c"));
        h.visit("c");
        assert_eq!(h.forward(all), None);
    }

    #[test]
    fn a_new_visit_after_back_drops_the_forward_part() {
        let mut h = walk(&["a", "b", "c"]);
        let all = |_: &str| true;
        assert_eq!(h.back(all).as_deref(), Some("b"));
        h.visit("b");
        h.visit("d");
        assert_eq!(h.forward(all), None);
        assert_eq!(h.back(all).as_deref(), Some("b"));
    }

    #[test]
    fn closed_panes_are_skipped() {
        let mut h = walk(&["a", "b", "c"]);
        assert_eq!(h.back(|p| p != "b").as_deref(), Some("a"));
    }

    #[test]
    fn the_same_pane_twice_is_one_visit() {
        let mut h = walk(&["a", "a", "b", "b"]);
        assert_eq!(h.back(|_| true).as_deref(), Some("a"));
    }

    #[test]
    fn a_walk_remembers_only_where_it_started_and_landed() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let mut h = walk(&["a", "b"]);
        // shift+click three times: b -> c -> d -> e, steps 200 ms apart
        for (i, pane) in ["c", "d", "e"].iter().enumerate() {
            let focused = h.stack[h.cursor].clone();
            h.note_action(true, Some(&focused), t0 + Duration::from_millis(200 * i as u64));
            h.visit(pane);
        }
        assert_eq!(h.walk_origin(), Some("b"));
        assert_eq!(h.stack, vec!["a", "b", "e"]);
        // a plain click ends the walk; back goes to where the walk started
        h.note_action(false, Some("e"), t0 + Duration::from_millis(700));
        assert_eq!(h.walk_origin(), None);
        assert_eq!(h.back(|_| true).as_deref(), Some("b"));
    }

    #[test]
    fn a_walk_ends_by_itself_after_the_settle_time() {
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let mut h = walk(&["a"]);
        h.note_action(true, Some("a"), t0);
        h.visit("b");
        h.note_action(true, Some("b"), t0 + super::WALK_SETTLE + Duration::from_millis(1));
        assert_eq!(h.walk_origin(), Some("b"));
        h.visit("c");
        assert_eq!(h.stack, vec!["a", "b", "c"]);
    }

    #[test]
    fn history_keeps_the_newest_hundred() {
        let ids: Vec<String> = (0..150).map(|i| format!("p{i}")).collect();
        let mut h = PaneHistory::default();
        for id in &ids {
            h.visit(id);
        }
        let mut steps = 0;
        while h.back(|_| true).is_some() {
            steps += 1;
        }
        assert_eq!(steps, 99);
    }
}
