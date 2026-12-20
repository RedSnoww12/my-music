//! La tête : visage, coiffures, couvre-chefs et mèches qui suivent le
//! mouvement. Tout est posé autour d'un crâne de rayon 1.

use super::look::{CLOTHES, HAIRS, Hair, Hat, Look, SKINS, color, rgb};
use super::pose::{Pose, up};
use super::shape::{CLOTH, Loft, ONE, Shape};
use super::space::{V3, ease, lerp, turn, v};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const HEAD: u8 = 1;
const PIVOT: u8 = 2;
const EYE: u8 = 4;
const GAZE: u8 = 6;
const BROW: u8 = 8;
/// Nombre de repères pris par le corps entier.
pub const SPACES: usize = 14;
pub const SIDES: [f32; 2] = [-1.0, 1.0];

/// Couleurs partagées avec le corps.
pub struct Skin {
    pub skin: u8,
    pub trim: u8,
    pub shoe: u8,
    pub ink: u8,
    pub white: u8,
    /// Diodes du casque, de la couleur du titre.
    pub lit: u8,
}

pub struct Head {
    lids: [Loft; 2],
    smile: Loft,
    tongue: Loft,
    chains: Vec<Chain>,
}

/// Une mèche souple : six points reliés, qui tombent et se balancent.
struct Chain {
    at: V3,
    len: f32,
    r: f32,
    flat: f32,
    loft: Loft,
    p: [V3; 6],
    v: [V3; 6],
    set: bool,
}

/// Le reste du corps, que les mèches ne traversent pas.
pub struct Around {
    pub skull: V3,
    pub base: V3,
    pub up: V3,
    pub front: V3,
    pub trunk: f32,
    pub depth: f32,
    pub radius: f32,
}

fn mix(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| lerp(a[i], b[i], k))
}
pub fn darker(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| (v * k).min(255.0))
}
fn dots<const N: usize>(f: impl Fn(f32) -> V3) -> [V3; N] {
    std::array::from_fn(|i| f(i as f32 / (N - 1) as f32))
}

/// Bord des cheveux, selon l'angle `f` depuis le visage.
fn side(f: f32, y: f32) -> f32 {
    lerp(y, -0.27, ease((f - 0.78) / 0.66)) - 0.42 * ease((f - 1.42) / 0.76)
}

struct Shell {
    r: f32,
    wave: f32,
    flare: f32,
    wrap: bool,
}

/// Calotte ondulée, raie décalée et pointes rentrées.
fn shell(s: &mut Shape, mat: u8, edge: impl Fn(f32, f32) -> f32, o: Shell) {
    let l = s.loft((15, 40), mat, HEAD);
    for j in 0..40 {
        let a = TAU * j as f32 / 40.0;
        let h = edge(a.min(TAU - a), a);
        let end = (h / o.r).clamp(0.0, 1.0).acos() + up(-h);
        for i in 0..15_usize {
            let k = (i as f32 / 12.0).min(1.0);
            let (t, theta) = (end * k, a + 0.32 * (1.0 - k));
            let y = o.r * t.min(FRAC_PI_2).cos() - up(t - FRAC_PI_2);
            let b = t.min(FRAC_PI_2).sin();
            let tuck = [0.96, 0.81].get(i.wrapping_sub(13)).copied().unwrap_or(1.0);
            let round = if o.wrap && y < 0.0 { (1.0 - y * y * 0.873).max(0.05).sqrt() } else { 1.0 };
            let wave = o.wave * (0.5 + 0.5 * (13.0 * a + 0.7 * (5.0 * a).sin()).cos()) * b;
            let d = round * b * (o.r + wave + o.flare * up(-y)) * tuck;
            let part = -0.045 * (1.0 - b) * o.wave * 20.0;
            let y = y * 0.98 + if i == 14 { 0.065 } else { 0.0 };
            s.put(l, i, j, v(theta.sin() * d + part, y, theta.cos() * d));
        }
    }
    s.done(l);
}

impl Head {
    pub fn new(s: &mut Shape, look: &Look, c: &Skin) -> Self {
        let (skin, hair) = (color(SKINS, look.skin), color(HAIRS, look.hair_color));
        let dark = s.mat(hair, 30.0);
        let light = s.mat(darker(hair, 1.19), 32.0);
        let l = s.loft((20, 28), c.skin, HEAD);
        for i in 0..20 {
            let (r, y) = (PI * i as f32 / 19.0).sin_cos();
            let y = -y;
            let k = 1.0 + 0.07 * ease(-y * 3.0) - 0.12 * ease((-y - 0.54) * 2.0);
            for j in 0..28 {
                let (x, z) = s.cs(28, j);
                s.put(l, i, j, v(x * r * k, y * 0.963, z * r * 0.97 * k));
            }
        }
        s.done(l);
        let blush = s.mat(mix(skin, rgb(0xff5269), 0.36), CLOTH);
        for e in SIDES {
            s.ball(c.skin, HEAD, v(e * 0.99, -0.095, -0.025), v(0.14, 0.196, 0.129));
            s.ball(blush, HEAD, v(e * 1.03, -0.096, 0.039), v(0.078, 0.115, 0.071));
            let cheek = (v(e * 0.59, -0.267, 0.832), turn(0.28, e * 0.62, 0.0));
            s.ball_at(blush, HEAD, cheek, v(0.138, 0.066, 0.028), (8, 10));
        }
        s.ball(c.skin, HEAD, v(0.0, -0.17, 1.0), v(0.077, 0.061, 0.071));
        let (iris, lash) = (s.flat(rgb(0x6e4350)), s.flat(rgb(0x281935)));
        let brow = s.flat(mix(hair, rgb(0x24132c), 0.67));
        let lids = [0, 1].map(|i: u8| {
            s.ball(c.white, EYE + i, V3::default(), v(0.177, 0.219, 0.079));
            for (m, o, r) in [
                (lash, v(0.0, 0.004, 0.046), v(0.138, 0.186, 0.054)),
                (iris, v(0.0, -0.024, 0.062), v(0.123, 0.152, 0.048)),
                (c.ink, v(0.0, 0.015, 0.083), v(0.101, 0.137, 0.04)),
                (c.white, v(-0.044, 0.089, 0.125), v(0.043, 0.046, 0.015)),
                (c.white, v(0.056, -0.055, 0.122), v(0.018, 0.018, 0.018)),
            ] {
                s.ball(m, GAZE + i, o, r);
            }
            let arch: [V3; 8] =
                dots(|t| v((t - 0.5) * 0.298, 0.047 * (PI * t).sin(), 0.018 * (PI * t).sin()));
            s.tube(6, brow, BROW + i, &arch, |t| 0.012 + 0.023 * (PI * t).sin());
            s.loft((11, 6), lash, PIVOT + i)
        });
        let (mouth, pink) = (s.flat(rgb(0x541730)), s.flat(rgb(0xff7484)));
        let (smile, tongue) = (s.loft((15, 8), mouth, HEAD), s.loft((11, 7), pink, HEAD));
        let mut head = Self { lids, smile, tongue, chains: Vec::new() };
        head.hair(s, look, c, (dark, light));
        accessories(s, look, c);
        head
    }

    fn hair(&mut self, s: &mut Shape, look: &Look, c: &Skin, (dark, light): (u8, u8)) {
        let (h, hat) = (look.hair, look.hat != Hat::None);
        let curly = matches!(h, Hair::Curls | Hair::Afro);
        let short = matches!(h, Hair::Shaved | Hair::Mohawk);
        let bob = h == Hair::Bob;
        let tint = |i: usize, every: usize| if i.is_multiple_of(every) { light } else { dark };
        if h != Hair::Bald {
            let edge = |f: f32, a: f32| match h {
                Hair::Bob => lerp(
                    0.415 + 0.055 * (7.0 * a).cos(),
                    -0.88 + 0.06 * (8.0 * a).sin(),
                    ease((f - 0.71) / 0.39),
                ),
                Hair::Short => side(f, 0.56 + 0.093 * (3.0 * a + 0.6).sin()),
                Hair::Long => side(f, 0.68 - 0.32 * ease(f)),
                _ => side(f, 0.565),
            };
            let (r, wave) = if short {
                (1.066, 0.014)
            } else if hat {
                (1.055, 0.017)
            } else if bob {
                (1.115, 0.079)
            } else {
                (1.094, 0.082)
            };
            let flare = if bob { 0.075 } else { 0.0 };
            shell(s, dark, edge, Shell { r, wave, flare, wrap: !bob });
        }
        if curly {
            let big = h == Hair::Afro && !hat;
            let (n, far) = if big { (94, 1.215) } else { (79, 1.055) };
            for i in 0..n {
                let y = 1.0 - 1.58 * (i as f32 + 0.48) / n as f32;
                let (a, r) = (i as f32 * 2.39996, (1.0 - y * y).sqrt());
                let (x, z) = (r * a.sin(), r * a.cos());
                if y < side(a.cos().acos(), 0.52) + 0.015 || hat && y > 0.13 {
                    continue;
                }
                let k = if big { 0.302 } else { 0.225 }
                    * (1.0 + 0.18 * (i as f32 * 7.9).sin())
                    * if hat { 0.74 } else { 1.0 };
                let o = v(far * x, far * y + if big { 0.11 } else { 0.026 }, far * z);
                s.ball_at(tint(i, 4), HEAD, (o, turn(0.0, 0.0, a)), v(k, k * 1.09, k), (6, 8));
            }
        }
        let parted = !curly && !short && h != Hair::Bald;
        if !hat && parted {
            let fringe = h == Hair::Short || bob;
            for i in 0..if fringe { 5 } else { 3 } {
                let k = i as f32;
                let (a, r) = (-1.05 + 0.398 * k, if fringe { 0.235 } else { 0.203 });
                let end = if fringe { 1.23 + 0.101 * (k * 4.0).cos() } else { 1.05 };
                let lock: [V3; 9] = dots(|t| {
                    let (f, b) = (a + 0.83 * (1.0 - t), lerp(0.32, end, t));
                    v(f.sin() * b.sin(), b.cos(), f.cos() * b.sin()) * (0.998 + 0.054 * (t * PI).sin())
                });
                let thick =
                    |t: f32| 0.009 + r * (0.26 + 0.78 * (PI * t).sin()) * (1.0 - ease((t - 0.72) / 0.28));
                s.tube(8, if i == 1 { light } else { dark }, HEAD, &lock, thick);
            }
        }
        if h == Hair::Bun && !hat {
            s.ball(dark, HEAD, v(0.0, 1.146, -0.31), v(0.418, 0.367, 0.429));
            for i in 0..7 {
                let (sin, cos) = (i as f32 * TAU / 7.0).sin_cos();
                let o = v(0.255 * sin, 1.16, -0.31 + 0.255 * cos);
                let q = turn(0.0, 0.0, 0.22 * cos);
                s.ball_at(tint(i, 3), HEAD, (o, q), v(0.188, 0.345, 0.19), (8, 10));
            }
        }
        if h == Hair::Mohawk && !hat {
            for i in 0..8 {
                let (k, a) = (i as f32, -0.93 + i as f32 * 0.39);
                let spike: [V3; 6] = dots(|t| {
                    let (b, d) = (a + 0.23 * t, 0.92 + 0.51 * t);
                    v(0.06 * k.sin() * t, b.cos() * d, -b.sin() * d)
                });
                s.tube(8, tint(i, 3), HEAD, &spike, |t| 0.206 * (1.0 - t * t) + 0.005);
            }
        }
        let long = matches!(h, Hair::Long | Hair::Locks);
        if long || bob || matches!(h, Hair::Braids | Hair::Short) {
            let count = if long { 11 } else { 9 };
            let (end, r) = match h {
                _ if long => (2.16, 0.21),
                Hair::Bob => (2.43, 0.165),
                _ => (2.08, 0.165),
            };
            for i in 0..count {
                let a = lerp(1.039, TAU - 1.039, i as f32 / (count - 1) as f32);
                let lock: [V3; 10] = dots(|t| {
                    let (f, b) = (a + 0.39 * (1.0 - t), lerp(0.42, end, t));
                    let d = if hat { 0.939 } else { 1.021 } + 0.034 * (t * PI).sin();
                    let w = if long || bob { b.min(FRAC_PI_2) } else { b }.sin() * d;
                    v(f.sin() * w, b.cos() * d, f.cos() * w)
                });
                let thick = |t: f32| {
                    let full = 0.26 + 0.73 * (t * PI).sin().max(0.0).powf(0.65);
                    0.01 + r * full * (1.0 - ease((t - 0.8) * 5.0))
                };
                s.tube(7, tint(i, 3), HEAD, &lock, thick);
            }
        }
        match h {
            Hair::Long => {
                for i in -3_i32..=3 {
                    let (k, a) = (i as f32, i as f32 * 0.435);
                    let len = 2.435 - 0.034 * k * k + 0.135 * (k * 4.0).sin();
                    let at = v(a.sin() * 0.755, 0.624, -a.cos() * 0.755);
                    self.chain(s, hat, at, (len, 0.333, 0.643), if i % 3 == 0 { light } else { dark });
                }
                for e in SIDES {
                    self.chain(s, hat, v(e * 0.757, 0.59, 0.39), (1.912, 0.188, 0.84), light);
                }
            }
            Hair::Ponytail => {
                let y = if hat { (-0.16, -0.12) } else { (0.63, 0.61) };
                self.chain(s, hat, v(0.0, y.0, -1.0), (1.86, 0.33, 1.0), dark);
                s.ball(c.trim, HEAD, v(0.0, y.1, -0.95), v(0.322, 0.155, 0.245));
            }
            Hair::Braids => {
                for e in SIDES {
                    self.chain(s, hat, v(e * 0.986, -0.23, -0.27), (1.53, 0.186, 1.0), dark);
                }
            }
            Hair::Locks => {
                for i in 0..12 {
                    let a = lerp(1.11, TAU - 1.11, i as f32 / 11.0);
                    let at = v(a.sin() * 0.973, 0.281, a.cos() * 0.973);
                    let len = 1.53 + 0.19 * (i as f32 * 5.0).sin();
                    self.chain(s, hat, at, (len, 0.142, 1.0), tint(i, 3));
                }
            }
            _ => {}
        }
    }

    fn chain(&mut self, s: &mut Shape, hat: bool, at: V3, (len, r, flat): (f32, f32, f32), mat: u8) {
        let (mut at, mut len, mut r) = (at, len, r);
        // Sous un couvre-chef, les mèches partent de plus bas.
        if hat && at.y > 0.08 {
            let k = 0.95 / at.x.hypot(at.z);
            len -= at.y - 0.08;
            at = v(at.x * k, 0.08, at.z * k);
            r *= 0.85;
        }
        let loft = s.loft((15, 8), mat, 0);
        let zero = [V3::default(); 6];
        self.chains.push(Chain { at, len, r, flat, loft, p: zero, v: zero, set: false });
    }

    /// Regard, paupières, sourcils et bouche. `hop` : élan du battement.
    pub fn express(&self, s: &mut Shape, (p, vel): (&Pose, &Pose), time: f32, hop: f32) {
        let blink = ease((((time + 0.71).rem_euclid(3.83) - 1.9).abs() - 0.022) / 0.083);
        let gaze = (0.017 * vel.ny + 0.006 * (vel.cy + vel.gy) + 0.048 * p.ny).clamp(-0.052, 0.052);
        let one = v(1.0, 1.0, 1.0);
        for (i, e) in SIDES.into_iter().enumerate() {
            let head = s.spaces[usize::from(HEAD)];
            let pivot = head.child(turn(0.0, e * 0.35, 0.0), one, v(e * 0.357, -0.041, 0.905));
            let mut eye = pivot.child(ONE, v(1.0, blink.max(0.015), 1.0), V3::default());
            eye.on = blink > 0.08;
            let look = v(gaze - e * 0.012, (-vel.np * 0.011).clamp(-0.028, 0.024), 0.0);
            let lift = 0.334 + 0.04 * hop + 0.01 * e * (time * 2.0).sin();
            s.spaces[usize::from(PIVOT) + i] = pivot;
            s.spaces[usize::from(EYE) + i] = eye;
            s.spaces[usize::from(GAZE) + i] = eye.child(ONE, one, look);
            s.spaces[usize::from(BROW) + i] =
                pivot.child(turn(0.0, 0.0, -e * 0.087), one, v(0.0, lift, -0.031));
            for j in 0..11 {
                let x = j as f32 * 0.2 - 1.0;
                let k = (1.0 - x * x).max(0.0).sqrt();
                let y = lerp(-0.006 + 0.045 * k, 0.093 + 0.116 * k, blink);
                let o = v(0.159 * x, y, 0.023 + 0.044 * k + 0.024 * (1.0 - blink));
                let axes = (v(0.0, 1.0, 0.0), v(0.0, 0.0, -1.0));
                s.ring(self.lids[i], j, o, axes, (0.008 + 0.017 * k, 0.019));
            }
            s.done(self.lids[i]);
        }
        let (h, w) = (0.012 + hop * 0.073, 0.209 + 0.015 * hop);
        for (l, tongue) in [(self.smile, false), (self.tongue, true)] {
            for i in 0..l.n {
                let t = i as f32 * 2.0 / (l.n - 1) as f32 - 1.0;
                let k = up(1.0 - t * t);
                let x = t * w * if tongue { 0.492 } else { 1.0 };
                let y =
                    if tongue { -0.374 - h * 1.285 + 0.011 * t * t } else { -0.3181 - (0.06 + h * 0.77) * k };
                let z = 0.97 * (1.1449 * (1.0 - (y / 0.963).powi(2)) - x * x).max(0.0).sqrt();
                let a = if tongue { h * 0.41 * k.sqrt() } else { 0.009 + h * k.sqrt() };
                let o = v(x, y, z + if tongue { 0.018 } else { 0.0 });
                let axes = (v(0.0, 1.0, -1.13 * y), v(0.0, -1.13 * y, -1.0));
                s.ring(l, i, o, axes, (a, if tongue { 0.007 } else { 0.017 }));
            }
            s.done(l);
        }
    }

    /// Fait tomber et balancer les mèches pendant `dt` secondes.
    pub fn swing(&mut self, s: &mut Shape, look: &Look, dt: f32, a: &Around) {
        let (wide, braid) = (look.hair == Hair::Long, look.hair == Hair::Braids);
        let (tail, big) = (look.hair == Hair::Ponytail, a.radius);
        let head = s.spaces[usize::from(HEAD)];
        for c in &mut self.chains {
            c.fall(dt, a, (&head, wide, tail));
            let out = (head.nm * v(c.at.x, 0.0, c.at.z)).unit();
            let side = (head.nm * v(-c.at.z, 0.0, c.at.x)).unit();
            let pts: [V3; 15] = std::array::from_fn(|i| {
                let (k, t) = (i as f32, i as f32 * 5.0 / 14.0);
                let n = (t as usize).min(4);
                let mut p = c.p[n].lerp(c.p[n + 1], t - n as f32);
                if wide {
                    p += side * (big * 0.115 * (k * 0.38 + c.at.x).sin());
                    p += out * (big * 0.064 * (k * 0.32).sin());
                }
                if braid {
                    p += side * ((k * 1.55).sin() * big * 0.04);
                }
                p
            });
            let r = c.r * big;
            let thick = |t: f32, i: usize| {
                r * match i {
                    0 | 14 => 0.025,
                    13 => 0.4,
                    _ if braid => 0.94 + 0.154 * (i as f32 * 2.15).cos(),
                    _ if tail => 0.74 + 0.53 * (t * PI * 1.32).sin(),
                    _ => 1.054 + 0.11 * (t * PI * 1.6).sin() - 0.393 * t * t,
                }
            };
            s.sweep(c.loft, &pts, thick, c.flat, side);
        }
    }
}

impl Chain {
    fn fall(&mut self, dt: f32, a: &Around, (head, wide, tail): (&super::shape::Space, bool, bool)) {
        let (big, seg) = (a.radius, a.radius * self.len / 5.0);
        let d = head.at(self.at) - self.p[0];
        // Après un saut dans la chorégraphie, on repart au repos.
        if dt == 0.0 || d.len() > big * 0.64 {
            self.set = false;
            self.v = Default::default();
        } else if self.set {
            for (i, p) in self.p.iter_mut().enumerate().skip(1) {
                *p += d * (if wide { 0.81 } else { 0.61 } - 0.084 * i as f32);
            }
        }
        self.p[0] += d;
        let out = (head.nm * v(self.at.x, 0.0, self.at.z)).unit();
        let n = (dt / 0.012).ceil().max(1.0);
        let e = dt / n;
        let drag = (-7.0 * e).exp();
        for _ in 0..n as usize {
            for i in 1..6 {
                let (old, above) = (self.p[i], self.p[i - 1]);
                let away = if tail {
                    0.84 / i as f32
                } else if wide {
                    0.085
                } else {
                    0.075
                };
                let goal = (out * away - v(0.0, 1.0, 0.0)).unit();
                let mut p = if self.set {
                    self.v[i] = (self.v[i] + goal * (15.0 * e)) * drag;
                    old + self.v[i] * e
                } else {
                    above + goal * seg
                };
                for _ in 0..2 {
                    let near = big * (1.0 + self.r * self.flat * if wide { 0.44 } else { 0.68 });
                    p = outside(p, a.skull, near, a.front);
                    let spine = a.base + a.up * (p - a.base).dot(a.up).clamp(0.0, a.trunk);
                    p = outside(p, spine, a.depth * 1.22 + self.r * self.flat * big, a.front);
                    let d = p - above;
                    p = above + if d.len() < 1e-5 { goal } else { d.unit() } * seg;
                    p.y = p.y.max(0.018);
                }
                if e > 0.0 && self.set {
                    let speed = (p - old) * (1.0 / e);
                    self.v[i] = speed * (3.8 / speed.len().max(3.8));
                }
                self.p[i] = p;
            }
        }
        self.set = true;
    }
}

/// Repousse `p` hors de la boule de centre `o`.
fn outside(p: V3, o: V3, r: f32, else_: V3) -> V3 {
    let d = p - o;
    match d.len() {
        n if n >= r => p,
        n if n < 1e-4 => o + else_ * r,
        n => o + d * (r / n),
    }
}

fn accessories(s: &mut Shape, look: &Look, c: &Skin) {
    if look.glasses {
        for e in SIDES {
            let at = (v(e * 0.358, -0.035, 1.026), turn(0.0, e * 0.33, 0.0));
            s.torus(c.ink, HEAD, at, (0.266, 0.033, 1.07), TAU);
            let arm = (v(e * 0.799, 0.018, 0.485), turn(0.0, -e * 0.39, 0.0));
            s.ball_at(c.ink, HEAD, arm, v(0.031, 0.033, 0.513), (8, 10));
        }
        s.ball(c.ink, HEAD, v(0.0, 0.018, 1.115), v(0.11, 0.031, 0.03));
    }
    let plain = |r: f32, wave: f32| Shell { r, wave, flare: 0.0, wrap: false };
    match look.hat {
        Hat::None => {}
        Hat::Cap => {
            shell(s, c.shoe, |_, _| 0.255, plain(1.181, 0.012));
            let peak = (v(0.0, 0.335, 1.115), turn(0.092, 0.0, 0.0));
            s.ball_at(c.shoe, HEAD, peak, v(0.847, 0.066, 0.681), (10, 20));
            s.ball(c.shoe, HEAD, v(0.0, 1.165, 0.0), v(0.097, 0.063, 0.097));
            let badge = (v(0.0, 0.668, 0.972), turn(-0.57, 0.0, 0.0));
            s.ball_at(c.lit, HEAD, badge, v(0.139, 0.138, 0.04), (8, 10));
        }
        Hat::Beanie => {
            shell(s, c.shoe, |_, _| 0.29, plain(1.192, 0.02));
            let band = s.mat(darker(color(CLOTHES, look.shoe_color), 0.77), CLOTH);
            let at = (v(0.0, 0.35, 0.0), turn(FRAC_PI_2, 0.0, 0.0));
            s.torus(band, HEAD, at, (1.113, 0.139, 1.0), TAU);
            s.ball(c.white, HEAD, v(0.0, 1.29, 0.0), v(0.248, 0.248, 0.248));
        }
    }
    if look.headphones {
        let r = match look.hair {
            _ if look.hat != Hat::None => 1.267,
            Hair::Afro => 1.492,
            Hair::Curls => 1.263,
            _ => 1.183,
        };
        let shell = s.mat(rgb(0xfaf5ff), 50.0);
        s.torus(shell, HEAD, (V3::default(), ONE), (r, 0.077, 1.0), PI);
        for e in SIDES {
            for (x, r, thick, m) in [
                (r - 0.092, 0.326, 0.168, c.ink),
                (r + 0.024, 0.314, 0.159, shell),
                (r + 0.114, 0.22, 0.043, c.lit),
            ] {
                s.puck(m, HEAD, v(e * x, -0.06, 0.0), (r, thick));
            }
            s.ball(shell, HEAD, v(e * (r + 0.138), -0.06, 0.002), v(0.018, 0.097, 0.097));
        }
    }
}
