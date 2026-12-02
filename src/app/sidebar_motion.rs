use super::navigation::Page;
use std::time::{Duration, Instant};

const DURATION: Duration = Duration::from_millis(220);

/// One shared indicator, positioned from actual row layout rather than item indexes.
#[derive(Default)]
pub(super) struct SidebarMotion {
    pub target: Option<f32>,
    page: Option<Page>,
    from: f32,
    to: f32,
    started: Option<Instant>,
}

impl SidebarMotion {
    fn sample(&self, now: Instant) -> (f32, bool) {
        let t = self.started.map_or(1.0, |start| {
            (now.duration_since(start).as_secs_f32() / DURATION.as_secs_f32()).min(1.0)
        });
        (
            self.from + (self.to - self.from) * (1.0 - (1.0 - t).powi(3)),
            t < 1.0,
        )
    }

    pub fn position(&mut self, page: Page, reduced: bool, now: Instant) -> Option<(f32, bool)> {
        let Some(target) = self.target else {
            self.page = None;
            self.started = None;
            return None;
        };
        if self.page != Some(page) {
            self.from = self.sample(now).0;
            self.started = (self.page.is_some() && !reduced).then_some(now);
            self.to = target;
            self.page = Some(page);
        } else if (target - self.to).abs() > 0.5 || reduced {
            // Scrolling/resizing must keep the indicator attached to the row.
            self.to = target;
            self.started = None;
        }
        let result = self.sample(now);
        if !result.1 {
            self.started = None;
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interrupted_motion_starts_at_current_position_and_settles() {
        let now = Instant::now();
        let mut motion = SidebarMotion {
            target: Some(20.0),
            ..Default::default()
        };
        assert_eq!(motion.position(Page::Home, false, now), Some((20.0, false)));
        motion.target = Some(400.0);
        assert_eq!(
            motion.position(Page::Settings, false, now),
            Some((20.0, true))
        );
        let halfway = now + DURATION / 2;
        let current = motion.position(Page::Settings, false, halfway).unwrap().0;
        assert!(current > 20.0 && current < 400.0);
        motion.target = Some(100.0);
        assert_eq!(
            motion.position(Page::RapidFire, false, halfway),
            Some((current, true))
        );
        assert_eq!(
            motion.position(Page::RapidFire, false, halfway + DURATION),
            Some((100.0, false))
        );
        motion.target = Some(150.0);
        assert_eq!(
            motion.position(Page::RapidFire, false, halfway + DURATION),
            Some((150.0, false))
        );
        motion.target = Some(400.0);
        assert_eq!(
            motion.position(Page::Settings, true, halfway + DURATION),
            Some((400.0, false))
        );
        motion.target = None;
        assert_eq!(
            motion.position(Page::Settings, false, halfway + DURATION),
            None
        );
    }
}
