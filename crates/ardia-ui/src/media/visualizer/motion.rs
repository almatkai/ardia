use std::time::{Duration, Instant};

use super::spectrum::{BANDS, Spectrum};

pub const FADE: Duration = Duration::from_millis(400);
const STALE: Duration = Duration::from_millis(300);
const PEAK_HOLD: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VisualizerFrame {
    pub bands: [f32; BANDS],
    pub peaks: [f32; BANDS],
    pub average: f32,
    pub opacity: f32,
    pub fallback: bool,
    pub moving: bool,
    pub still: bool,
    pub seconds: f64,
}

impl VisualizerFrame {
    pub fn at(&self, position: f32) -> f32 {
        between(&self.bands, position)
    }

    pub fn peak_at(&self, position: f32) -> f32 {
        between(&self.peaks, position)
    }

    pub fn mean(&self, from: f32, to: f32) -> f32 {
        let first = ((from.clamp(0.0, 1.0) * BANDS as f32) as usize).min(BANDS - 1);
        let last = ((to.clamp(0.0, 1.0) * BANDS as f32).ceil() as usize).max(first + 1);
        self.bands[first..last].iter().sum::<f32>() / (last - first) as f32
    }

    pub fn tuned(&self, tuning: &super::Tuning) -> Self {
        let louder = |level: f32| (level * tuning.sensitivity).clamp(0.0, 1.0);
        Self {
            bands: self.bands.map(louder),
            peaks: self.peaks.map(louder),
            average: louder(self.average),
            opacity: self.opacity * tuning.brightness,
            seconds: self.seconds * f64::from(tuning.speed),
            ..*self
        }
    }

    pub fn softened(&self) -> Self {
        const KERNEL: [f32; 5] = [0.0625, 0.25, 0.375, 0.25, 0.0625];
        Self {
            bands: std::array::from_fn(|i| {
                KERNEL
                    .iter()
                    .enumerate()
                    .map(|(k, weight)| {
                        self.bands[(i + k).saturating_sub(2).min(BANDS - 1)] * weight
                    })
                    .sum()
            }),
            ..*self
        }
    }
}

fn between(levels: &[f32; BANDS], position: f32) -> f32 {
    let index = position.clamp(0.0, 1.0) * (BANDS - 1) as f32;
    let low = index.floor() as usize;
    let high = (low + 1).min(BANDS - 1);
    levels[low] + (levels[high] - levels[low]) * index.fract()
}

fn swell(band: usize, seconds: f32) -> f32 {
    let at = band as f32 / (BANDS - 1) as f32;
    0.16 + 0.08 * (seconds * 1.1 + at * 5.0).sin() + 0.05 * (seconds * 1.9 - at * 8.0).sin()
}

#[derive(Default)]
pub struct Smoothing {
    frame: VisualizerFrame,
    holds: [Option<Instant>; BANDS],
    last: Option<Instant>,
    stopped: Option<(Instant, f32)>,
    static_level: Option<f32>,
}

impl Smoothing {
    pub fn step(&mut self, source: Spectrum, now: Instant, reduced: bool) -> VisualizerFrame {
        let dt = self.last.map_or(1.0 / 30.0, |last| {
            now.saturating_duration_since(last).as_secs_f32()
        });
        self.last = Some(now);
        self.frame.seconds += f64::from(dt);
        self.frame.still = reduced;
        let fresh = source
            .received
            .is_some_and(|at| now.saturating_duration_since(at) < STALE);
        let waiting = source
            .started
            .is_some_and(|at| now.saturating_duration_since(at) < STALE);
        let fallback = source.running && (source.unavailable || (!fresh && !waiting));
        let live = source.running && fresh && !source.unavailable;
        let activity = fallback || live;
        if activity {
            self.stopped = None;
            self.frame.opacity = 1.0;
        } else if self.frame.opacity > 0.0 {
            let (at, from) = *self.stopped.get_or_insert((now, self.frame.opacity));
            self.frame.opacity = from
                * (1.0 - now.saturating_duration_since(at).as_secs_f32() / FADE.as_secs_f32())
                    .clamp(0.0, 1.0);
        }
        let phase = source
            .started
            .map_or(0.0, |at| now.saturating_duration_since(at).as_secs_f32());
        let gentle = 0.10;
        let mut average = 0.0;
        for i in 0..BANDS {
            let target = if fallback && !reduced {
                swell(i, phase)
            } else if fallback {
                gentle
            } else if live {
                f32::from(source.bands[i]) / 255.0
            } else {
                0.0
            };
            let level = &mut self.frame.bands[i];
            let tau = if target > *level { 0.045 } else { 0.18 };
            *level += (target - *level) * (1.0 - (-dt / tau).exp());
            if *level >= self.frame.peaks[i] {
                self.frame.peaks[i] = *level;
                self.holds[i] = Some(now);
            } else if self.holds[i].is_none_or(|at| now.saturating_duration_since(at) >= PEAK_HOLD)
            {
                self.frame.peaks[i] = (*level).max(self.frame.peaks[i] - dt * 0.36);
            }
            average += target / BANDS as f32;
        }
        self.frame.fallback = fallback;
        if reduced {
            let level = if activity {
                *self.static_level.get_or_insert(average.max(0.06))
            } else {
                self.static_level = None;
                0.0
            };
            self.frame.bands.fill(level);
            self.frame.peaks.fill(level);
            self.frame.average = level;
            self.frame.opacity = if activity { 1.0 } else { 0.0 };
            self.frame.moving = false;
        } else {
            self.static_level = None;
            self.frame.average = self.frame.bands.iter().sum::<f32>() / BANDS as f32;
            self.frame.moving = activity || self.frame.opacity > 0.0 || (source.running && waiting);
        }
        if self.frame.opacity == 0.0 && !source.running {
            self.frame.bands.fill(0.0);
            self.frame.peaks.fill(0.0);
            self.frame.average = 0.0;
        }
        self.frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(now: Instant) -> Spectrum {
        Spectrum {
            bands: [180; BANDS],
            running: true,
            received: Some(now),
            started: Some(now),
            ..Spectrum::default()
        }
    }

    #[test]
    fn frames_attack_hold_peaks_fade_in_four_tenths_and_then_stop() {
        let now = crate::sidebar::motion_clock::now();
        let mut smoothing = Smoothing::default();
        let initial = smoothing.step(Spectrum::default(), now, false);
        assert_eq!(initial.opacity, 0.0);
        assert!(!initial.moving);
        let lit = smoothing.step(source(now), now + Duration::from_millis(30), false);
        assert!(lit.average > 0.0 && lit.opacity == 1.0 && lit.moving);
        let low = Spectrum {
            bands: [0; BANDS],
            ..source(now)
        };
        let peak = smoothing.step(low, now + Duration::from_millis(60), false);
        assert!(peak.peaks[0] > peak.bands[0]);
        let stopped = now + Duration::from_millis(70);
        smoothing.step(Spectrum::default(), stopped, false);
        let halfway = smoothing.step(Spectrum::default(), stopped + FADE / 2, false);
        assert!((halfway.opacity - 0.5).abs() < 0.001);
        let idle = smoothing.step(Spectrum::default(), stopped + FADE, false);
        assert_eq!(idle.opacity, 0.0);
        assert!(!idle.moving);
    }

    #[test]
    fn unavailable_and_missing_frames_drift_in_a_slow_uneven_swell() {
        let now = crate::sidebar::motion_clock::now();
        for source in [
            Spectrum {
                running: true,
                started: Some(now),
                ..Spectrum::default()
            },
            Spectrum {
                unavailable: true,
                ..source(now)
            },
        ] {
            let mut smoothing = Smoothing::default();
            let mut frame = VisualizerFrame::default();
            let mut fastest = 0.0_f32;
            for step in 0..120 {
                let at = now + Duration::from_secs(1) + Duration::from_millis(33) * step;
                let next = smoothing.step(source, at, false);
                if step > 30 {
                    fastest = fastest.max((next.bands[7] - frame.bands[7]).abs());
                }
                frame = next;
            }
            assert!(frame.fallback && frame.average > 0.1 && frame.average < 0.3);
            let (low, high) = frame
                .bands
                .iter()
                .fold((1.0_f32, 0.0_f32), |(low, high), band| {
                    (low.min(*band), high.max(*band))
                });
            assert!(high - low > 0.1, "never one flat level across the width");
            assert!(high < 0.4 && fastest < 0.02, "slow, with no invented beats");
        }
    }

    #[test]
    fn reduce_motion_is_a_static_average_tint_without_frame_requests() {
        let now = crate::sidebar::motion_clock::now();
        let mut smoothing = Smoothing::default();
        let first = smoothing.step(source(now), now, true);
        let second = smoothing.step(
            Spectrum {
                bands: [20; BANDS],
                ..source(now)
            },
            now + Duration::from_millis(100),
            true,
        );
        assert_eq!(first.bands, second.bands);
        assert!(!first.moving && !second.moving);
        assert!((first.average - 180.0 / 255.0).abs() < 0.001);
        assert_eq!(smoothing.step(Spectrum::default(), now, true).opacity, 0.0);
    }

    #[test]
    fn softening_spreads_a_spike_without_adding_energy() {
        let mut frame = VisualizerFrame::default();
        frame.bands[10] = 1.0;
        let soft = frame.softened();
        assert_eq!(soft.bands[10], 0.375);
        assert_eq!(soft.bands[9], soft.bands[11]);
        assert!((soft.bands.iter().sum::<f32>() - 1.0).abs() < 0.0001);
        let level = VisualizerFrame {
            bands: [0.4; BANDS],
            ..VisualizerFrame::default()
        };
        assert!(
            level
                .softened()
                .bands
                .iter()
                .all(|band| (band - 0.4).abs() < 0.0001)
        );
        assert_eq!(frame.mean(0.0, 0.25), 0.0);
        assert_eq!(frame.mean(0.25, 0.5), 0.125);
        assert_eq!(frame.mean(1.0, 1.0), 0.0);
    }

    #[test]
    fn attack_and_release_are_time_based() {
        let now = crate::sidebar::motion_clock::now();
        let mut a = Smoothing::default();
        let mut b = Smoothing::default();
        a.step(source(now), now, false);
        b.step(source(now), now, false);
        let frame = a.step(source(now), now + Duration::from_millis(100), false);
        for i in 1..=10 {
            b.step(source(now), now + Duration::from_millis(i * 10), false);
        }
        assert!((frame.bands[0] - b.frame.bands[0]).abs() < 0.0001);
    }
}
