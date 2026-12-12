//! Shared, deterministic motion curves. Time is normalized for scrubbing.

use std::f32::consts::{PI, TAU};

pub(crate) const VARIABLE_SLOT: f32 = 0.3333;
const BOUNCE_SECONDS: f32 = 0.21667 + 0.21667 + 0.26667;
const WIGGLE_SECONDS: f32 = 5.0 * 0.167;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Appear,
    Disappear,
    Bounce,
    Pulse,
    Variable,
    Scale,
    Wiggle,
    Rotate,
    Breathe,
    DrawOn,
    DrawOff,
    Replace,
    Shake,
    SpringBounce,
    LayerBounce,
    LayerRotate,
    VariableDraw,
    MagicReplace,
}
impl Effect {
    pub const ALL: [Self; 19] = [
        Self::None,
        Self::Appear,
        Self::Disappear,
        Self::Bounce,
        Self::Pulse,
        Self::Variable,
        Self::Scale,
        Self::Wiggle,
        Self::Rotate,
        Self::Breathe,
        Self::DrawOn,
        Self::DrawOff,
        Self::Replace,
        Self::Shake,
        Self::SpringBounce,
        Self::LayerBounce,
        Self::LayerRotate,
        Self::VariableDraw,
        Self::MagicReplace,
    ];
    // 1× timing reference: cosmictaserdev-creator/Jetpack_SF_Symbols,
    // SfSymbolEffect.kt at f2d22ed50937183de95b6e356e30ed2841e136ad.
    pub fn duration(self) -> f32 {
        match self {
            Self::None => 1.0,
            Self::Appear | Self::DrawOn | Self::DrawOff | Self::VariableDraw => 0.25,
            Self::Disappear => 0.1667,
            Self::Bounce | Self::LayerBounce | Self::SpringBounce => BOUNCE_SECONDS,
            Self::Pulse | Self::Rotate | Self::LayerRotate => 2.0,
            Self::Variable => 2.0 * VARIABLE_SLOT,
            Self::Scale => 1.0,
            Self::Wiggle | Self::Shake => WIGGLE_SECONDS,
            Self::Breathe => 3.0,
            Self::Replace | Self::MagicReplace => 0.5,
        }
    }
    fn default_delay(self) -> f32 {
        let seconds = match self {
            Self::Appear
            | Self::Bounce
            | Self::LayerBounce
            | Self::SpringBounce
            | Self::Pulse
            | Self::Rotate
            | Self::LayerRotate => 0.05,
            Self::Disappear => 0.0333,
            Self::Variable => VARIABLE_SLOT,
            Self::Scale
            | Self::Wiggle
            | Self::Shake
            | Self::Breathe
            | Self::Replace
            | Self::MagicReplace => 0.0,
            _ => return 0.15,
        };
        seconds / self.duration()
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Appear => "Appear",
            Self::Disappear => "Disappear",
            Self::Bounce => "Bounce",
            Self::Pulse => "Pulse",
            Self::Variable => "Variable opacity",
            Self::Scale => "Scale",
            Self::Wiggle => "Wiggle",
            Self::Rotate => "Rotate",
            Self::Breathe => "Breathe",
            Self::DrawOn => "Draw on",
            Self::DrawOff => "Draw off",
            Self::Replace => "Replace / fade",
            Self::Shake => "Shake",
            Self::SpringBounce => "Spring bounce",
            Self::LayerBounce => "Layer bounce",
            Self::LayerRotate => "Layer rotation",
            Self::VariableDraw => "Variable draw",
            Self::MagicReplace => "Magic replace",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerMode {
    Whole,
    Together,
    Sequential,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub effect: Effect,
    pub layers: LayerMode,
    pub direction: Direction,
    pub speed: f32,
    pub intensity: f32,
    pub delay: f32,
    pub reverse_order: bool,
    pub spring: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            effect: Effect::SpringBounce,
            layers: LayerMode::Whole,
            direction: Direction::Up,
            speed: 1.0,
            intensity: 1.0,
            delay: Effect::SpringBounce.default_delay(),
            reverse_order: false,
            // Off, so Bounce is a single hop and differs from Spring bounce, which is always springy.
            spring: false,
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub scale: f32,
    pub angle: f32,
    pub dx: f32,
    pub dy: f32,
    pub alpha: f32,
    pub secondary_alpha: f32,
    pub reveal: f32,
}
impl Default for Frame {
    fn default() -> Self {
        Self {
            scale: 1.0,
            angle: 0.0,
            dx: 0.0,
            dy: 0.0,
            alpha: 1.0,
            secondary_alpha: 1.0,
            reveal: 1.0,
        }
    }
}
fn spring_curve(t: f32) -> f32 {
    // Underdamped displacement, tapered to rest at the endpoint.
    (TAU * 2.0 * t).sin() * (-4.2 * t).exp() * (1.0 - t) * 2.1
}
fn directed(f: &mut Frame, amount: f32, direction: Direction) {
    match direction {
        Direction::Up => f.dy = -amount,
        Direction::Down => f.dy = amount,
        Direction::Left => f.dx = -amount,
        Direction::Right => f.dx = amount,
    }
}
fn curve(effect: Effect, progress: f32, motion: Motion) -> Frame {
    let t = progress.clamp(0.0, 1.0);
    let w = (t * PI).sin().max(0.0);
    let i = motion.intensity.clamp(0.0, 2.0);
    let mut f = Frame::default();
    let sign = if matches!(motion.direction, Direction::Down | Direction::Left) {
        -1.0
    } else {
        1.0
    };
    match effect {
        Effect::None => {}
        Effect::Appear => {
            f.alpha = t;
            f.scale = 1.0 - 0.35 * (1.0 - t) * i;
        }
        Effect::Disappear => {
            f.alpha = 1.0 - t;
            f.scale = 1.0 - 0.35 * t * i;
        }
        Effect::Bounce | Effect::LayerBounce | Effect::SpringBounce => {
            let b = if motion.spring || effect == Effect::SpringBounce {
                spring_curve(t)
            } else {
                w
            };
            directed(&mut f, 1.2 * b * i, motion.direction);
            f.scale = (1.0 + 0.22 * b * i).max(0.05);
        }
        Effect::Pulse => f.alpha = 1.0 - (0.65 * w * i).min(1.0),
        Effect::Variable => f.secondary_alpha = 1.0 - (0.85 * w * i).min(1.0),
        Effect::Scale => {
            // Each half of the existing scale curve takes 250 ms, with a 500 ms hold at the peak.
            let phase = t.min(0.25) + (t - 0.75).max(0.0);
            f.scale = 1.0 + 0.22 * (phase * TAU).sin().max(0.0) * i;
        }
        Effect::Wiggle => f.angle = (t * TAU * 3.0).sin() * 0.24 * w * i * sign,
        Effect::Rotate | Effect::LayerRotate => f.angle = t * TAU * i * sign,
        Effect::Breathe => f.scale = 1.0 + 0.12 * w * i,
        Effect::DrawOn => f.reveal = t,
        Effect::DrawOff => f.reveal = 1.0 - t,
        Effect::VariableDraw => f.reveal = t,
        Effect::Replace | Effect::MagicReplace => {
            f.alpha = (2.0 * t - 1.0).abs();
            directed(
                &mut f,
                if t < 0.5 {
                    4.0 * t * i
                } else {
                    -4.0 * (1.0 - t) * i
                },
                motion.direction,
            );
        }
        Effect::Shake => {
            // Always side to side; the direction setting would otherwise default it to vertical.
            f.dx = (t * TAU * 4.0).sin() * w * 2.6 * i;
        }
    }
    f
}
/// Legacy whole-symbol sampler, backed by the same motion curves.
pub fn sample(effect: Effect, progress: f32) -> Frame {
    curve(
        effect,
        progress,
        Motion {
            effect,
            spring: false,
            ..Motion::default()
        },
    )
}

impl Motion {
    pub fn set_effect(&mut self, effect: Effect) {
        if self.uses_default_delay() {
            self.delay = effect.default_delay();
        }
        self.effect = effect;
    }
    pub(crate) fn uses_default_delay(self) -> bool {
        self.delay == self.effect.default_delay()
    }
    pub fn effective_layers(self) -> LayerMode {
        match (self.effect, self.layers) {
            (Effect::LayerBounce, LayerMode::Whole) => LayerMode::Sequential,
            (Effect::LayerRotate, LayerMode::Whole) => LayerMode::Together,
            (_, mode) => mode,
        }
    }
    fn timeline(self, count: usize, seconds: f32) -> (f32, f32) {
        if self.effective_layers() != LayerMode::Sequential {
            return (seconds, 0.0);
        }
        let gaps = count.saturating_sub(1) as f32;
        if !self.uses_default_delay() {
            let gap = seconds * self.delay.clamp(0.0, 0.75);
            return (seconds + gaps * gap, gap);
        }
        let groups = count.max(1) as f32;
        let gap = match self.effect {
            Effect::Appear | Effect::Bounce | Effect::LayerBounce | Effect::SpringBounce => {
                0.05_f32.min(0.15 / groups)
            }
            Effect::Disappear => 0.0333_f32.min(0.1 / groups),
            Effect::Rotate | Effect::LayerRotate => 0.05_f32.min(0.2 / (groups + 1.0)),
            Effect::Variable => VARIABLE_SLOT.min(seconds / (groups + 1.0)),
            _ => self.delay * self.effect.duration(),
        };
        (seconds, gap)
    }
    pub fn duration(self, count: usize) -> f32 {
        self.duration_with_base(count, self.base_duration(count))
    }
    pub(crate) fn duration_with_base(self, count: usize, seconds: f32) -> f32 {
        self.timeline(count, seconds).0 / self.speed.clamp(0.1, 4.0)
    }
    fn base_duration(self, count: usize) -> f32 {
        if self.effect == Effect::Variable {
            (count.max(1) as f32 + 1.0) * VARIABLE_SLOT
        } else {
            self.effect.duration()
        }
    }
    pub fn layer_progress(self, progress: f32, index: usize, count: usize) -> f32 {
        self.layer_progress_with_base(progress, index, count, self.base_duration(count))
    }
    fn layer_progress_with_base(
        self,
        progress: f32,
        index: usize,
        count: usize,
        seconds: f32,
    ) -> f32 {
        let index = if self.reverse_order {
            count.saturating_sub(1).saturating_sub(index)
        } else {
            index
        };
        let (total, gap) = self.timeline(count, seconds);
        let offset = index as f32 * gap;
        let active = if self.uses_default_delay() && self.effect != Effect::Pulse {
            seconds - offset
        } else {
            seconds
        };
        ((progress.clamp(0.0, 1.0) * total - offset) / active.max(f32::EPSILON)).clamp(0.0, 1.0)
    }
    pub fn layer_frame(self, progress: f32, index: usize, count: usize) -> Frame {
        self.layer_frame_with_base(progress, index, count, self.base_duration(count))
    }
    pub(crate) fn layer_frame_with_base(
        self,
        progress: f32,
        index: usize,
        count: usize,
        seconds: f32,
    ) -> Frame {
        let mut f = curve(
            self.effect,
            self.layer_progress_with_base(progress, index, count, seconds),
            self,
        );
        if self.effect == Effect::Variable && self.effective_layers() != LayerMode::Whole {
            f.alpha = f.secondary_alpha;
            f.secondary_alpha = 1.0;
        }
        f
    }
    pub fn rust_snippet(self, name: &str) -> String {
        format!("use night_icons::{{Catalog, Motion, Effect, Direction, LayerMode, Style}};\nfn main() {{\n    let catalog = Catalog::new();\n    let icon = catalog.find({:?}).unwrap();\n    let glyph = catalog.glyph(icon, Style::default()).unwrap();\n    let motion = Motion {{ effect: Effect::{:?}, layers: LayerMode::{:?}, direction: Direction::{:?}, speed: {:?}, intensity: {:?}, delay: {:?}, reverse_order: {}, spring: {} }};\n    let image = glyph.render(128, Style::default(), motion, 0.35).unwrap();\n    // image contains premultiplied RGBA pixels.\n}}",name,self.effect,self.layers,self.direction,self.speed,self.intensity,self.delay,self.reverse_order,self.spring)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounce_is_not_spring_bounce_by_default() {
        let at = |effect| {
            curve(
                effect,
                0.3,
                Motion {
                    effect,
                    ..Motion::default()
                },
            )
            .dy
        };
        assert!(at(Effect::Bounce) < 0. && at(Effect::SpringBounce) != at(Effect::Bounce));
    }
    #[test]
    fn shake_moves_sideways_for_every_direction() {
        for direction in [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ] {
            let m = Motion {
                effect: Effect::Shake,
                direction,
                ..Motion::default()
            };
            let f = curve(Effect::Shake, 0.1, m);
            assert!(f.dx != 0. && f.dy == 0.);
        }
    }
    #[test]
    fn stagger() {
        let m = Motion {
            layers: LayerMode::Sequential,
            delay: 0.5,
            ..Motion::default()
        };
        assert_eq!(m.layer_progress(0.2, 1, 2), 0.0);
        assert!(m.layer_progress(0.2, 0, 2) > 0.0);
    }
    #[test]
    fn compose_bounce_staggers_inside_the_reference_duration() {
        let mut m = Motion {
            layers: LayerMode::Sequential,
            ..Motion::default()
        };
        m.set_effect(Effect::Bounce);
        let seconds = m.duration(6);
        assert!((seconds - 0.70001).abs() < 0.00001);
        assert_eq!(m.layer_progress(0.024 / seconds, 1, 6), 0.0);
        assert!(m.layer_progress(0.026 / seconds, 1, 6) > 0.0);
        assert_eq!(m.layer_progress(1.0, 5, 6), 1.0);
        m.delay = 0.5;
        m.set_effect(Effect::Pulse);
        assert_eq!(m.delay, 0.5);
        assert_eq!(m.duration(2), 3.0);
    }

    #[test]
    fn compose_scale_holds_the_existing_peak_for_half_a_second() {
        let effect = Effect::Scale;
        assert_eq!(effect.duration(), 1.0);
        assert_eq!(sample(effect, 0.25).scale, sample(effect, 0.75).scale);
        assert!(sample(effect, 0.125).scale < sample(effect, 0.25).scale);
        assert_eq!(sample(effect, 1.0).scale, 1.0);
    }
}
