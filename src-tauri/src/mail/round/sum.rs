//! The sum of a round: one line of the log when the round ends, however it ends.

use std::time::Instant;

use super::Counts;

/// A round cut by its time limit is dropped where it stands, so the line is written at the drop.
pub(super) struct Sum {
    pub(super) started: Instant,
    pub(super) counts: Counts,
    /// Mails the search found that the round did not pass yet.
    pub(super) ahead: u32,
}

impl Sum {
    pub(super) fn begun() -> Self {
        Self {
            started: Instant::now(),
            counts: Counts::default(),
            ahead: 0,
        }
    }

    pub(super) fn passed(&mut self) {
        self.ahead = self.ahead.saturating_sub(1);
    }

    pub(super) fn whole_was_fetched(&mut self, started: Instant, bytes: usize) {
        self.counts.fetched += 1;
        crate::log::timing_of(
            "mail.fetch",
            started.elapsed(),
            &[("bytes", as_number(bytes))],
        );
    }
}

impl Drop for Sum {
    fn drop(&mut self) {
        crate::log::timing_of(
            "mail.round",
            self.started.elapsed(),
            &[
                ("heads", u64::from(self.counts.heads)),
                ("fetches", u64::from(self.counts.fetched)),
                ("peeks", u64::from(self.counts.peeked)),
                ("model", u64::from(self.counts.asked)),
                ("looked", u64::from(self.counts.looked)),
                ("taken", u64::from(self.counts.taken)),
                ("left_out", u64::from(self.counts.left_out)),
                (
                    "waiting",
                    u64::from(self.counts.waiting) + u64::from(self.ahead),
                ),
            ],
        );
    }
}

/// A count as a number of a timing line.
pub(super) fn as_number(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}
