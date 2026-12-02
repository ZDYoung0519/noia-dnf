use std::time::Duration;

/// The local gunner ANI holds the final pose of each attack segment for 10 s.
/// A wardrobe has no combat state machine to advance that hold. Keep all frames
/// and the resource's raw timing, but use a short hold for preview playback.
pub(super) fn frame_delay(source_ms: u32, speed: f32) -> Duration {
    let preview_ms = if source_ms >= 10_000 { 150 } else { source_ms };
    Duration::from_millis((preview_ms as f32 / speed).max(1.) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gunner_ten_frame_cycle_advances_past_both_long_holds() {
        let source = [100, 100, 10_000, 100, 200, 50, 50, 50, 50, 10_000];
        let cycle: Duration = source.into_iter().map(|ms| frame_delay(ms, 1.)).sum();
        assert_eq!(cycle, Duration::from_millis(1000));
        assert_eq!(frame_delay(10_000, 0.5), Duration::from_millis(300));
        assert_eq!(frame_delay(200, 2.), Duration::from_millis(100));
        assert_eq!(frame_delay(9000, 1.), Duration::from_millis(9000));
    }
}
