//! Wall-clock exponential easing for the about-card animation.
//!
//! Same curve as PanDaPE-Maker's `motion.rs`: CPUI's built-in `Transition` scales its
//! duration by the size of the change and advances on CPUI's pass clock, which stretches
//! short animations on software-rendered frames. A plain exponential ease driven by
//! `Instant` deltas stays brisk: `tau = 0.042s` closes ~95% of the gap in ~126 ms.

pub const EASE_TAU: f32 = 0.042;

#[derive(Debug, Clone, Copy)]
pub struct Ease {
    pub current: f32,
    pub target: f32,
    tau: f32,
    settled: f32,
}

impl Ease {
    pub const fn new(at: f32, tau: f32, settled: f32) -> Self {
        Self {
            current: at,
            target: at,
            tau,
            settled,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn running(&self) -> bool {
        (self.target - self.current).abs() > self.settled
    }

    /// Advances by `dt` seconds (clamped to 50 ms so a slow frame never teleports).
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.running() {
            self.current = self.target;
            return false;
        }
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 || self.tau <= 0.0 {
            self.current = self.target;
            return false;
        }
        let fraction = 1.0 - (-dt / self.tau).exp();
        self.current += (self.target - self.current) * fraction;
        if (self.target - self.current).abs() <= self.settled {
            self.current = self.target;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Ease;

    #[test]
    fn closes_fast_without_overshoot() {
        let mut e = Ease::new(0.0, super::EASE_TAU, 0.004);
        e.set_target(1.0);
        let mut frames = 0;
        while e.step(1.0 / 60.0) {
            frames += 1;
            assert!(e.current <= 1.0);
            assert!(frames < 120);
        }
        assert_eq!(e.current, 1.0);
        assert!(frames <= 12, "settles within ~200 ms");
    }

    #[test]
    fn reverses_mid_flight() {
        let mut e = Ease::new(0.0, super::EASE_TAU, 0.004);
        e.set_target(1.0);
        for _ in 0..3 {
            e.step(1.0 / 60.0);
        }
        let mid = e.current;
        assert!(mid > 0.0 && mid < 1.0);
        e.set_target(0.0);
        e.step(1.0 / 60.0);
        assert!(e.current < mid);
    }
}
