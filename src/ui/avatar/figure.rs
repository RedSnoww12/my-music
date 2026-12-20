//! Un danseur : buste, bras et jambes d'un seul tenant, sans squelette rigide.
//! Les profils donnent la largeur de chaque rang, pour chaque vêtement.

use super::head::{Around, HEAD, Head, SIDES, SPACES, Skin, darker};
use super::look::{Body, Bottom, CLOTHES, Hair, Look, SKINS, Shoes, Size, Top, color, rgb};
use super::pose::{Pose, up};
use super::shape::{CLOTH, Limb, Loft, Shape, Space, bend, between_at_most, perpendicular};
use super::space::{M3, V3, between, ease, lerp, turn, v};
use std::f32::consts::PI;

const HAND: u8 = 10;
const FOOT: u8 = 12;
const ANKLE: f32 = 0.085;

/// Mesures, en unités : environ deux pour un corps debout.
#[derive(Clone, Copy)]
struct Dims {
    head: f32,
    leg: f32,
    trunk: f32,
    arm: f32,
    shoulder: f32,
    hip: f32,
    depth: f32,
    arm_w: f32,
    leg_w: f32,
    neck: f32,
    foot: f32,
}

impl Dims {
    fn new(body: Body, size: Size) -> Self {
        let [head, leg, trunk, arm, shoulder, hip, depth, arm_w, leg_w, neck, foot] = match body {
            Body::Bubble => [0.42, 0.23, 0.46, 0.215, 0.2, 0.15, 0.15, 0.068, 0.092, -0.02, 1.0],
            Body::Cartoon => [0.31, 0.36, 0.56, 0.29, 0.215, 0.15, 0.135, 0.06, 0.088, 0.03, 1.02],
            Body::Slender => [0.235, 0.47, 0.62, 0.365, 0.215, 0.14, 0.12, 0.052, 0.08, 0.07, 1.0],
        };
        let w = match size {
            Size::Slim => 0.85,
            Size::Medium => 1.0,
            Size::Large => 1.25,
        };
        Self {
            head,
            leg,
            trunk,
            arm,
            shoulder: shoulder * lerp(1.0, w, 0.8),
            hip: hip * w,
            depth: depth * w,
            arm_w: arm_w * lerp(1.0, w, 0.7),
            leg_w: leg_w * lerp(1.0, w, 0.7),
            neck,
            foot,
        }
    }
}

struct Jacket {
    front: Loft,
    zips: [Loft; 2],
}
struct Hoodie {
    hood: Loft,
    cords: [Loft; 2],
    pocket: Loft,
}
struct Arm {
    sleeve: Loft,
    /// Forme de la manche le long du bras, et sa largeur à l'épaule.
    profile: Profile,
    wide: f32,
    /// Bras nu, sous une manche courte.
    skin: Option<Loft>,
    fingers: [Loft; 4],
}
struct Leg {
    cloth: Loft,
    /// Forme du tissu le long de la jambe.
    profile: Profile,
    shin: Option<Loft>,
    boot: Option<Loft>,
}

pub struct Figure {
    pub shape: Shape,
    pub look: Look,
    /// Hauteur debout.
    pub size: f32,
    dims: Dims,
    head: Head,
    body: Loft,
    neck: Loft,
    hips: Loft,
    band: Loft,
    jacket: Option<Jacket>,
    hoodie: Option<Hoodie>,
    skirt: Option<Loft>,
    arms: [Arm; 2],
    legs: [Leg; 2],
    sole: Vec<V3>,
    lit: u8,
    /// Choc d'un appui, de 0 à 1 : le corps se tasse.
    impact: f32,
}

/// Buste, de l'ourlet au cou : place, largeur, profondeur.
const TORSO: [(f32, f32, f32); 19] = [
    (0.025, 0.83, 0.85),
    (0.017, 1.0, 1.0),
    (0.036, 1.036, 1.035),
    (0.115, 1.036, 1.036),
    (0.129, 0.985, 0.995),
    (0.19, 1.0, 1.0),
    (0.29, 0.952, 0.968),
    (0.4, 0.913, 0.964),
    (0.53, 0.929, 1.0),
    (0.62, 0.965, 1.035),
    (0.685, 1.0, 1.044),
    (0.752, 1.02, 1.047),
    (0.825, 1.0, 0.993),
    (0.902, 0.93, 0.886),
    (0.959, 0.807, 0.71),
    (0.984, 0.632, 0.58),
    (1.0, 0.45, 0.47),
    (1.009, 0.425, 0.447),
    (0.998, 0.285, 0.32),
];
type Profile = &'static [(f32, f32)];
const BARE_ARM: Profile = &[
    (0.29, 1.092),
    (0.346, 1.031),
    (0.395, 1.049),
    (0.413, 1.054),
    (0.436, 0.971),
    (0.47, 0.964),
    (0.5, 0.963),
    (0.54, 1.023),
    (0.583, 1.047),
    (0.656, 1.0),
    (0.72, 0.918),
    (0.808, 0.817),
    (0.879, 0.749),
    (0.945, 0.717),
    (1.026, 0.701),
];
const SLEEVE: Profile = &[
    (0.29, 1.349),
    (0.362, 1.31),
    (0.409, 1.32),
    (0.445, 1.403),
    (0.48, 1.274),
    (0.516, 1.33),
    (0.554, 1.431),
    (0.6, 1.348),
    (0.682, 1.293),
    (0.773, 1.203),
    (0.811, 1.253),
    (0.853, 1.121),
    (0.861, 1.026),
    (0.873, 1.061),
    (0.96, 1.004),
    (0.975, 0.91),
    (0.975, 0.67),
];
const SHORT_SLEEVE: Profile =
    &[(0.29, 1.405), (0.343, 1.362), (0.361, 1.39), (0.401, 1.4), (0.417, 1.334), (0.417, 0.916)];
const BARE_LEG: Profile = &[
    (0.304, 1.024),
    (0.384, 0.914),
    (0.432, 0.873),
    (0.475, 0.864),
    (0.5, 0.87),
    (0.544, 0.823),
    (0.585, 0.811),
    (0.645, 0.874),
    (0.702, 0.881),
    (0.777, 0.79),
    (0.867, 0.659),
    (0.932, 0.589),
    (1.029, 0.553),
];
const TROUSERS: Profile = &[
    (0.224, 1.177),
    (0.322, 1.073),
    (0.397, 1.033),
    (0.434, 1.096),
    (0.462, 0.981),
    (0.49, 1.017),
    (0.524, 1.061),
    (0.571, 0.978),
    (0.667, 1.026),
    (0.757, 0.978),
    (0.844, 0.881),
    (0.876, 0.955),
    (0.912, 0.876),
    (0.923, 0.818),
    (0.976, 0.815),
    (0.992, 0.766),
    (0.993, 0.553),
];
const SHORTS: Profile = &[
    (0.224, 1.214),
    (0.299, 1.26),
    (0.34, 1.295),
    (0.35, 1.338),
    (0.401, 1.343),
    (0.412, 1.286),
    (0.412, 0.875),
];
/// Ce qui se voit sous une jupe.
const LINING: Profile = &[(0.18, 1.077), (0.257, 1.063), (0.319, 1.002), (0.329, 0.967), (0.33, 0.81)];

const X: V3 = v(1.0, 0.0, 0.0);

impl Figure {
    pub fn new(look: Look) -> Self {
        let dims = Dims::new(look.body, look.size);
        let mut s = Shape::new(SPACES);
        let lit = s.flat(rgb(0xa58bff));
        let (white, ink) = (s.flat(rgb(0xfffaff)), s.flat(rgb(0x201329)));
        let (top, bottom) = (color(CLOTHES, look.top_color), color(CLOTHES, look.bottom_color));
        let milk = s.mat(rgb(0xfffaff), 18.0);
        let skin = s.mat(color(SKINS, look.skin), 23.0);
        let shoe = s.mat(color(CLOTHES, look.shoe_color), 42.0);
        let (cloth, pants) = (s.mat(top, CLOTH), s.mat(bottom, CLOTH));
        let trim = s.mat(darker(top, 0.75), CLOTH);

        // Emmanchures laissées ouvertes.
        let body = s.loft_with((TORSO.len(), 24), cloth, 0, |i, j| {
            (10..14).contains(&i) && !(2..10).contains(&(j % 12))
        });
        s.rib(
            body,
            &[
                (0, 0.61),
                (1, 0.74),
                (2, 0.846),
                (3, 0.846),
                (4, 0.697),
                (5, 1.026),
                (15, 0.77),
                (16, 0.834),
                (17, 0.76),
                (18, 0.5),
            ],
        );
        let (neck, hips) = (s.loft((7, 14), skin, 0), s.loft((4, 16), pants, 0));
        let belt = s.mat(darker(bottom, 0.75), CLOTH);
        let band = s.loft((6, 20), belt, 0);
        let jacket = (look.top == Top::Jacket).then(|| Jacket {
            front: s.loft_with((TORSO.len(), 7), milk, 0, |_, j| j == 6),
            zips: [0, 1].map(|_| s.loft((TORSO.len(), 6), trim, 0)),
        });
        let hoodie = (look.top == Top::Hoodie).then(|| {
            let hood = s.loft((16, 10), cloth, 0);
            s.rib(hood, &[(0, 0.73), (15, 0.73)]);
            let cords = [0, 1].map(|_| s.loft((7, 6), milk, 0));
            let fabric = s.mat(darker(top, 0.804), CLOTH);
            Hoodie { hood, cords, pocket: s.loft_with((6, 9), fabric, 0, |_, j| j == 8) }
        });
        let skirt = (look.bottom == Bottom::Skirt).then(|| s.loft_both((10, 36), pants, 0));
        let arms = [0, 1].map(|i: u8| {
            let (profile, wide, mat, ribs): (Profile, f32, u8, &[(usize, f32)]) = match look.top {
                Top::Tank => (BARE_ARM, 1.19, skin, &[]),
                Top::Tee => (SHORT_SLEEVE, 1.415, cloth, &[(6, 0.809), (7, 0.874), (8, 0.717), (9, 0.545)]),
                _ => (
                    SLEEVE,
                    1.415,
                    cloth,
                    &[
                        (9, 0.843),
                        (14, 1.022),
                        (15, 0.834),
                        (16, 0.708),
                        (17, 0.805),
                        (18, 0.826),
                        (19, 0.746),
                        (20, 0.54),
                    ],
                ),
            };
            let sleeve = s.loft((4 + profile.len(), 16), mat, 0);
            s.rib(sleeve, ribs);
            let bare = (look.top == Top::Tee).then(|| s.loft((BARE_ARM.len() - 2, 16), skin, 0));
            s.ball(skin, HAND + i, v(0.0, 0.14, 0.0), v(0.979, 1.068, 0.616));
            let fingers = [0; 4].map(|_| s.loft((10, 7), skin, HAND + i));
            Arm { sleeve, profile, wide, skin: bare, fingers }
        });
        let legs = [0, 1].map(|_| {
            let (profile, bare) = match look.bottom {
                Bottom::Shorts => (SHORTS, true),
                Bottom::Skirt => (LINING, true),
                _ => (TROUSERS, false),
            };
            Leg {
                cloth: s.loft((2 + profile.len(), 16), pants, 0),
                profile,
                shin: bare.then(|| s.loft((BARE_LEG.len(), 16), skin, 0)),
                boot: (look.shoes == Shoes::Boots).then(|| s.loft((8, 16), shoe, 0)),
            }
        });
        let mut sole = Vec::new();
        for i in 0..2 {
            sole = shoe_shape(&mut s, FOOT + i, (shoe, look.shoes), (ink, milk));
        }
        let head = Head::new(&mut s, &look, &Skin { skin, trim, shoe, ink, white, lit });
        let size = 2.0 * dims.leg + ANKLE + dims.trunk + dims.neck + 2.0 * dims.head;
        Self {
            shape: s,
            look,
            size,
            dims,
            head,
            body,
            neck,
            hips,
            band,
            jacket,
            hoodie,
            skirt,
            arms,
            legs,
            sole,
            lit,
            impact: 0.0,
        }
    }

    /// Couleur des diodes.
    pub fn light(&mut self, c: [f32; 3]) {
        self.shape.mats[usize::from(self.lit)].color = c;
    }

    /// Place de la tête, et sa taille.
    pub fn skull(&self) -> (V3, f32) {
        (self.shape.spaces[usize::from(HEAD)].t, self.dims.head)
    }

    /// Met le corps dans la pose `p`, à la vitesse `vel`.
    pub fn pose(&mut self, p: &Pose, vel: &Pose, (time, dt): (f32, f32), hop: f32) {
        let load = ((-vel.j * 0.28 + vel.y * 0.055) * (1.0 - ease(p.j * 8.0))).clamp(0.0, 1.0);
        let quick = if load > self.impact { 32.0 } else { 10.0 };
        self.impact = lerp(self.impact, load, 1.0 - (-dt * quick).exp());
        let (b, impact) = (self.dims, self.impact);
        let long = 2.0 * b.leg;
        let root = turn(p.gp, p.gy, p.gr);
        // Tête en bas : on tourne autour du crâne posé au sol.
        let upside = p.inv.clamp(0.0, 1.0);
        let high = lerp((long + ANKLE) * (1.0 + p.j), b.trunk + b.neck + 2.0 * b.head - 0.022, upside);
        let pivot = v(p.gx, high, p.gz);
        let hips = root * turn(p.hp, p.hy, p.hr);
        let chest = root * turn(p.cp, p.cy + p.hy * 0.25, p.cr);
        let skull = root * turn(p.np + p.cp * 0.35, p.ny + p.cy * 0.45, p.nr + p.cr * 0.35);
        let mut base = root * (v(p.x, -(p.y + 0.054 * impact), p.z) * long) + pivot;
        let upright = p.gp.abs() + (p.gr * 0.5).sin().abs() < 0.39;
        let feet = [0, 1].map(|i| {
            let [x, y, z, lift, toe] =
                if i == 0 { [p.ax, p.ay, p.az, p.ap, p.at] } else { [p.bx, p.by, p.bz, p.bp, p.bt] };
            let side = SIDES[i];
            let mut f = root * v(side * (b.hip * 0.84 + x * long), -long + y * long, z * long) + pivot;
            let q = root * turn(lift, side * toe, 0.0);
            // La semelle ne passe pas sous le sol.
            let low = self.sole.iter().map(|o| (q * *o).y).fold(0.0, f32::min);
            f.y = f.y.max(-low * b.foot);
            self.shape.spaces[usize::from(FOOT) + i] = Space::new(q, X_Y_Z * b.foot, f);
            if upright {
                // Le bassin descend assez pour que le pied reste à portée.
                let hip = base + hips.0 * (side * b.hip * 0.623) - hips.1 * 0.012;
                let reach = long * 0.998;
                let flat = (hip.x - f.x).powi(2) + (hip.z - f.z).powi(2);
                base.y -= up(hip.y - f.y - (reach * reach - flat).max(0.0).sqrt());
            }
            f
        });
        let breath = 0.5 + 0.5 * (time * 1.9).sin();
        let h = b.trunk * (1.0 + 0.012 * breath - 0.049 * impact);
        let waist = base + hips.1 * (0.457 * h);
        let top = waist + chest.1 * (0.543 * h);
        let waist = waist - hips.2 * (0.034 * h) + hips.0 * (h * 0.072 * (p.hr - p.cr).sin());
        let neck = b.neck + if b.head > 0.4 { 0.062 } else { 0.012 };
        let hc = top + chest.1.lerp(skull.1, 0.34).unit() * (0.969 * b.head) + chest.1 * neck;
        let squash = 1.0 + 0.046 * impact + (vel.y * 0.008).clamp(-0.019, 0.019);
        let round = v(b.head * squash, b.head / squash, b.head * squash);
        self.shape.spaces[usize::from(HEAD)] = Space::new(skull, round, hc);
        self.head.express(&mut self.shape, (p, vel), time, hop);

        let lifts = [p.ly, p.ry].map(|y| b.trunk * 0.074 * ease((y + 0.34) / 1.21));
        self.torso((base, waist, top), (hips, chest), lifts, breath);
        let r = (0.243 * b.head).clamp(0.064, 0.101);
        let (nape, chin) = (top - chest.1 * 0.029, hc - skull.1 * (0.63 * b.head));
        for (j, w) in [1.48, 1.21, 1.0, 0.96, 1.04, 1.28, 1.3].into_iter().enumerate() {
            let k = j as f32 / 6.0;
            let axes = (chest.0.lerp(skull.0, k).unit(), chest.2.lerp(skull.2, k).unit());
            self.shape.ring(self.neck, j, nape.lerp(chin, k), axes, (r * w, r * w));
        }
        self.shape.done(self.neck);
        self.lower(base, feet, (root, hips), (p, vel));
        for (i, lift) in lifts.into_iter().enumerate() {
            self.arm(i, chest, (top, hc, base), lift, (p, vel));
        }
        let around = Around {
            skull: hc,
            base,
            up: chest.1,
            front: chest.2,
            trunk: b.trunk,
            depth: b.depth,
            radius: b.head,
        };
        self.head.swing(&mut self.shape, &self.look, dt, &around);
    }

    fn torso(&mut self, (base, waist, top): (V3, V3, V3), (qh, qc): (M3, M3), lifts: [f32; 2], breath: f32) {
        let (s, b, body) = (&mut self.shape, self.dims, self.body);
        let loose = if matches!(self.look.top, Top::Hoodie | Top::Jacket) { 1.086 } else { 1.0 };
        for (i, (t, w, d)) in TORSO.into_iter().enumerate() {
            let k = ease((t - 0.05) / 0.84);
            let q = qh.towards(qc, k);
            let o = base * ((1.0 - t) * (1.0 - t)) + waist * (2.0 * t * (1.0 - t)) + top * (t * t);
            let wide = lerp(b.hip * 1.21, b.shoulder * 0.948, k) * w * loose;
            let deep = b.depth * d * loose * (1.0 + breath * 0.034 * k);
            s.ring(body, i, o, (q.0, q.2), (wide, deep));
            if (9..=15).contains(&i) {
                // L'épaule monte avec le bras.
                for j in 0..24 {
                    let (h, _) = s.cs(24, j);
                    let lift = lifts[usize::from(h >= 0.0)] * h * h * ease((i as f32 - 9.0) / 4.0);
                    let lift = lift * if i == 15 { 0.45 } else { 1.0 };
                    s.put(body, i, j, s.get(body, i, j) + q.1 * lift);
                }
            }
            if let Some(jacket) = &self.jacket {
                let open = 2.0 + ease((t - 0.72) * 4.0);
                for j in 0..7 {
                    let p = s.between(body, i, 6.0 + (j as f32 - 3.0) * open / 3.0);
                    let out = if j == 0 || j == 6 { 0.004 } else { 0.01 };
                    s.put(jacket.front, i, j, p + q.2 * out);
                }
            }
        }
        s.done(body);
        if let Some(jacket) = &self.jacket {
            s.done(jacket.front);
            for (i, zip) in jacket.zips.into_iter().enumerate() {
                let pts: [V3; TORSO.len()] = std::array::from_fn(|j| s.get(jacket.front, j, i * 6));
                s.sweep(zip, &pts, |_, _| 0.009, 1.0, qc.0);
            }
        }
        if let Some(hoodie) = &self.hoodie {
            let pts: [V3; 16] = std::array::from_fn(|j| {
                let (sin, cos) = lerp(-0.52, PI + 0.52, j as f32 / 15.0).sin_cos();
                top + qc.0 * (b.shoulder * 0.626 * cos)
                    - qc.2 * (b.depth * 1.03 * sin)
                    - qc.1 * (0.036 + 0.077 * sin)
            });
            let thick = |t: f32, _| 0.001 + 0.085 * (PI * t).sin().max(0.0).powf(0.59);
            s.sweep(hoodie.hood, &pts, thick, 0.86, qc.1);
            for (i, cord) in hoodie.cords.into_iter().enumerate() {
                let pts: [V3; 7] = std::array::from_fn(|j| {
                    let k = j as f32;
                    let f = 6.0 + SIDES[i] * (0.88 + 0.149 * (k * 1.13).sin());
                    s.between(body, 14 - j, f) + qc.2 * (0.011 + 0.002 * k) + qc.1 * (i as f32 * k * 0.003)
                });
                s.sweep(cord, &pts, |_, j| if j == 6 { 0.012 } else { 0.007 }, 1.0, qc.0);
            }
            for i in 0..6 {
                for j in 0..9 {
                    let f = 6.0 + (j as f32 - 4.0) * (0.805 - 0.36 * ease(i as f32 / 5.0));
                    let edge = j == 0 || j == 8 || i == 0 || i == 5;
                    let p = s.between(body, 4 + i, f) + qc.2 * if edge { 0.002 } else { 0.014 };
                    s.put(hoodie.pocket, i, j, p);
                }
            }
            s.done(hoodie.pocket);
        }
        let rows =
            [(-0.058, 1.0), (-0.043, 1.026), (-0.035, 1.075), (0.029, 1.076), (0.045, 1.053), (0.055, 0.86)];
        for (i, (y, k)) in rows.into_iter().enumerate() {
            let size = (b.hip * 1.155 * k, b.depth * 1.031 * k);
            s.ring(self.band, i, base + qh.1 * (b.trunk * y), (qh.0, qh.2), size);
        }
        s.done(self.band);
    }

    /// Écarte un point du crâne, du buste et du sol.
    fn clear(&self, point: V3, extra: f32, z: f32, a: &Reach) -> V3 {
        let (b, mut p) = (self.dims, point);
        let pad = b.arm_w * 1.16 + extra;
        let hair = match self.look.hair {
            Hair::Afro => 1.32,
            Hair::Curls => 1.139,
            _ => 1.018,
        };
        let r = b.head * hair + pad + if extra > 0.0 { 0.294 * b.arm_w } else { 0.0 };
        let mut d = p - a.skull;
        if d.len() < r {
            d += a.out * (up(b.head * 0.47 - d.dot(a.out)) * (1.0 - ease(z.abs() * 2.0)));
            p = a.skull + if d.len() < 1e-5 { a.out } else { d.unit() } * r;
        }
        let skirted = self.look.bottom == Bottom::Skirt;
        let axis = a.top - a.base;
        let f = (p - a.base).dot(axis) / axis.dot(axis).max(0.001);
        let f = f.clamp(if skirted { -0.52 } else { -0.18 }, 0.88);
        let local = p - a.base - axis * f;
        let skirt = if skirted { ease(-f * 2.7) } else { 0.0 };
        let w = lerp(b.hip * 1.31, b.shoulder, ease(f)) + 0.14 * skirt + pad;
        let deep = b.depth * 1.12 + 0.135 * skirt + pad;
        let (x, y) = (local.dot(a.out) / w, local.dot(a.front) / deep);
        let inside = 1.0 - x.hypot(y);
        if inside > 0.0 {
            let room = 1.0 - ease((f - 0.72) / 0.18);
            let (sin, cos) = (y * 1.28 + z * 0.81).clamp(-1.9, 1.9).sin_cos();
            let wanted = a.out * (cos * w) + a.front * (sin * deep);
            let k = 1.0 / (1.0 - inside).max(1e-3);
            let nearest = a.out * (w * x * k) + a.front * (deep * y * k);
            let weight = ease(inside * 2.08) * (1.0 - ease((x - 0.35) / 0.48));
            let goal = nearest.lerp(wanted, weight);
            p = p - a.out * (x * w * room) - a.front * (y * deep * room) + goal * room;
        }
        p.y = p.y.max(pad);
        p
    }

    fn arm(
        &mut self,
        i: usize,
        chest: M3,
        (top, skull, base): (V3, V3, V3),
        lift: f32,
        (p, vel): (&Pose, &Pose),
    ) {
        let (b, side) = (self.dims, SIDES[i]);
        let pick = |p: &Pose| if i == 0 { [p.lx, p.ly, p.lz, p.lh] } else { [p.rx, p.ry, p.rz, p.rh] };
        let ([x, y, z, open], speed) = (pick(p), pick(vel));
        // Une grosse tête demande des bras qui s'allongent.
        let stretch = match self.look.body {
            Body::Bubble => 0.32,
            Body::Cartoon => 0.068,
            Body::Slender => 0.0,
        };
        let reach = b.arm * (1.0 + stretch * ease(y));
        let (out, high, front) = (chest.0 * side, chest.1, chest.2);
        let a = Reach { skull, base, top, out, front };
        let from = top
            + out * (b.shoulder * 0.907)
            + high * (lift - b.trunk * 0.145)
            + front * (0.028 * z.clamp(-1.0, 1.0));
        let mut wrist = from + (out * x + high * y + front * z) * (reach * 2.0);
        let mut pole =
            out * 0.86 - high * 0.53 + front * (-0.61 + 0.62 * ease(y + 0.1) + 0.67 * ease(-z * 3.0));
        let mut elbow = from;
        for turn in 0..3 {
            let d = self.clear(wrist, 0.017, z, &a) - from;
            let n = d.len();
            let d = if n < 1e-4 { out } else { d * (1.0 / n) };
            wrist = from + d * n.clamp(0.15 * reach, 1.992 * reach);
            elbow = bend(from, wrist, reach, pole);
            if turn < 2 {
                let freed = self.clear(elbow, 0.0, z, &a);
                pole += (freed - elbow) * (2.7 / reach);
                elbow = freed;
                if y > 0.05 || x < 0.0 {
                    let mid = elbow.lerp(wrist, 0.55);
                    wrist += (self.clear(mid, 0.0, z, &a) - mid) * 1.25;
                }
            }
        }
        let limb = Limb::new(from, elbow, wrist, between(out, (elbow - from).unit()) * high, b.arm_w);
        self.sleeve(i, &limb, from, chest, skull);

        // La main traîne un peu derrière le poignet.
        let open = open.clamp(0.0, 1.0);
        let mut f = limb.e
            + out * (-speed[0] * 0.024).clamp(-0.18, 0.18)
            + high * (-speed[1] * 0.025).clamp(-0.18, 0.18)
            + front * (-speed[2] * 0.02).clamp(-0.16, 0.16);
        f = f.unit();
        let tip = wrist + f * (b.arm_w * (1.025 + 0.57 * open));
        f = (f + (self.clear(tip, -0.01, z, &a) - tip) * (0.66 / b.arm_w)).unit();
        // Les doigts glissent le long de la joue.
        let away = wrist - skull;
        let gap = b.head * 1.031 + b.arm_w * 1.419 - away.len();
        let limit = (gap / (b.arm_w * (2.32 + 0.98 * open))).clamp(-1.0, 0.86);
        let away = away.unit();
        if f.dot(away) < limit {
            f = perpendicular(f, away) * (1.0 - limit * limit).sqrt() + away * limit;
        }
        let palm = perpendicular(front * 0.64 - out - high * 0.27, f);
        let hand = M3(f.cross(palm), f, palm);
        self.shape.spaces[usize::from(HAND) + i] =
            Space::new(hand, X_Y_Z * (b.arm_w * 1.066), wrist + f * (b.arm_w * 0.58));
        fingers(&mut self.shape, &self.arms[i].fingers, side, open);
    }

    /// Manche cousue au buste, puis bras nu s'il dépasse.
    fn sleeve(&mut self, i: usize, limb: &Limb, shoulder: V3, chest: M3, skull: V3) {
        let (b, body) = (self.dims, self.body);
        let (profile, wide) = (self.arms[i].profile, self.arms[i].wide);
        let (s, side, l) = (&mut self.shape, SIDES[i], self.arms[i].sleeve);
        let (r, out) = (b.arm_w * wide, chest.0 * side);
        let half = between(out, (out + limb.d).unit());
        let (u, w) = (half * chest.1, half * (chest.2 * -side));
        let (end, x, y) = limb.frame(0.29);
        let mid = shoulder + limb.d * (0.045 * b.arm);
        let mut join = [0; 16];
        for (j, at) in join.iter_mut().enumerate() {
            let k = j as i32;
            let (row, b_) = match j {
                0..=2 => (14, -k),
                3..=5 => (16 - j, -2),
                6..=10 => (10, k - 8),
                11..=13 => (j, 2),
                _ => (14, 16 - k),
            };
            let col = (if i == 0 { 12 } else { 0 } + b_).rem_euclid(24) as usize;
            *at = body.id(row, col);
            let (cos, sin) = s.cs(16, j);
            let start = s.get(body, row, col);
            let control = mid + u * (r * cos) + w * (r * sin);
            let dest = end + (x * cos + y * sin) * (profile[0].1 * b.arm_w);
            for n in 0..4 {
                let t = n as f32 * 0.25;
                let p = start.lerp(control, t) * (1.0 - t) + control * (t * (1.0 - t)) + dest * (t * t);
                s.put(l, n, j, p);
            }
        }
        for (k, (f, w)) in profile.iter().enumerate() {
            limb.ring(s, l, k + 4, *f, (*w, *w));
        }
        let near = b.head * 1.019;
        let around_head = |s: &mut Shape, l: Loft, first: usize| {
            for p in &mut s.loc[l.id(first, 0)..l.id(l.n, 0)] {
                let d = *p - skull;
                if d.len() < near {
                    *p = skull + d.unit() * near;
                }
            }
        };
        around_head(s, l, 1);
        s.done(l);
        for (j, at) in join.into_iter().enumerate() {
            s.weld(at, l.id(0, j));
        }
        if let Some(l) = self.arms[i].skin {
            for (k, (f, w)) in BARE_ARM[2..].iter().enumerate() {
                limb.ring(s, l, k, *f, (*w, *w));
            }
            around_head(s, l, 0);
            s.done(l);
        }
    }

    /// Bassin, jambes et jupe.
    fn lower(&mut self, base: V3, feet: [V3; 2], (root, q): (M3, M3), (p, vel): (&Pose, &Pose)) {
        let (s, b, hips) = (&mut self.shape, self.dims, self.hips);
        let bag = self.look.bottom == Bottom::Baggy;
        let r = b.leg_w * if bag { 1.12 } else { 1.0 };
        for (i, (y, k)) in
            [(-0.106, 1.045), (-0.065, 1.055), (-0.028, 1.035), (0.018, 0.99)].into_iter().enumerate()
        {
            let size = ((b.hip * 0.614 + r * 1.168) * k, b.depth * 1.099 * k);
            s.ring(hips, i, base + q.1 * (b.trunk * y), (q.0, q.2), size);
        }
        s.done(hips);
        let limbs = [0, 1].map(|i| {
            let (side, leg) = (SIDES[i], &self.legs[i]);
            let profile = leg.profile;
            let hip = base + q.0 * (side * b.hip * 0.623) - q.1 * 0.012;
            let toe = if i == 0 { p.at } else { p.bt };
            let knee = bend(hip, feet[i], b.leg, root * v(side * (0.19 + 0.45 * toe), 0.13, 1.0));
            let u = between(-q.1, (knee - hip).unit()) * (q.0 * side);
            let limb = Limb::new(hip, knee, feet[i], u, r);
            let (o, x, y) = limb.frame(0.224);
            let l = leg.cloth;
            for j in 0..16_usize {
                let (cos, sin) = s.cs(16, j);
                // La fourche relie les deux jambes.
                let start = if (5..12).contains(&j) {
                    let (st, ct) = ((j as f32 - 4.0) * PI / 8.0).sin_cos();
                    base - q.2 * (side * b.depth * 1.148 * ct) - q.1 * (b.trunk * 0.106 + r * 0.62 * st)
                } else {
                    s.get(hips, 0, seam(i, j))
                };
                let end = o + (x * cos + y * sin) * (r * profile[0].1);
                let mid =
                    start.lerp(end, 0.5) + q.0 * (cos * side * r * 0.044) - q.2 * (sin * side * r * 0.072);
                s.put(l, 0, j, start);
                s.put(l, 1, j, mid);
            }
            let full = |f: f32| 1.0 + 0.205 * ease((f - 0.25) * 3.0) - 0.19 * ease((f - 0.85) * 10.0);
            for (k, (f, w)) in profile.iter().enumerate() {
                let w = w * if bag { full(*f) } else { 1.0 };
                limb.ring(s, l, k + 2, *f, (w, w * (1.0 + 0.06 * (PI * f).sin())));
            }
            s.done(l);
            for j in (0..=4).chain(12..16) {
                s.weld(hips.id(0, seam(i, j)), l.id(0, j));
            }
            if let Some(l) = leg.shin {
                for (k, (f, w)) in BARE_LEG.iter().enumerate() {
                    limb.ring(s, l, k, *f, (*w, *w));
                }
                s.done(l);
            }
            if let Some(l) = leg.boot {
                const BOOT: [(f32, f32); 8] = [
                    (0.648, 0.78),
                    (0.647, 1.07),
                    (0.66, 1.14),
                    (0.718, 1.139),
                    (0.746, 1.067),
                    (0.884, 0.96),
                    (0.96, 1.0),
                    (1.05, 0.935),
                ];
                for (k, (f, w)) in BOOT.into_iter().enumerate() {
                    let w = w * if bag { 1.0 + 0.245 * ease((1.0 - f) * 6.0) } else { 1.0 };
                    limb.ring(s, l, k, f, (w, w));
                }
                s.done(l);
            }
            limb
        });
        for j in 5..12 {
            s.weld(self.legs[0].cloth.id(0, j), self.legs[1].cloth.id(0, 16 - j));
        }
        let Some(skirt) = self.skirt else { return };
        let spin = (vel.gy.abs() * 0.037 + vel.hr.abs() * 0.027).min(0.35);
        let [a, c] = [0, 1].map(|i| limbs[i].frame(0.365).0);
        for j in 0..skirt.w {
            let (x, z) = s.cs(skirt.w, j);
            let side = 0.5 + 0.5 * (10.0 * x).tanh();
            let along = limbs[0].d.lerp(limbs[1].d, side).unit();
            let dir = between_at_most(-q.1, along, 1.38) * (q.0 * x + q.2 * z);
            let end = a.lerp(c, side) - q.1 * 0.015;
            let start = base + q.0 * (b.hip * 1.229 * x) + q.2 * (b.depth * 1.155 * z) + q.1 * 0.043;
            for i in 0..10_usize {
                let t = (i as f32 / 7.0).min(1.0);
                let pleat = 1.0 + 0.046 * t * (PI * j as f32 * 0.6667).cos();
                let hem = [1.023, 0.896].get(i.wrapping_sub(8)).copied().unwrap_or(1.0);
                let wide = (1.291 + 0.22 * t + spin) * pleat * hem * r;
                let drop = -0.023 * (t * PI).sin() + if i == 9 { 0.011 } else { 0.0 };
                s.put(skirt, 9 - i, j, (end + dir * wide).lerp(start, 1.0 - t) + q.1 * drop);
            }
        }
        s.done(skirt);
    }
}

const X_Y_Z: V3 = v(1.0, 1.0, 1.0);

/// Ce qui gêne un bras.
struct Reach {
    skull: V3,
    base: V3,
    top: V3,
    out: V3,
    front: V3,
}

/// Colonne du bassin où est cousu le point `j` de la jambe `i`.
fn seam(i: usize, j: usize) -> usize {
    let k = if j > 8 { 16 - j as i32 } else { -(j as i32) };
    (if i == 0 { 8 } else { 0 } + k).rem_euclid(16) as usize
}

fn fingers(s: &mut Shape, all: &[Loft; 4], side: f32, open: f32) {
    let curl = (1.0 - open).powf(1.55);
    for (i, l) in all.iter().enumerate() {
        let (thumb, a) = (i == 3, i as f32 - 1.0);
        let r = if thumb { 0.344 } else { 0.306 - 0.015 * a.abs() };
        let mut pts = [if thumb { v(-side * 0.586, -0.03, 0.17) } else { v(a * 0.565, 0.654, 0.0) }; 10];
        for j in 1..10 {
            let t = (j as f32 - 0.5) / 9.0;
            let (bent, turned, long) = if thumb {
                let b = 0.182 + 0.42 * curl + curl * t * 1.32;
                (b, side * (-0.714 + 0.47 * curl + 0.87 * t * curl), 1.094)
            } else {
                let b = 0.033 + 0.11 * (1.0 - open) + curl * (0.26 + 3.46 * t);
                (b, a * (0.042 + 0.201 * open * open), 1.55 - 0.18 * a.abs())
            };
            let step = long * if j == 1 || j == 9 { 0.071 } else { 0.123 };
            let d = v(turned.sin() * bent.cos(), turned.cos() * bent.cos(), bent.sin());
            pts[j] = pts[j - 1] + d * step;
        }
        let thick = |t: f32, j: usize| r * [0.72, 0.04].get(j.wrapping_sub(8)).unwrap_or(&(1.0 - 0.095 * t));
        s.sweep(*l, &pts, thick, 1.0, X);
    }
}

/// Chaussure posée dans le repère `space`. Rend les points de la semelle.
/// Une chaussure : semelle sombre pour les bottes, blanche pour les baskets.
fn shoe_shape(s: &mut Shape, space: u8, (shoe, kind): (u8, Shoes), (dark, white): (u8, u8)) -> Vec<V3> {
    let boot = kind == Shoes::Boots;
    let sole = if boot { dark } else { white };
    // Rangs : hauteur, demi-largeur, demi-longueur, avancée.
    let mut profile = |mat: u8, rows: &[[f32; 4]]| {
        let l = s.loft((rows.len(), 20), mat, space);
        for (i, [y, w, d, z]) in rows.iter().copied().enumerate() {
            for j in 0..20 {
                let (a, b) = s.cs(20, j);
                let x = w * a * (1.0 + 0.18 * b * b + 0.06 * b);
                s.put(l, i, j, v(x, y + 0.009 * up(b).powi(4), z + d * b));
            }
        }
        s.done(l);
        l
    };
    let base = profile(
        sole,
        &[
            [-0.085, 0.0, 0.0, 0.06],
            [-0.085, 0.087, 0.151, 0.064],
            [-0.078, 0.097, 0.162, 0.065],
            [-0.051, 0.1, 0.163, 0.065],
            [-0.043, 0.094, 0.159, 0.065],
            [-0.042, 0.0, 0.0, 0.06],
        ],
    );
    profile(
        shoe,
        &[
            [-0.05, 0.095, 0.159, 0.065],
            [-0.021, 0.096, 0.155, 0.063],
            [0.0, 0.089, 0.148, 0.058],
            [0.015, 0.084, 0.121, 0.036],
            [0.042, 0.078, 0.092, 0.008],
            [0.059, 0.071, 0.078, 0.004],
            [0.055, 0.046, 0.054, 0.003],
        ],
    );
    if !boot {
        profile(
            sole,
            &[
                [-0.046, 0.078, 0.055, 0.17],
                [-0.019, 0.08, 0.056, 0.17],
                [0.001, 0.067, 0.046, 0.166],
                [0.009, 0.039, 0.037, 0.157],
                [0.01, 0.0, 0.0, 0.151],
            ],
        );
    }
    let mut ball = |mat: u8, o: V3, q: M3, r: V3| s.ball_at(mat, space, (o, q), r, (8, 10));
    ball(shoe, v(0.0, 0.034, 0.092), turn(0.552, 0.0, 0.0), v(0.051, 0.021, 0.088));
    for j in 0..3 {
        let k = j as f32;
        let q = turn(0.0, if j % 2 == 0 { -0.13 } else { 0.13 }, 0.0);
        ball(sole, v(0.0, 0.057 - 0.013 * k, 0.101 + 0.025 * k), q, v(0.064, 0.009, 0.011));
    }
    for e in SIDES {
        ball(sole, v(e * 0.092, -0.005, 0.046), turn(0.39, 0.0, 0.0), v(0.008, 0.012, 0.056));
    }
    s.loc[base.id(0, 0)..base.id(6, 0)].to_vec()
}
