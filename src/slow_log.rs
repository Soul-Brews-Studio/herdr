//! One log line whenever Herdr itself was slow. Always on: a stall is over before anyone could
//! switch a profiler on. Nothing is written while everything is fast.
//!
//! The lines are warnings with `event="perf.slow"` in the client and server logs.

use std::time::{Duration, Instant};

/// A turn of an event loop. Longer, and keys and drawing wait noticeably.
pub(crate) const LOOP_LIMIT: Duration = Duration::from_millis(200);
/// How much later than asked for a waiting loop woke up. The computer did not let Herdr run.
pub(crate) const OVERSLEPT_LIMIT: Duration = Duration::from_millis(500);
/// From typed text to the next picture of the server it went to.
pub(crate) const KEY_LIMIT: Duration = Duration::from_millis(400);
/// From a health probe to the next sign of life of a connected machine.
pub(crate) const PROBE_LIMIT: Duration = Duration::from_millis(1_500);
/// From opening a pane or popup to the first byte its program writes.
pub(crate) const FIRST_OUTPUT_LIMIT: Duration = Duration::from_millis(700);

fn is_slow(took: Duration, limit: Duration) -> bool {
    took >= limit
}

/// Logs `what` when it took at least `limit`.
pub(crate) fn note(what: &'static str, detail: &str, took: Duration, limit: Duration) {
    if is_slow(took, limit) {
        tracing::warn!(
            event = "perf.slow",
            what,
            detail,
            took_ms = took.as_millis() as u64,
            "herdr was slow"
        );
    }
}

/// For a loop that waited until `deadline` at the latest and woke up at `now`.
pub(crate) fn woke(what: &'static str, deadline: Option<Instant>, now: Instant) {
    if let Some(deadline) = deadline {
        let late = now.saturating_duration_since(deadline);
        note(what, "the computer was busy", late, OVERSLEPT_LIMIT);
    }
}

/// Times one turn of an event loop and remembers its longest step. Logs when dropped, so every
/// `continue` and `break` of the loop is covered.
pub(crate) struct Turn {
    what: &'static str,
    started: Instant,
    last: Instant,
    longest: (&'static str, Duration),
}

impl Turn {
    /// `first` names the turn until a longer step is known, for loops that do one thing a turn.
    pub(crate) fn start(what: &'static str, first: &'static str) -> Self {
        let now = Instant::now();
        Self {
            what,
            started: now,
            last: now,
            longest: (first, Duration::ZERO),
        }
    }

    /// The step that ends here.
    pub(crate) fn step(&mut self, name: &'static str) {
        self.step_at(name, Instant::now());
    }

    fn step_at(&mut self, name: &'static str, now: Instant) {
        let took = now.saturating_duration_since(self.last);
        if took > self.longest.1 {
            self.longest = (name, took);
        }
        self.last = now;
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let took = self.started.elapsed();
        if is_slow(took, LOOP_LIMIT) {
            let name = self.longest.0; // what is left since the last step counts as well
            self.step(if self.longest.1.is_zero() {
                name
            } else {
                "after_last_step"
            });
            let detail = format!("{} {} ms", self.longest.0, self.longest.1.as_millis());
            note(self.what, &detail, took, LOOP_LIMIT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_remembers_its_longest_step() {
        let mut turn = Turn::start("test", "");
        let start = turn.last;
        turn.step_at("short", start + Duration::from_millis(5));
        turn.step_at("long", start + Duration::from_millis(95));
        turn.step_at("last", start + Duration::from_millis(100));
        assert_eq!(turn.longest, ("long", Duration::from_millis(90)));
    }

    #[test]
    fn only_the_limit_and_above_are_slow() {
        assert!(!is_slow(LOOP_LIMIT - Duration::from_millis(1), LOOP_LIMIT));
        assert!(is_slow(LOOP_LIMIT, LOOP_LIMIT));
    }
}
