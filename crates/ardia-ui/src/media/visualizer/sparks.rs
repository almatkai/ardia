use gpui::{Bounds, Pixels, Window, point, size};

use crate::scale::px;

use super::motion::VisualizerFrame;
use super::palette::VisualizerPalette;
use super::soft_light;
use super::styles::Stage;

pub const CAPACITY: usize = 103;
const USUAL: f32 = 64.0;
const PER_SECOND: f32 = 60.0;
const LONGEST_EMISSION: f32 = 0.05;
const DRAG: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spark {
    at: f32,
    drift: f32,
    rise: f32,
    speed: f32,
    sway: f32,
    age: f32,
    life: f32,
    radius: f32,
}

impl Spark {
    fn alpha(&self) -> f32 {
        (std::f32::consts::PI * (self.age / self.life).clamp(0.0, 1.0)).sin() * 0.9
    }
}

#[derive(Debug, PartialEq)]
pub struct SparkPool {
    sparks: [Spark; CAPACITY],
    lit: usize,
    owed: f32,
    seconds: f64,
    seed: u32,
}

impl Default for SparkPool {
    fn default() -> Self {
        Self {
            sparks: [Spark::default(); CAPACITY],
            lit: 0,
            owed: 0.0,
            seconds: 0.0,
            seed: 0x9e37_79b9,
        }
    }
}

impl SparkPool {
    pub fn step(&mut self, frame: &VisualizerFrame, amount: f32) {
        let dt = (frame.seconds - self.seconds).max(0.0) as f32;
        self.seconds = frame.seconds;
        if frame.opacity <= 0.0 || frame.still {
            self.lit = 0;
            self.owed = 0.0;
            return;
        }
        let mut i = 0;
        while i < self.lit {
            let spark = &mut self.sparks[i];
            spark.age += dt;
            if spark.age >= spark.life {
                self.lit -= 1;
                self.sparks[i] = self.sparks[self.lit];
                continue;
            }
            spark.drift += spark.sway * dt;
            spark.rise += spark.speed * dt;
            spark.speed *= (-DRAG * dt).exp();
            i += 1;
        }
        if frame.fallback || frame.opacity < 1.0 {
            self.owed = 0.0;
            return;
        }
        self.owed += dt.min(LONGEST_EMISSION) * frame.mean(0.6, 1.0) * PER_SECOND * amount;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.emit(((USUAL * amount) as usize).min(CAPACITY));
        }
    }

    fn emit(&mut self, most: usize) {
        if self.lit >= most {
            return;
        }
        self.sparks[self.lit] = Spark {
            at: self.random(),
            drift: 0.0,
            rise: 4.0,
            speed: 18.0 + self.random() * 40.0,
            sway: (self.random() - 0.5) * 8.0,
            age: 0.0,
            life: 1.6 + self.random() * 1.8,
            radius: 0.8 + self.random() * 1.3,
        };
        self.lit += 1;
    }

    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    pub(super) fn paint(
        &self,
        stage: &Stage,
        palette: VisualizerPalette,
        opacity: f32,
        height: f32,
        window: &mut Window,
    ) {
        for spark in &self.sparks[..self.lit] {
            let color = palette
                .at(0.75 + spark.at * 0.25)
                .opacity(spark.alpha() * opacity);
            let radius = px(spark.radius);
            let center: gpui::Point<Pixels> = point(
                stage.x(spark.at) + px(spark.drift),
                stage.horizon - px(spark.rise * height),
            );
            let dot = Bounds::new(
                center - point(radius, radius),
                size(radius * 2.0, radius * 2.0),
            );
            soft_light(window, dot, color, 3.0);
            window.paint_quad(gpui::fill(dot, color).corner_radii(radius));
        }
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

    fn played(level: f32, seconds: f64, fps: f64) -> SparkPool {
        let mut pool = SparkPool::default();
        for i in 0..=(seconds * fps) as u32 {
            pool.step(&frame(level, f64::from(i) / fps), 1.0);
        }
        pool
    }

    #[test]
    fn the_pool_fills_to_its_cap_and_never_past_it() {
        let mut pool = SparkPool::default();
        let mut most = 0;
        for i in 0..60 * 20 {
            pool.step(&frame(1.0, f64::from(i) / 60.0), 1.0);
            assert!(pool.lit <= CAPACITY);
            most = most.max(pool.lit);
        }
        assert_eq!(most, 64);
    }

    #[test]
    fn a_long_gap_neither_bursts_nor_keeps_old_sparks() {
        let mut pool = played(1.0, 3.0, 60.0);
        assert!(pool.lit > 10);
        pool.step(&frame(1.0, 3600.0), 1.0);
        assert!(pool.lit <= 3, "{} sparks burst out at once", pool.lit);
    }

    #[test]
    fn only_high_bands_throw_sparks() {
        let mut bass = frame(0.0, 0.0);
        bass.bands[..BANDS / 2].fill(1.0);
        let mut pool = SparkPool::default();
        for i in 0..120 {
            bass.seconds = f64::from(i) / 60.0;
            pool.step(&bass, 1.0);
        }
        assert_eq!(pool.lit, 0);
        let mut highs = frame(0.0, 2.0);
        highs.bands[BANDS * 3 / 4..].fill(1.0);
        for i in 0..60 {
            highs.seconds = 2.0 + f64::from(i) / 60.0;
            pool.step(&highs, 1.0);
        }
        assert!(pool.lit > 0);
    }

    #[test]
    fn sparks_drift_up_fade_out_and_die() {
        let mut pool = SparkPool::default();
        pool.step(&frame(1.0, 0.0), 1.0);
        pool.step(&frame(1.0, 0.05), 1.0);
        let born = pool.sparks[0];
        assert!(pool.lit > 0 && born.alpha() < 0.01);
        pool.step(&frame(0.0, 0.05 + f64::from(born.life) / 2.0), 1.0);
        let middle = pool.sparks[0];
        assert!(middle.rise > born.rise + 10.0);
        assert!(middle.alpha() > 0.8);
        pool.step(&frame(0.0, 0.05 + f64::from(born.life) * 0.95), 1.0);
        let late = pool.sparks[0];
        assert!(late.rise > middle.rise && late.alpha() < 0.2);
        pool.step(&frame(0.0, 5.0), 1.0);
        assert_eq!(pool.lit, 0);
    }

    #[test]
    fn protected_audio_a_fade_and_reduce_motion_throw_nothing() {
        for quiet in [
            VisualizerFrame {
                fallback: true,
                ..frame(1.0, 0.0)
            },
            VisualizerFrame {
                opacity: 0.5,
                ..frame(1.0, 0.0)
            },
            VisualizerFrame {
                still: true,
                ..frame(1.0, 0.0)
            },
        ] {
            let mut pool = SparkPool::default();
            for i in 0..120 {
                pool.step(
                    &VisualizerFrame {
                        seconds: f64::from(i) / 60.0,
                        ..quiet
                    },
                    1.0,
                );
            }
            assert_eq!(pool.lit, 0);
        }
        let mut pool = played(1.0, 2.0, 60.0);
        assert!(pool.lit > 0);
        pool.step(
            &VisualizerFrame {
                opacity: 0.0,
                ..frame(1.0, 2.1)
            },
            1.0,
        );
        assert_eq!(pool.lit, 0, "a restart never shows sparks from before");
    }

    #[test]
    fn sparks_rise_across_the_whole_width() {
        let mut thirds = [0; 3];
        let mut pool = SparkPool::default();
        for i in 0..60 * 30 {
            pool.step(&frame(1.0, f64::from(i) / 60.0), 1.0);
            for spark in &pool.sparks[..pool.lit] {
                thirds[((spark.at * 3.0) as usize).min(2)] += 1;
            }
        }
        let least = *thirds.iter().min().unwrap();
        let most = *thirds.iter().max().unwrap();
        assert!(least * 2 > most, "{thirds:?}");
    }

    #[test]
    fn the_spark_rate_does_not_depend_on_the_frame_rate() {
        let slow = played(0.5, 1.5, 30.0).lit;
        let fast = played(0.5, 1.5, 120.0).lit;
        assert!(
            slow > 30 && slow.abs_diff(fast) <= 1,
            "{slow} against {fast}"
        );
    }
}
