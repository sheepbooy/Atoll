//! Closed-form damped harmonic oscillator physics for interruptible,
//! momentum-preserving island window transitions (Apple Dynamic Island feel).

use std::f64::consts::PI;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpringParams {
    /// Approximate natural period in seconds (matches SwiftUI `Spring(response:dampingFraction:)`).
    pub(crate) response: f64,
    /// Damping ratio ζ: `< 1.0` underdamped, `= 1.0` critical, `> 1.0` overdamped.
    pub(crate) damping_ratio: f64,
}

impl SpringParams {
    pub(crate) fn scaled(self, time_scale: f64) -> Self {
        Self {
            response: (self.response * time_scale.clamp(0.35, 1.8)).max(0.08),
            damping_ratio: self.damping_ratio,
        }
    }
}

/// Apple standard Dynamic Island elasticity presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpringPreset {
    ExpandWidth,
    ExpandHeight,
    CollapseWidth,
    CollapseHeight,
    ExpandedResize,
    CompactMorph,
}

impl SpringPreset {
    pub(crate) fn params(self) -> SpringParams {
        match self {
            // Width leads cleanly; height carries the subtle droplet overshoot.
            Self::ExpandWidth => SpringParams {
                response: 0.31,
                damping_ratio: 0.80,
            },
            Self::ExpandHeight => SpringParams {
                response: 0.37,
                damping_ratio: 0.74,
            },
            // Collapse pulls vertically first with no bounce, tucking horizontally right after.
            Self::CollapseWidth => SpringParams {
                response: 0.28,
                damping_ratio: 0.88,
            },
            Self::CollapseHeight => SpringParams {
                response: 0.23,
                damping_ratio: 0.94,
            },
            // In-place resizing between expanded panels avoids overshoot over heavy WebView content.
            Self::ExpandedResize => SpringParams {
                response: 0.30,
                damping_ratio: 0.96,
            },
            Self::CompactMorph => SpringParams {
                response: 0.26,
                damping_ratio: 0.80,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SpringAxis {
    pub(crate) value: f64,
    pub(crate) velocity: f64,
}

impl SpringAxis {
    /// Exact analytical solution from `(self.value, self.velocity)` toward `target` after `dt` seconds.
    pub(crate) fn evaluate(self, target: f64, params: SpringParams, dt: f64) -> Self {
        if !dt.is_finite() || dt <= 0.0 {
            return self;
        }
        let omega = 2.0 * PI / params.response.max(0.01);
        let zeta = params.damping_ratio.max(0.05);
        let u0 = self.value - target;
        let v0 = self.velocity;

        let (u, v) = if zeta < 1.0 - 1e-6 {
            let root = (1.0 - zeta * zeta).sqrt();
            let omega_d = omega * root;
            let decay = (-zeta * omega * dt).exp();
            let cos = (omega_d * dt).cos();
            let sin = (omega_d * dt).sin();
            let c1 = u0;
            let c2 = (v0 + zeta * omega * u0) / omega_d;
            let disp = decay * (c1 * cos + c2 * sin);
            let vel = decay
                * ((c2 * omega_d - c1 * zeta * omega) * cos
                    - (c1 * omega_d + c2 * zeta * omega) * sin);
            (disp, vel)
        } else if (zeta - 1.0).abs() <= 1e-6 {
            let decay = (-omega * dt).exp();
            let c1 = u0;
            let c2 = v0 + omega * u0;
            let disp = decay * (c1 + c2 * dt);
            let vel = decay * (c2 - omega * (c1 + c2 * dt));
            (disp, vel)
        } else {
            let root = (zeta * zeta - 1.0).sqrt();
            let r1 = -omega * (zeta - root);
            let r2 = -omega * (zeta + root);
            let c1 = (v0 - r2 * u0) / (r1 - r2);
            let c2 = u0 - c1;
            let e1 = (r1 * dt).exp();
            let e2 = (r2 * dt).exp();
            let disp = c1 * e1 + c2 * e2;
            let vel = c1 * r1 * e1 + c2 * r2 * e2;
            (disp, vel)
        };

        if !u.is_finite() || !v.is_finite() {
            return Self {
                value: target,
                velocity: 0.0,
            };
        }

        Self {
            value: target + u,
            velocity: v,
        }
    }

    pub(crate) fn is_settled(self, target: f64, pos_eps: f64, vel_eps: f64) -> bool {
        (self.value - target).abs() <= pos_eps && self.velocity.abs() <= vel_eps
    }
}

/// Returns `(params, velocity_per_unit_delta)` so an underdamped spring starting at
/// `value = base, velocity = delta * velocity_per_unit_delta` targeting `base` reaches
/// exact peak displacement `delta` at `t = out_secs` and settles back smoothly.
pub(crate) fn pulse_impulse_params(out_secs: f64, damping_ratio: f64) -> (SpringParams, f64) {
    let zeta = damping_ratio.clamp(0.55, 0.92);
    let out = out_secs.clamp(0.05, 0.60);
    let sqrt_term = (1.0 - zeta * zeta).sqrt();
    let theta = sqrt_term.atan2(zeta);
    let omega = theta / (out * sqrt_term);
    let response = 2.0 * PI / omega;
    let vel_per_unit = omega * (zeta * theta / sqrt_term).exp();
    (
        SpringParams {
            response,
            damping_ratio: zeta,
        },
        vel_per_unit,
    )
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct IslandMotionState {
    pub(crate) x: SpringAxis,
    pub(crate) y: SpringAxis,
    pub(crate) width: SpringAxis,
    pub(crate) height: SpringAxis,
    pub(crate) updated_at: Option<Instant>,
}

impl IslandMotionState {
    const INHERIT_MAX_AGE: Duration = Duration::from_millis(80);

    /// Returns `(vx, vy, vw, vh)` if a previous animated frame ran recently enough
    /// to carry live momentum across an interruption; otherwise zeroes all axes.
    pub(crate) fn inherited_velocities(&self, now: Instant) -> (f64, f64, f64, f64) {
        let Some(updated_at) = self.updated_at else {
            return (0.0, 0.0, 0.0, 0.0);
        };
        if now.saturating_duration_since(updated_at) <= Self::INHERIT_MAX_AGE {
            (
                self.x.velocity,
                self.y.velocity,
                self.width.velocity,
                self.height.velocity,
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn underdamped_expand_height_overshoots_mildly_and_settles() {
        let start = SpringAxis {
            value: 38.0,
            velocity: 0.0,
        };
        let target = 374.0;
        let params = SpringPreset::ExpandHeight.params();
        let mut max_ratio = 0.0_f64;
        for step in 0..=120 {
            let dt = step as f64 / 120.0 * 0.85;
            let state = start.evaluate(target, params, dt);
            let ratio = (state.value - start.value) / (target - start.value);
            if ratio > max_ratio {
                max_ratio = ratio;
            }
        }
        assert!(
            max_ratio > 1.015 && max_ratio < 1.05,
            "expected mild droplet overshoot, got {max_ratio}"
        );
        let settled = start.evaluate(target, params, 0.85);
        assert!(settled.is_settled(target, 0.5, 2.0), "got {settled:?}");
    }

    #[test]
    fn critical_and_collapse_springs_avoid_overshoot() {
        let start = SpringAxis {
            value: 0.0,
            velocity: 0.0,
        };
        for preset in [SpringPreset::ExpandedResize, SpringPreset::CollapseHeight] {
            let params = preset.params();
            let mut max_val = 0.0_f64;
            for step in 0..=100 {
                let dt = step as f64 / 100.0 * 0.8;
                let state = start.evaluate(1.0, params, dt);
                if state.value > max_val {
                    max_val = state.value;
                }
            }
            assert!(
                max_val <= 1.005,
                "{preset:?} overshot beyond threshold: {max_val}"
            );
            assert!(
                start
                    .evaluate(1.0, params, 0.8)
                    .is_settled(1.0, 0.005, 0.05),
                "{preset:?} failed to settle cleanly"
            );
        }
    }

    #[test]
    fn retargeting_preserves_position_and_velocity_continuity() {
        let start = SpringAxis {
            value: 132.0,
            velocity: 0.0,
        };
        let expand_params = SpringPreset::ExpandWidth.params();
        let mid = start.evaluate(560.0, expand_params, 0.12);
        assert!(mid.velocity > 0.0, "should still be expanding forward");

        // Interrupt and collapse back to 132pt carrying live momentum.
        let collapse_params = SpringPreset::CollapseWidth.params();
        let at_zero = mid.evaluate(132.0, collapse_params, 0.0);
        assert_eq!(at_zero.value, mid.value);
        assert_eq!(at_zero.velocity, mid.velocity);

        let slightly_later = mid.evaluate(132.0, collapse_params, 0.004);
        assert!(
            slightly_later.value > mid.value,
            "momentum should carry forward smoothly before turning back"
        );
        assert!(
            slightly_later.velocity < mid.velocity,
            "spring should decelerate toward new target"
        );
    }

    #[test]
    fn pulse_impulse_hits_exact_peak_at_out_time_and_returns_to_zero() {
        let out_secs = 0.13;
        let delta = 14.0;
        let (params, vel_per_unit) = pulse_impulse_params(out_secs, 0.76);
        let start = SpringAxis {
            value: 0.0,
            velocity: delta * vel_per_unit,
        };
        let peak = start.evaluate(0.0, params, out_secs);
        assert!(
            (peak.value - delta).abs() < 1e-6,
            "expected peak {delta}, got {}",
            peak.value
        );
        assert!(
            peak.velocity.abs() < 1e-4,
            "expected zero velocity at peak, got {}",
            peak.velocity
        );
        let settled = start.evaluate(0.0, params, 0.9);
        assert!(settled.is_settled(0.0, 0.25, 1.5), "got {settled:?}");
    }

    #[test]
    fn large_dt_remains_finite_and_settled() {
        let start = SpringAxis {
            value: 40.0,
            velocity: 1200.0,
        };
        for preset in [
            SpringPreset::ExpandWidth,
            SpringPreset::ExpandHeight,
            SpringPreset::CollapseWidth,
            SpringPreset::CollapseHeight,
            SpringPreset::ExpandedResize,
            SpringPreset::CompactMorph,
        ] {
            let end = start.evaluate(560.0, preset.params(), 10.0);
            assert!(end.value.is_finite() && end.velocity.is_finite());
            assert!(end.is_settled(560.0, 0.01, 0.01));
        }
    }

    #[test]
    fn motion_state_expires_stale_velocity() {
        let now = Instant::now();
        let state = IslandMotionState {
            x: SpringAxis {
                value: 100.0,
                velocity: 500.0,
            },
            y: SpringAxis {
                value: 0.0,
                velocity: 0.0,
            },
            width: SpringAxis {
                value: 300.0,
                velocity: -400.0,
            },
            height: SpringAxis {
                value: 200.0,
                velocity: 800.0,
            },
            updated_at: Some(now),
        };
        assert_eq!(
            state.inherited_velocities(now + Duration::from_millis(20)),
            (500.0, 0.0, -400.0, 800.0)
        );
        assert_eq!(
            state.inherited_velocities(now + Duration::from_millis(120)),
            (0.0, 0.0, 0.0, 0.0)
        );
    }
}
