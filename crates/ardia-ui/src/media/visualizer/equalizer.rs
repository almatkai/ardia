use super::motion::VisualizerFrame;

pub const BARS: usize = 4;
const AT: [f32; BARS] = [0.05, 0.3, 0.55, 0.85];
const LEAST_RANGE: f32 = 0.18;
const FORGET: f32 = 1.6;

#[derive(Clone, Copy, Debug, Default)]
struct Range {
    low: f32,
    high: f32,
}

#[derive(Debug, Default)]
pub struct Swing {
    ranges: Option<[Range; BARS]>,
    seconds: f64,
}

impl Swing {
    pub fn step(&mut self, frame: &VisualizerFrame) -> [f32; BARS] {
        let levels = AT.map(|at| frame.at(at));
        if frame.still || frame.fallback || frame.opacity < 1.0 {
            self.ranges = None;
            return levels.map(|level| (level * 1.5).min(1.0));
        }
        let dt = (frame.seconds - self.seconds).clamp(0.0, 0.25) as f32;
        self.seconds = frame.seconds;
        let ranges = self.ranges.get_or_insert(levels.map(|level| Range {
            low: (level - LEAST_RANGE / 2.0).max(0.0),
            high: level + LEAST_RANGE / 2.0,
        }));
        let ease = 1.0 - (-dt / FORGET).exp();
        std::array::from_fn(|i| {
            let (level, range) = (levels[i], &mut ranges[i]);
            range.low = level.min(range.low + (level - range.low) * ease);
            range.high = level.max(range.high + (level - range.high) * ease);
            let span = (range.high - range.low).max(LEAST_RANGE);
            let middle = (range.high + range.low) / 2.0;
            let loud = (level * 4.0).min(1.0);
            (((level - middle) / span + 0.5) * loud).clamp(0.0, 1.0)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::spectrum::BANDS;
    use super::*;

    fn frame(level: f32, seconds: f64) -> VisualizerFrame {
        VisualizerFrame {
            bands: [level; BANDS],
            opacity: 1.0,
            seconds,
            ..VisualizerFrame::default()
        }
    }

    fn swung(base: f32, by: f32) -> f32 {
        let mut swing = Swing::default();
        let (mut low, mut high) = (1.0_f32, 0.0_f32);
        for i in 0..360 {
            let seconds = f64::from(i) / 60.0;
            let level = base + by * (seconds * 9.0).sin() as f32;
            let bar = swing.step(&frame(level, seconds))[0];
            if i > 60 {
                low = low.min(bar);
                high = high.max(bar);
            }
        }
        high - low
    }

    #[test]
    fn loud_and_quiet_music_both_move_the_bars() {
        for base in [0.3, 0.6, 0.88] {
            assert!(swung(base, 0.1) > 0.7, "{base} pinned the bars");
        }
    }

    #[test]
    fn a_steady_hum_never_becomes_full_swing_and_silence_rests() {
        assert!(swung(0.5, 0.01) < 0.2);
        let mut swing = Swing::default();
        swing.step(&frame(0.8, 0.0));
        for i in 1..600 {
            swing.step(&frame(0.0, f64::from(i) / 60.0));
        }
        assert_eq!(swing.step(&frame(0.0, 10.0)), [0.0; BARS]);
    }

    #[test]
    fn unread_audio_and_reduce_motion_draw_their_own_levels() {
        let mut swing = Swing::default();
        let still = VisualizerFrame {
            still: true,
            ..frame(0.2, 0.0)
        };
        assert!(
            swing
                .step(&still)
                .iter()
                .all(|bar| (bar - 0.3).abs() < 1e-5)
        );
    }
}
