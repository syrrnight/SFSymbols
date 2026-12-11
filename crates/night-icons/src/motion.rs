//! Shared, deterministic motion curves. Time is normalized for scrubbing.

use std::f32::consts::{PI, TAU};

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
    pub fn duration(self) -> f32 {
        match self {
            Self::Rotate | Self::LayerRotate | Self::Variable => 1.6,
            Self::Breathe => 2.4,
            Self::DrawOn | Self::DrawOff => 1.4,
            Self::SpringBounce | Self::LayerBounce => 1.3,
            _ => 1.0,
        }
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
            delay: 0.15,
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
        Effect::Scale => f.scale = 1.0 + 0.22 * w * i,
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
    pub fn effective_layers(self) -> LayerMode {
        match (self.effect, self.layers) {
            (Effect::LayerBounce, LayerMode::Whole) => LayerMode::Sequential,
            (Effect::LayerRotate, LayerMode::Whole) => LayerMode::Together,
            (_, mode) => mode,
        }
    }
    fn span(self, count: usize) -> f32 {
        if self.effective_layers() == LayerMode::Sequential {
            1.0 + self.delay.clamp(0.0, 0.75) * count.saturating_sub(1) as f32
        } else {
            1.0
        }
    }
    pub fn duration(self, count: usize) -> f32 {
        self.effect.duration() * self.span(count) / self.speed.clamp(0.1, 4.0)
    }
    pub fn layer_progress(self, progress: f32, index: usize, count: usize) -> f32 {
        let index = if self.reverse_order {
            count.saturating_sub(1).saturating_sub(index)
        } else {
            index
        };
        let offset = if self.effective_layers() == LayerMode::Sequential {
            index as f32 * self.delay.clamp(0.0, 0.75)
        } else {
            0.0
        };
        (progress.clamp(0.0, 1.0) * self.span(count) - offset).clamp(0.0, 1.0)
    }
    pub fn layer_frame(self, progress: f32, index: usize, count: usize) -> Frame {
        let mut f = curve(
            self.effect,
            self.layer_progress(progress, index, count),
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
}
