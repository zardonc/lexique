use std::time::{Duration, Instant};

pub(crate) struct Schedule {
    interval: u32,
    startup: Option<Instant>,
    periodic: Instant,
    pending: Option<i64>,
    dirty_at: Option<Instant>,
    last_upload: Option<Instant>,
    retry_at: Option<Instant>,
    failures: u32,
}

impl Schedule {
    pub(crate) fn new(now: Instant, interval: u32) -> Self {
        Self {
            interval,
            startup: Some(now + Duration::from_secs(5)),
            periodic: now + Duration::from_secs(u64::from(interval) * 60),
            pending: None,
            dirty_at: None,
            last_upload: None,
            retry_at: None,
            failures: 0,
        }
    }

    pub(crate) fn restore(
        &mut self,
        now: Instant,
        upload_age: Option<Duration>,
        retry_delay: Option<Duration>,
        failures: u32,
    ) {
        self.last_upload = upload_age.and_then(|age| now.checked_sub(age));
        self.retry_at = retry_delay.map(|delay| now + delay);
        self.failures = failures.min(8);
    }

    pub(crate) fn retry(&self, now: Instant) -> (u64, u32) {
        (
            self.retry_at
                .map_or(0, |at| at.saturating_duration_since(now).as_secs()),
            self.failures,
        )
    }

    pub(crate) fn interval(&mut self, now: Instant, interval: u32, jitter: u64) {
        self.interval = interval;
        self.periodic = now + Duration::from_secs(u64::from(interval) * 60 + jitter);
    }

    pub(crate) fn observe(&mut self, now: Instant, pending: Option<i64>) {
        if self.pending != pending {
            self.pending = pending;
            self.dirty_at = pending.map(|_| now);
        }
    }

    pub(crate) fn due(&mut self, now: Instant, manual: bool) -> Option<bool> {
        if manual {
            return Some(true);
        }
        if self.interval == 0 {
            return None;
        }
        let upload = self
            .last_upload
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(30));
        if self.retry_at.is_some_and(|retry| now < retry) {
            return None;
        }
        if self.startup.is_some_and(|at| now >= at) {
            self.startup = None;
            return Some(false);
        }
        if self.retry_at.is_some_and(|retry| now >= retry) {
            return Some(upload);
        }
        let quiet = self
            .dirty_at
            .is_some_and(|at| now.duration_since(at) >= Duration::from_secs(30));
        if now >= self.periodic || (quiet && upload) {
            return Some(quiet && upload);
        }
        None
    }

    pub(crate) fn completed(&mut self, now: Instant, uploaded: bool, success: bool, jitter: u64) {
        if uploaded {
            self.last_upload = Some(now);
        }
        if success {
            self.failures = 0;
            self.retry_at = None;
            if uploaded {
                self.dirty_at = None;
            }
        } else {
            self.failures = (self.failures + 1).min(8);
            self.retry_at =
                Some(now + Duration::from_secs((5_u64 << self.failures).min(900) + jitter));
        }
        self.periodic = now + Duration::from_secs(u64::from(self.interval) * 60 + jitter);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_only_never_pulls_on_startup_or_after_interval_changes() {
        let start = Instant::now();
        let mut schedule = Schedule::new(start, 0);
        schedule.observe(start, Some(1));
        assert_eq!(schedule.due(start + Duration::from_secs(5), false), None);
        assert_eq!(schedule.due(start + Duration::from_secs(300), false), None);
        assert_eq!(
            schedule.due(start + Duration::from_secs(300), true),
            Some(true)
        );

        let mut schedule = Schedule::new(start, 5);
        schedule.interval(start, 0, 0);
        assert_eq!(schedule.due(start + Duration::from_secs(5), false), None);
    }

    #[test]
    fn ratings_wait_for_quiet_period_and_startup_only_pulls() {
        let start = Instant::now();
        let mut schedule = Schedule::new(start, 5);
        schedule.observe(start, Some(1));
        assert_eq!(
            schedule.due(start + Duration::from_secs(5), false),
            Some(false)
        );
        schedule.completed(start + Duration::from_secs(5), false, true, 0);
        schedule.observe(start + Duration::from_secs(20), Some(4));
        assert_eq!(schedule.due(start + Duration::from_secs(49), false), None);
        assert_eq!(
            schedule.due(start + Duration::from_secs(50), false),
            Some(true)
        );
        schedule.completed(start + Duration::from_secs(50), true, true, 0);
        assert_eq!(schedule.due(start + Duration::from_secs(51), false), None);
    }

    #[test]
    fn manual_only_does_not_retry_automatically_and_manual_uploads_bypass_spacing() {
        let start = Instant::now();
        let mut schedule = Schedule::new(start, 0);
        schedule.due(start + Duration::from_secs(5), false);
        schedule.completed(start + Duration::from_secs(5), true, false, 0);
        assert_eq!(
            schedule.due(start + Duration::from_secs(20), true),
            Some(true)
        );
        assert_eq!(schedule.due(start + Duration::from_secs(50), false), None);
        assert_eq!(
            schedule.due(start + Duration::from_secs(50), true),
            Some(true)
        );
    }
    #[test]
    fn restart_preserves_upload_spacing_and_retry_backoff() {
        let now = Instant::now();
        let mut schedule = Schedule::new(now, 5);
        schedule.restore(
            now,
            Some(Duration::from_secs(10)),
            Some(Duration::from_secs(40)),
            3,
        );
        assert_eq!(schedule.due(now, true), Some(true));
        assert_eq!(schedule.due(now + Duration::from_secs(31), false), None);
        assert_eq!(
            schedule.due(now + Duration::from_secs(40), false),
            Some(false)
        );
        schedule.completed(now + Duration::from_secs(40), false, false, 0);
        assert_eq!(schedule.retry(now + Duration::from_secs(40)), (80, 4));
    }
}
