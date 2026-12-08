//! Mic level analysis: overall level plus three soft bands (low / mid / high) per ~33 ms
//! window, normalized to 0..1 on a dB scale. Only these numbers leave the audio thread; no
//! samples are kept (VOICE_AND_ORB_DESIGN §A4).

/// Windows per second (the orb animates at up to this rate).
pub const LEVELS_PER_SECOND: u32 = 30;
/// Low band: below this frequency (Hz).
const LOW_CUT_HZ: f32 = 300.0;
/// High band: above this frequency (Hz).
const HIGH_CUT_HZ: f32 = 2500.0;
/// dBFS mapped to 0 and 1.
const FLOOR_DB: f32 = -60.0;
const CEIL_DB: f32 = -6.0;
/// After this long with only exact zeros the input is reported as digital silence (on macOS
/// that is what a denied microphone permission delivers).
const SILENCE_REPORT_MS: u64 = 1000;

/// One analysis window. All values are 0..1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level {
    pub level: f32,
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// No non-zero sample since the start, for at least a second.
    pub silent_input: bool,
}

/// One-pole low-pass filter.
#[derive(Debug, Clone, Copy)]
struct OnePole {
    a: f32,
    y: f32,
}

impl OnePole {
    fn new(cut_hz: f32, sample_rate: f32) -> Self {
        let a = 1.0 - (-2.0 * std::f32::consts::PI * cut_hz / sample_rate).exp();
        Self { a, y: 0.0 }
    }
    fn step(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }
}

/// Accumulates mono samples and yields a [`Level`] per window.
#[derive(Debug, Clone)]
pub struct LevelMeter {
    sample_rate: u32,
    window: usize,
    n: usize,
    sum: f32,
    sum_low: f32,
    sum_mid: f32,
    sum_high: f32,
    low_pass: OnePole,
    mid_pass: OnePole,
    seen_signal: bool,
    samples_seen: u64,
}

impl LevelMeter {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1);
        let rate = sr as f32;
        Self {
            sample_rate: sr,
            window: (sr / LEVELS_PER_SECOND).max(1) as usize,
            n: 0,
            sum: 0.0,
            sum_low: 0.0,
            sum_mid: 0.0,
            sum_high: 0.0,
            low_pass: OnePole::new(LOW_CUT_HZ, rate),
            mid_pass: OnePole::new(HIGH_CUT_HZ, rate),
            seen_signal: false,
            samples_seen: 0,
        }
    }

    /// Feed one mono sample; returns a level when a window completes.
    pub fn push(&mut self, x: f32) -> Option<Level> {
        let x = if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if x != 0.0 {
            self.seen_signal = true;
        }
        let low = self.low_pass.step(x);
        let below_high = self.mid_pass.step(x);
        let mid = below_high - low;
        let high = x - below_high;
        self.sum += x * x;
        self.sum_low += low * low;
        self.sum_mid += mid * mid;
        self.sum_high += high * high;
        self.n += 1;
        self.samples_seen += 1;
        if self.n < self.window {
            return None;
        }
        let n = self.n as f32;
        let out = Level {
            level: normalize((self.sum / n).sqrt()),
            low: normalize((self.sum_low / n).sqrt()),
            mid: normalize((self.sum_mid / n).sqrt()),
            high: normalize((self.sum_high / n).sqrt()),
            silent_input: !self.seen_signal
                && self.samples_seen * 1000 >= SILENCE_REPORT_MS * u64::from(self.sample_rate),
        };
        self.n = 0;
        self.sum = 0.0;
        self.sum_low = 0.0;
        self.sum_mid = 0.0;
        self.sum_high = 0.0;
        Some(out)
    }
}

/// Linear RMS → 0..1 between `FLOOR_DB` and `CEIL_DB`.
fn normalize(rms: f32) -> f32 {
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db - FLOOR_DB) / (CEIL_DB - FLOOR_DB)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn run(meter: &mut LevelMeter, seconds: f32, f: impl Fn(f32) -> f32) -> Vec<Level> {
        let total = (seconds * SR as f32) as usize;
        (0..total)
            .filter_map(|i| meter.push(f(i as f32 / SR as f32)))
            .collect()
    }

    fn sine(hz: f32, amp: f32) -> impl Fn(f32) -> f32 {
        move |t| amp * (2.0 * std::f32::consts::PI * hz * t).sin()
    }

    #[test]
    fn emits_about_thirty_levels_per_second() {
        let mut m = LevelMeter::new(SR);
        assert_eq!(run(&mut m, 1.0, sine(440.0, 0.5)).len(), 30);
        let mut m = LevelMeter::new(44_100);
        let n = (0..44_100).filter_map(|_| m.push(0.1)).count();
        assert_eq!(n, 30);
    }

    #[test]
    fn bands_follow_the_frequency() {
        let mut m = LevelMeter::new(SR);
        let low = *run(&mut m, 0.5, sine(80.0, 0.5)).last().unwrap();
        assert!(low.low > low.mid && low.low > low.high, "{low:?}");

        let mut m = LevelMeter::new(SR);
        let mid = *run(&mut m, 0.5, sine(900.0, 0.5)).last().unwrap();
        assert!(mid.mid > mid.low && mid.mid > mid.high, "{mid:?}");

        let mut m = LevelMeter::new(SR);
        let high = *run(&mut m, 0.5, sine(9000.0, 0.5)).last().unwrap();
        assert!(high.high > high.low && high.high > high.mid, "{high:?}");
    }

    #[test]
    fn louder_input_reads_higher_and_stays_in_range() {
        let mut m = LevelMeter::new(SR);
        let quiet = *run(&mut m, 0.2, sine(440.0, 0.01)).last().unwrap();
        let mut m = LevelMeter::new(SR);
        let loud = *run(&mut m, 0.2, sine(440.0, 0.8)).last().unwrap();
        assert!(loud.level > quiet.level);
        assert!((0.0..=1.0).contains(&loud.level) && quiet.level > 0.0);
        // Garbage input is clamped, not propagated.
        let mut m = LevelMeter::new(SR);
        let odd = run(&mut m, 0.1, |_| f32::NAN);
        assert!(odd.iter().all(|l| l.level == 0.0));
    }

    #[test]
    fn exact_zeros_are_reported_as_silent_input_after_a_second() {
        let mut m = LevelMeter::new(SR);
        let levels = run(&mut m, 1.2, |_| 0.0);
        assert!(levels.iter().all(|l| l.level == 0.0));
        assert!(!levels[0].silent_input);
        assert!(levels.last().unwrap().silent_input);

        // Real (even very quiet) input is never reported as silent.
        let mut m = LevelMeter::new(SR);
        let levels = run(&mut m, 1.2, sine(200.0, 1e-5));
        assert!(levels.iter().all(|l| !l.silent_input));
    }
}
