//! Local catalog of supplied outline data. The renderer and effects are shared by all clients.
mod motion;
pub use motion::*;
use std::{
    collections::{HashMap, VecDeque},
    fmt::Write,
    sync::{Arc, Mutex},
};
use tiny_skia::{BlendMode, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};
const PACK: &[u8] = include_bytes!("../data/outlines.bin");
const METADATA: &[u8] = include_bytes!("../data/metadata.bin");
const CATEGORIES: usize = 0;
const COLORS: usize = 1;
const CATALOG: usize = 2;
const ALIASES: usize = 3;
const VARIANTS: usize = 4;
#[derive(Clone, Debug)]
pub struct Icon {
    pub name: &'static str,
    pub categories: Vec<usize>,
    pub tags: &'static str,
    pub since: &'static str,
    pub flags: u32,
    medium: (usize, usize),
    small: Option<(usize, usize)>,
    large: Option<(usize, usize)>,
}
impl Icon {
    pub fn restricted(&self) -> bool {
        self.flags & 1 != 0
    }
    pub fn category(&self) -> &'static str {
        self.categories
            .first()
            .and_then(|&i| categories().lines().nth(i))
            .unwrap_or("All")
    }
}
fn address(s: &str) -> Option<(usize, usize)> {
    let (a, b) = s.split_once(':')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}
fn u32_at(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize)
}
fn metadata_section(index: usize) -> Option<&'static str> {
    if METADATA.get(..8)? != b"SFCAT001" {
        return None;
    }
    let count = u32_at(METADATA, 8)?;
    if index >= count {
        return None;
    }
    let table: usize = 12;
    let mut start = table.checked_add(count.checked_mul(4)?)?;
    for section in 0..count {
        let end = start.checked_add(u32_at(
            METADATA,
            table.checked_add(section.checked_mul(4)?)?,
        )?)?;
        if section == index {
            return Some(std::str::from_utf8(METADATA.get(start..end)?).ok()?);
        }
        start = end;
    }
    None
}
pub fn categories() -> &'static str {
    metadata_section(CATEGORIES).expect("bundled symbol categories are valid")
}
#[derive(Default)]
struct Blocks {
    map: HashMap<usize, Arc<Vec<u8>>>,
    order: VecDeque<usize>,
}
pub struct Catalog {
    pub icons: Vec<Icon>,
    names: HashMap<&'static str, usize>,
    aliases: HashMap<&'static str, &'static str>,
    blocks: Mutex<Blocks>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self::new()
    }
}
impl Catalog {
    pub fn new() -> Self {
        let icons: Vec<_> = metadata_section(CATALOG)
            .expect("bundled symbol catalog is valid")
            .lines()
            .filter_map(|l| {
                let f: Vec<_> = l.split('|').collect();
                Some(Icon {
                    name: *f.first()?,
                    medium: address(f.get(1)?)?,
                    categories: f
                        .get(2)?
                        .split(',')
                        .filter_map(|s| s.parse().ok())
                        .collect(),
                    since: f.get(3)?,
                    flags: f.get(4)?.parse().ok()?,
                    tags: f.get(5)?,
                    small: f.get(8).and_then(|s| address(s)),
                    large: f.get(9).and_then(|s| address(s)),
                })
            })
            .collect();
        let names = icons.iter().enumerate().map(|(i, x)| (x.name, i)).collect();
        let aliases = metadata_section(ALIASES)
            .expect("bundled symbol aliases are valid")
            .lines()
            .filter_map(|l| l.split_once('|'))
            .collect();
        Self {
            icons,
            names,
            aliases,
            blocks: Mutex::new(Blocks::default()),
        }
    }
    pub fn find(&self, name: &str) -> Option<&Icon> {
        let i = self
            .names
            .get(name)
            .or_else(|| self.aliases.get(name).and_then(|n| self.names.get(n)))?;
        self.icons.get(*i)
    }
    pub fn search(&self, q: &str, category: usize) -> Vec<usize> {
        let q = q.to_lowercase();
        let tokens: Vec<_> = q.split_whitespace().collect();
        let mut out: Vec<_> = self
            .icons
            .iter()
            .enumerate()
            .filter(|(_, i)| category == 0 || i.categories.contains(&category))
            .filter_map(|(n, i)| {
                let name = i.name.to_lowercase();
                let tags = i.tags.to_lowercase();
                let mut score = 0;
                for &t in &tokens {
                    score += if name == t {
                        0
                    } else if name.starts_with(t) {
                        1
                    } else if name.contains(t) {
                        2
                    } else if tags.contains(t) {
                        3
                    } else {
                        return None;
                    };
                }
                Some((score, n))
            })
            .collect();
        out.sort_by_key(|&(score, n)| (score, self.icons[n].name));
        out.into_iter().map(|(_, n)| n).collect()
    }
    pub fn variants(&self, name: &str) -> Vec<&'static str> {
        metadata_section(VARIANTS)
            .unwrap_or_default()
            .lines()
            .find_map(|l| {
                let (a, b) = l.split_once('|')?;
                (a == name).then(|| b.split(';').collect())
            })
            .unwrap_or_default()
    }
    fn block(&self, i: usize) -> Option<Arc<Vec<u8>>> {
        let mut c = self.blocks.lock().ok()?;
        if let Some(v) = c.map.get(&i) {
            return Some(v.clone());
        }
        let n = u32_at(PACK, 0)?;
        if i >= n {
            return None;
        }
        let head = 4 + 4 * (n + 1);
        let a = u32_at(PACK, 4 + 4 * i)?;
        let b = u32_at(PACK, 8 + 4 * i)?;
        let data =
            Arc::new(miniz_oxide::inflate::decompress_to_vec(PACK.get(head + a..head + b)?).ok()?);
        if c.order.len() >= 12 {
            if let Some(old) = c.order.pop_front() {
                c.map.remove(&old);
            }
        }
        c.order.push_back(i);
        c.map.insert(i, data.clone());
        Some(data)
    }
    pub fn glyph(&self, icon: &Icon, style: Style) -> Option<Glyph> {
        let (b, o) = icon.medium;
        let bytes = self.block(b)?;
        let mut r = Reader { b: &bytes, p: o };
        let mut geo = Geometry::read(&mut r)?;
        let flags = r.byte()?;
        let wiggle = r.byte()?;
        let wiggle_angle = if wiggle == 9 { r.var()? } else { 0 };
        let rotation = r.byte()?;
        let mut anchors = vec![];
        for _ in 0..r.var()? {
            anchors.push([r.zz()? as f32 / 4096., r.zz()? as f32 / 4096.]);
        }
        let mut layers = vec![];
        let mut group = 0;
        for _ in 0..r.var()? {
            read_node(&mut r, &mut layers, &mut group, None)?;
        }
        let medium = contours(&geo, style.weight);
        let medium_bounds = bounds(&medium)?;
        let draw_seconds = if layers.iter().any(|layer| layer.ties.len() >= 2) {
            let regular = if style.weight == Weight::Regular {
                medium
            } else {
                contours(&geo, Weight::Regular)
            };
            let lengths: Vec<_> = regular
                .iter()
                .map(|contour| outline_length(contour))
                .collect();
            layers
                .iter()
                .map(|layer| {
                    (layer.ties.len() >= 2).then(|| {
                        let perimeter: f32 =
                            layer.contours.iter().filter_map(|&i| lengths.get(i)).sum();
                        stroke_draw_seconds(perimeter * (50.0 / 2048.0))
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        if let Some((b, o)) = match style.scale {
            Scale::Small => icon.small,
            Scale::Medium => None,
            Scale::Large => icon.large,
        } {
            let bytes = self.block(b)?;
            geo.optical(&mut Reader { b: &bytes, p: o })?;
        }
        let paths = contours(&geo, style.weight);
        let bounds = bounds(&paths)?;
        if layers.is_empty() {
            layers.push(Layer {
                contours: (0..paths.len()).collect(),
                group: 0,
                hierarchy: 0,
                color: 0,
                opacity: 1.,
                flags: 12,
                erase: false,
                ties: vec![],
                tags: vec![],
            });
        }
        let mut groups: Vec<_> = layers.iter().map(|l| l.group).collect();
        groups.sort_unstable();
        groups.dedup();
        for l in &mut layers {
            l.group = groups.iter().position(|g| *g == l.group).unwrap_or(0);
        }
        Some(Glyph {
            paths,
            layers,
            bounds,
            medium_bounds,
            exact: flags & 1 != 0,
            wiggle,
            wiggle_angle,
            rotation,
            anchors,
            groups: groups.len().max(1),
            draw_seconds,
            restricted: icon.restricted(),
        })
    }
}
struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}
impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let v = *self.b.get(self.p)?;
        self.p += 1;
        Some(v)
    }
    fn var(&mut self) -> Option<usize> {
        let mut v = 0;
        for i in 0..5 {
            let b = self.byte()?;
            v |= ((b & 127) as usize) << (7 * i);
            if b < 128 {
                return Some(v);
            }
        }
        None
    }
    fn zz(&mut self) -> Option<i32> {
        let v = self.var()? as u32;
        Some(((v >> 1) as i32) ^ -((v & 1) as i32))
    }
}
struct Geometry {
    ops: Vec<u8>,
    reg: Vec<i32>,
    lo: Vec<i32>,
    hi: Vec<i32>,
}
impl Geometry {
    fn read(r: &mut Reader) -> Option<Self> {
        let ops = (0..r.var()?)
            .map(|_| r.byte())
            .collect::<Option<Vec<_>>>()?;
        let n: usize = ops
            .iter()
            .map(|x| match x {
                0 | 1 => 1,
                2 => 3,
                _ => 0,
            })
            .sum();
        let (mut x, mut y) = (0, 0);
        let mut reg = vec![];
        for _ in 0..n {
            x += r.zz()?;
            y += r.zz()?;
            reg.extend([x, y]);
        }
        let lo = reg
            .iter()
            .map(|v| Some(*v + r.zz()?))
            .collect::<Option<Vec<_>>>()?;
        let hi = reg
            .iter()
            .map(|v| Some(*v + r.zz()?))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { ops, reg, lo, hi })
    }
    fn optical(&mut self, r: &mut Reader) -> Option<()> {
        for master in [&mut self.reg, &mut self.lo, &mut self.hi] {
            for axis in 0..2 {
                let s = r.zz()? as i64;
                let t = r.zz()?;
                for i in (axis..master.len()).step_by(2) {
                    master[i] = (((master[i] as i64 * s + 2048) >> 12) as i32) + t + r.zz()?;
                }
            }
        }
        Some(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Ultralight,
    Thin,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}
impl Weight {
    pub const ALL: [Self; 9] = [
        Self::Ultralight,
        Self::Thin,
        Self::Light,
        Self::Regular,
        Self::Medium,
        Self::Semibold,
        Self::Bold,
        Self::Heavy,
        Self::Black,
    ];
    fn value(self) -> f32 {
        [28.93, 112.72, 276.31, 400., 508., 590.8, 700., 858.4, 1000.][self as usize]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scale {
    Small,
    Medium,
    Large,
}
impl Scale {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Monochrome,
    Hierarchical,
    Palette,
    Multicolor,
}
impl Mode {
    pub const ALL: [Self; 4] = [
        Self::Monochrome,
        Self::Hierarchical,
        Self::Palette,
        Self::Multicolor,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Style {
    pub weight: Weight,
    pub scale: Scale,
    pub mode: Mode,
    pub tint: [u8; 4],
    pub accent: [u8; 4],
    pub tertiary: [u8; 4],
}
impl Default for Style {
    fn default() -> Self {
        Self {
            weight: Weight::Regular,
            scale: Scale::Medium,
            mode: Mode::Monochrome,
            tint: [242, 242, 247, 255],
            accent: [135, 220, 245, 255],
            tertiary: [194, 242, 255, 255],
        }
    }
}
#[derive(Clone, Copy, Debug)]
enum Cmd {
    M(f32, f32),
    L(f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}
fn contours(g: &Geometry, w: Weight) -> Vec<Vec<Cmd>> {
    let w = w.value();
    let (src, t) = if w >= 400. {
        (&g.hi, (w - 400.) / 600.)
    } else {
        (&g.lo, (400. - w) / 399.)
    };
    let p: Vec<_> = g
        .reg
        .iter()
        .zip(src)
        .enumerate()
        .map(|(i, (&a, &b))| (a as f32 + t * (b - a) as f32) * if i % 2 == 0 { 1. } else { -1. })
        .collect();
    let (mut k, mut cur, mut result) = (0, vec![], vec![]);
    for op in &g.ops {
        match op {
            0 => {
                cur.push(Cmd::M(p[k], p[k + 1]));
                k += 2
            }
            1 => {
                cur.push(Cmd::L(p[k], p[k + 1]));
                k += 2
            }
            2 => {
                cur.push(Cmd::C(
                    p[k],
                    p[k + 1],
                    p[k + 2],
                    p[k + 3],
                    p[k + 4],
                    p[k + 5],
                ));
                k += 6
            }
            _ => {
                cur.push(Cmd::Z);
                result.push(std::mem::take(&mut cur));
            }
        }
    }
    result
}
fn path<'a>(cmds: impl Iterator<Item = &'a Cmd>) -> Option<Path> {
    let mut b = PathBuilder::new();
    for c in cmds {
        match *c {
            Cmd::M(x, y) => b.move_to(x, y),
            Cmd::L(x, y) => b.line_to(x, y),
            Cmd::C(a, b1, c, d, e, f) => b.cubic_to(a, b1, c, d, e, f),
            Cmd::Z => b.close(),
        }
    }
    b.finish()
}
fn bounds(p: &[Vec<Cmd>]) -> Option<[f32; 4]> {
    let path = path(p.iter().flatten())?;
    let b = path.compute_tight_bounds()?;
    Some([b.left(), b.top(), b.right(), b.bottom()])
}
fn outline_length(contour: &[Cmd]) -> f32 {
    let mut point = [0.0_f32; 2];
    let mut length = 0.0;
    let distance = |[x, y]: [f32; 2], [a, b]: [f32; 2]| (x - a).hypot(y - b);
    for cmd in contour {
        match *cmd {
            Cmd::M(x, y) => point = [x, y],
            Cmd::L(x, y) => {
                length += distance(point, [x, y]);
                point = [x, y];
            }
            Cmd::C(x1, y1, x2, y2, x, y) => {
                let mut previous = point;
                for step in 1..=8 {
                    let t = step as f32 / 8.0;
                    let u = 1.0 - t;
                    let sample = |start, a, b, end| {
                        u.powi(3) * start + 3.0 * u * t * (u * a + t * b) + t.powi(3) * end
                    };
                    let next = [sample(point[0], x1, x2, x), sample(point[1], y1, y2, y)];
                    length += distance(previous, next);
                    previous = next;
                }
                point = [x, y];
            }
            Cmd::Z => {}
        }
    }
    length
}

// Jetpack_SF_Symbols derives the draw duration from the stroke length at 100 pt.
fn stroke_draw_seconds(length: f32) -> f32 {
    let (mut low, mut high) = (0.0_f32, 1.0_f32);
    let normalized_length = length / 581.79;
    for _ in 0..30 {
        let mid = (low + high) * 0.5;
        let predicted = 0.7 * mid.powi(3) - 0.27 * mid.powi(2) + 0.57 * mid;
        if predicted < normalized_length {
            low = mid;
        } else {
            high = mid;
        }
    }
    let u = (low + high) * 0.5;
    let progress = 0.81 * u + 0.96 * u.powi(2) - 0.77 * u.powi(3);
    (8.0 + 52.0 * progress) / 60.0
}
#[derive(Clone, Debug)]
pub struct Layer {
    pub contours: Vec<usize>,
    pub group: usize,
    pub hierarchy: i8,
    pub color: u8,
    pub opacity: f32,
    pub flags: u8,
    pub erase: bool,
    pub ties: Vec<[f32; 2]>,
    pub tags: Vec<usize>,
}
fn read_node(
    r: &mut Reader,
    layers: &mut Vec<Layer>,
    next: &mut usize,
    parent: Option<usize>,
) -> Option<()> {
    let flags = r.byte()?;
    let mf = r.byte()?;
    let color = r.byte()?;
    let opacity = r.byte()? as f32 / 100.;
    let ties = (0..r.var()?)
        .map(|_| Some([r.zz()? as f32 / 1024., r.zz()? as f32 / 1024.]))
        .collect::<Option<Vec<_>>>()?;
    let contours = (0..r.var()?).map(|_| r.var()).collect::<Option<Vec<_>>>()?;
    let tags = (0..r.var()?).map(|_| r.var()).collect::<Option<Vec<_>>>()?;
    let n = r.var()?;
    let group = parent.unwrap_or_else(|| {
        let g = *next;
        *next += 1;
        g
    });
    if n == 0 {
        layers.push(Layer {
            contours,
            group,
            hierarchy: ((mf >> 2) & 3) as i8 - 1,
            color,
            opacity,
            flags,
            erase: mf & 1 != 0,
            ties,
            tags,
        });
    } else {
        let together = if parent.is_some() || flags & 32 != 0 {
            Some(group)
        } else {
            None
        };
        for _ in 0..n {
            read_node(r, layers, next, together)?;
        }
    }
    Some(())
}
#[derive(Clone)]
pub struct Glyph {
    paths: Vec<Vec<Cmd>>,
    pub layers: Vec<Layer>,
    bounds: [f32; 4],
    medium_bounds: [f32; 4],
    pub exact: bool,
    pub wiggle: u8,
    pub wiggle_angle: usize,
    pub rotation: u8,
    pub anchors: Vec<[f32; 2]>,
    pub groups: usize,
    draw_seconds: Vec<Option<f32>>,
    pub restricted: bool,
}
fn color(l: &Layer, s: Style) -> Option<[u8; 4]> {
    let name = metadata_section(COLORS)
        .and_then(|colors| colors.lines().nth(l.color as usize))
        .unwrap_or("tintColor");
    if name == "hidden" || name == "erase" || (l.erase && s.mode == Mode::Monochrome) {
        return None;
    }
    let mut c = s.tint;
    match s.mode {
        Mode::Monochrome => {}
        Mode::Hierarchical | Mode::Palette => {
            if l.hierarchy < 0 {
                return None;
            }
            if s.mode == Mode::Palette {
                c = match l.hierarchy {
                    1 => s.accent,
                    2 => s.tertiary,
                    _ => s.tint,
                }
            } else {
                c[3] = (c[3] as f32 * [1., 0.5, 0.25][(l.hierarchy as usize).min(2)]) as u8;
            }
        }
        Mode::Multicolor => {
            let hex = match name {
                "white" => 0xffffff,
                "black" => 0,
                "systemGreenColor" => 0x34c759,
                "systemRedColor" => 0xff3b30,
                "systemOrangeColor" => 0xff9500,
                "systemBlueColor" => 0x007aff,
                "systemYellowColor" => 0xffcc00,
                "systemIndigoColor" => 0x5856d6,
                "systemCyanColor" => 0x32ade6,
                "systemGrayColor" => 0x8e8e93,
                "systemBrownColor" => 0xa2845e,
                "systemPinkColor" => 0xff2d55,
                "systemTealColor" => 0x30b0c7,
                "systemPurpleColor" => 0xaf52de,
                "systemMintColor" => 0x00c7be,
                _ => u32::from_str_radix(name.trim_start_matches('#'), 16).unwrap_or(u32::MAX),
            };
            if hex != u32::MAX {
                c = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, c[3]];
            }
            c[3] = (c[3] as f32 * l.opacity.clamp(0., 1.)) as u8;
        }
    }
    Some(c)
}
fn center(b: [f32; 4]) -> [f32; 2] {
    [(b[0] + b[2]) / 2., (b[1] + b[3]) / 2.]
}
fn transform(pivot: [f32; 2], origin: [f32; 2], scale: f32, size: f32, f: Frame) -> Transform {
    let (sin, cos) = f.angle.sin_cos();
    let a = scale * f.scale * cos;
    let b = scale * f.scale * sin;
    let x = size / 2. + (pivot[0] - origin[0]) * scale + f.dx * size / 24.;
    let y = size / 2. + (pivot[1] - origin[1]) * scale + f.dy * size / 24.;
    Transform::from_row(
        a,
        b,
        -b,
        a,
        x - a * pivot[0] + b * pivot[1],
        y - b * pivot[0] - a * pivot[1],
    )
}
fn paint(c: [u8; 4], erase: bool) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    if erase {
        p.blend_mode = BlendMode::DestinationOut;
    }
    p
}
fn clip_reveal(pix: &mut Pixmap, ties: &[[f32; 2]], progress: f32, b: [f32; 4], tf: Transform) {
    if progress >= 0.999 {
        return;
    }
    if ties.len() < 2 {
        for px in pix.data_mut() {
            *px = (*px as f32 * progress.clamp(0., 1.)) as u8;
        }
        return;
    }
    let q: Vec<_> = ties
        .iter()
        .map(|[u, v]| {
            let x = b[0] + u * (b[2] - b[0]);
            let y = b[1] + v * (b[3] - b[1]);
            [tf.sx * x + tf.kx * y + tf.tx, tf.ky * x + tf.sy * y + tf.ty]
        })
        .collect();
    let lengths: Vec<_> = q
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .collect();
    let total: f32 = lengths.iter().sum();
    if total < 0.001 {
        return;
    }
    let width = pix.width() as usize;
    for (i, px) in pix.data_mut().chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        let (x, y) = ((i % width) as f32 + 0.5, (i / width) as f32 + 0.5);
        let (mut best, mut along, mut base) = (f32::INFINITY, 0., 0.);
        for (j, w) in q.windows(2).enumerate() {
            let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
            let len = lengths[j];
            let t = if len > 0.001 {
                ((x - w[0][0]) * dx + (y - w[0][1]) * dy) / (len * len)
            } else {
                0.
            };
            let t = t.clamp(0., 1.);
            let d = (x - w[0][0] - dx * t).powi(2) + (y - w[0][1] - dy * t).powi(2);
            if d < best {
                best = d;
                along = base + len * t;
            }
            base += len;
        }
        let a = ((progress * total - along) * 0.8 + 0.5).clamp(0., 1.);
        for v in px {
            *v = (*v as f32 * a) as u8;
        }
    }
}
impl Glyph {
    fn motion_base_seconds(&self, effect: Effect) -> f32 {
        if effect != Effect::Variable {
            return effect.duration();
        }
        let tagged = self
            .layers
            .iter()
            .filter(|layer| layer.flags & (64 | 128) != 0)
            .count();
        let count = if tagged > 0 {
            tagged
        } else {
            self.layers
                .iter()
                .filter(|layer| layer.hierarchy >= 0 && !layer.erase)
                .count()
        };
        (count.max(1) as f32 + 1.0) * motion::VARIABLE_SLOT
    }

    fn draw_timing(&self, motion: Motion) -> Option<(f32, Vec<(f32, f32)>)> {
        if !matches!(
            motion.effect,
            Effect::DrawOn | Effect::DrawOff | Effect::VariableDraw
        ) {
            return None;
        }
        let fallback = if motion.effect == Effect::DrawOff {
            Effect::Disappear
        } else {
            Effect::Appear
        }
        .duration();
        let mut layers: Vec<_> = self
            .layers
            .iter()
            .enumerate()
            .map(|(index, _)| {
                (
                    0.0,
                    self.draw_seconds
                        .get(index)
                        .copied()
                        .flatten()
                        .unwrap_or(fallback),
                )
            })
            .collect();
        let sequential = motion.effective_layers() == LayerMode::Sequential;
        let longest = layers.iter().map(|layer| layer.1).fold(0.25_f32, f32::max);
        if !sequential {
            return Some((longest, layers));
        }
        let group_count = self.groups.max(1);
        let mut groups = vec![0.0_f32; group_count];
        let group_index = |group: usize| {
            let group = group.min(group_count - 1);
            if motion.reverse_order {
                group_count - 1 - group
            } else {
                group
            }
        };
        for (layer, window) in self.layers.iter().zip(&layers) {
            let group = &mut groups[group_index(layer.group)];
            *group = group.max(window.1);
        }
        let mut total = 0.0;
        let mut last_group_end = 0.0_f32;
        for group in &mut groups {
            let start = total;
            last_group_end = last_group_end.max(start + *group);
            total += if motion.uses_default_delay() {
                *group
            } else {
                longest * motion.delay.clamp(0.0, 0.75)
            };
            *group = start;
        }
        for (layer, window) in self.layers.iter().zip(&mut layers) {
            window.0 = groups[group_index(layer.group)];
        }
        Some((last_group_end.max(fallback), layers))
    }

    pub fn animation_duration(&self, motion: Motion) -> f32 {
        if let Some((seconds, _)) = self.draw_timing(motion) {
            seconds / motion.speed.clamp(0.1, 4.0)
        } else {
            motion.duration_with_base(self.groups, self.motion_base_seconds(motion.effect))
        }
    }

    fn layer_path(&self, l: &Layer) -> Option<Path> {
        path(
            l.contours
                .iter()
                .filter_map(|&i| self.paths.get(i))
                .flatten(),
        )
    }
    pub fn render(
        &self,
        size: u32,
        style: Style,
        motion: Motion,
        progress: f32,
    ) -> Option<Vec<u8>> {
        let size = size.clamp(16, 1024);
        let mut pix = Pixmap::new(size, size)?;
        let s = size as f32;
        let b = self.bounds;
        let origin = center(b);
        let fit = self.medium_bounds;
        let scale = s * 0.70 / (fit[2] - fit[0]).max(fit[3] - fit[1]).max(1.);
        let independent = motion.effective_layers() != LayerMode::Whole;
        if style.mode == Mode::Monochrome
            && motion.effect == Effect::None
            && !self.layers.iter().any(|l| l.erase)
        {
            let p = path(self.paths.iter().flatten())?;
            pix.fill_path(
                &p,
                &paint(style.tint, false),
                FillRule::Winding,
                transform(origin, origin, scale, s, Frame::default()),
                None,
            );
            return Some(pix.data().to_vec());
        }
        let seconds = self.motion_base_seconds(motion.effect);
        let draw_timing = self.draw_timing(motion);
        for (index, l) in self.layers.iter().enumerate() {
            let Some(p) = self.layer_path(l) else {
                continue;
            };
            let mut f = motion.layer_frame_with_base(progress, l.group, self.groups, seconds);
            if let Some((total, layers)) = &draw_timing {
                let (start, duration) = layers[index];
                let phase = ((progress.clamp(0.0, 1.0) * total - start) / duration).clamp(0.0, 1.0);
                f.reveal = if motion.effect == Effect::DrawOff {
                    1.0 - phase
                } else {
                    phase
                };
            }
            if independent
                && matches!(motion.effect, Effect::Rotate | Effect::LayerRotate)
                && self.layers.iter().any(|l| l.flags & 8 != 0)
                && l.flags & 8 == 0
            {
                f.angle = 0.;
            }
            if independent && motion.effect == Effect::Pulse && l.flags & 4 == 0 {
                f.alpha = 1.;
            }
            if motion.effect == Effect::Variable
                && motion.layers == LayerMode::Whole
                && (l.flags & (64 | 128) != 0 || l.hierarchy > 0)
            {
                f.alpha *= f.secondary_alpha;
            }
            if motion.effect == Effect::VariableDraw && l.flags & 64 == 0 && l.ties.is_empty() {
                f.reveal = 1.;
            }
            let pivot = if independent {
                let r = p.bounds();
                [(r.left() + r.right()) / 2., (r.top() + r.bottom()) / 2.]
            } else {
                origin
            };
            let tf = transform(pivot, origin, scale, s, f);
            if l.erase {
                pix.fill_path(
                    &p,
                    &paint([0, 0, 0, (f.alpha * 255.) as u8], true),
                    FillRule::Winding,
                    tf,
                    None,
                );
            }
            let Some(mut c) = color(l, style) else {
                continue;
            };
            c[3] = (c[3] as f32 * f.alpha.clamp(0., 1.)) as u8;
            if f.reveal < 0.999 {
                let mut layer = Pixmap::new(size, size)?;
                layer.fill_path(&p, &paint(c, false), FillRule::Winding, tf, None);
                clip_reveal(&mut layer, &l.ties, f.reveal, b, tf);
                pix.draw_pixmap(
                    0,
                    0,
                    layer.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            } else {
                pix.fill_path(&p, &paint(c, false), FillRule::Winding, tf, None);
            }
        }
        Some(pix.data().to_vec())
    }
    pub fn replace(
        &self,
        target: &Glyph,
        size: u32,
        style: Style,
        motion: Motion,
        progress: f32,
        magic: bool,
    ) -> Option<Vec<u8>> {
        let t = progress.clamp(0., 1.);
        let t = t * t * (3. - 2. * t);
        let idle = Motion {
            effect: Effect::None,
            ..motion
        };
        if magic
            && self.paths.len() == target.paths.len()
            && self.layers.len() == target.layers.len()
            && self
                .layers
                .iter()
                .zip(&target.layers)
                .all(|(a, b)| a.contours == b.contours && a.tags.iter().any(|x| b.tags.contains(x)))
        {
            let mut g = target.clone();
            let lerp = |a: f32, b: f32| a + (b - a) * t;
            let mut compatible = true;
            for ((out, a), b) in g.paths.iter_mut().zip(&self.paths).zip(&target.paths) {
                if a.len() != b.len() {
                    compatible = false;
                    break;
                }
                for ((o, a), b) in out.iter_mut().zip(a).zip(b) {
                    *o = match (*a, *b) {
                        (Cmd::M(a, b), Cmd::M(c, d)) => Cmd::M(lerp(a, c), lerp(b, d)),
                        (Cmd::L(a, b), Cmd::L(c, d)) => Cmd::L(lerp(a, c), lerp(b, d)),
                        (Cmd::C(a, b, c, d, e, f), Cmd::C(g, h, i, j, k, l)) => Cmd::C(
                            lerp(a, g),
                            lerp(b, h),
                            lerp(c, i),
                            lerp(d, j),
                            lerp(e, k),
                            lerp(f, l),
                        ),
                        (Cmd::Z, Cmd::Z) => Cmd::Z,
                        _ => {
                            compatible = false;
                            *b
                        }
                    };
                }
            }
            if compatible {
                for i in 0..4 {
                    g.bounds[i] = lerp(self.bounds[i], target.bounds[i]);
                    g.medium_bounds[i] = lerp(self.medium_bounds[i], target.medium_bounds[i]);
                }
                return g.render(size, style, idle, 0.);
            }
        }
        let a = self.render(size, style, idle, 0.)?;
        let b = target.render(size, style, idle, 0.)?;
        Some(
            a.into_iter()
                .zip(b)
                .map(|(a, b)| (a as f32 * (1. - t) + b as f32 * t).round() as u8)
                .collect(),
        )
    }
    pub fn svg(&self, style: Style, size: u32) -> String {
        let b = self.bounds;
        let dim = (b[2] - b[0]).max(b[3] - b[1]).max(1.);
        let c = center(b);
        let mut body = String::new();
        let mut defs = String::new();
        for (i, l) in self.layers.iter().enumerate() {
            let mut d = String::new();
            for p in l.contours.iter().filter_map(|&j| self.paths.get(j)) {
                for cmd in p {
                    match *cmd {
                        Cmd::M(x, y) => {
                            let _ = write!(d, "M{x} {y} ");
                        }
                        Cmd::L(x, y) => {
                            let _ = write!(d, "L{x} {y} ");
                        }
                        Cmd::C(a, b, c, e, f, g) => {
                            let _ = write!(d, "C{a} {b} {c} {e} {f} {g} ");
                        }
                        Cmd::Z => d.push_str("Z "),
                    }
                }
            }
            if l.erase {
                let _=write!(defs,"<mask id=\"cut{i}\" maskUnits=\"userSpaceOnUse\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"white\"/><path d=\"{d}\" fill=\"black\"/></mask>",c[0]-dim,c[1]-dim,dim*2.,dim*2.,c[0]-dim,c[1]-dim,dim*2.,dim*2.);
                body = format!("<g mask=\"url(#cut{i})\">{body}</g>");
            }
            if let Some([r, g, b, a]) = color(l, style) {
                let _ = write!(
                    body,
                    "<path d=\"{d}\" fill=\"#{r:02x}{g:02x}{b:02x}\" fill-opacity=\"{}\"/>",
                    a as f32 / 255.
                );
            }
        }
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{size}\" height=\"{size}\" viewBox=\"{} {} {dim} {dim}\"><defs>{defs}</defs>{body}</svg>",c[0]-dim/2.,c[1]-dim/2.)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_catalog() {
        let c = Catalog::new();
        assert_eq!(c.icons.len(), 8526);
        for name in ["heart.fill", "bell", "fan.desk", "wifi", "cloud.sun"] {
            if let Some(i) = c.find(name) {
                let g = c.glyph(i, Style::default()).unwrap();
                let p = g
                    .render(
                        64,
                        Style::default(),
                        Motion {
                            effect: Effect::None,
                            ..Motion::default()
                        },
                        0.,
                    )
                    .unwrap();
                assert!(p.chunks_exact(4).any(|x| x[3] > 0));
            }
        }
    }
    #[test]
    fn masters() {
        let c = Catalog::new();
        let i = c.find("heart.fill").unwrap();
        for scale in Scale::ALL {
            for weight in Weight::ALL {
                assert!(c
                    .glyph(
                        i,
                        Style {
                            scale,
                            weight,
                            ..Style::default()
                        }
                    )
                    .is_some());
            }
        }
    }
    #[test]
    fn compose_draw_timing_uses_stroke_length_and_separate_group_windows() {
        assert!((stroke_draw_seconds(0.0) - 8.0 / 60.0).abs() < 0.0001);
        assert!((stroke_draw_seconds(581.79) - 1.0).abs() < 0.0001);
        let catalog = Catalog::new();
        let mut glyph = catalog
            .glyph(catalog.find("bell.badge.fill").unwrap(), Style::default())
            .unwrap();
        glyph.draw_seconds = glyph
            .layers
            .iter()
            .map(|layer| Some(if layer.group == 0 { 0.3 } else { 0.45 }))
            .collect();
        let mut motion = Motion::default();
        motion.set_effect(Effect::DrawOn);
        assert!((glyph.animation_duration(motion) - 0.45).abs() < 0.0001);
        motion.layers = LayerMode::Sequential;
        let (seconds, windows) = glyph.draw_timing(motion).unwrap();
        assert!((seconds - 0.75).abs() < 0.0001);
        assert!(glyph.layers.iter().zip(windows).all(|(layer, (start, _))| {
            (start - if layer.group == 0 { 0.0 } else { 0.3 }).abs() < 0.0001
        }));
    }
}
