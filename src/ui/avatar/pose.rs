//! La pose du corps, et les outils pour la faire varier avec le battement.

use super::space::{ease, lerp};
use std::f32::consts::PI;

/// Vitesse d'une articulation, et si c'est un appui, sans rebond : le bassin
/// mène, le buste suit, la tête et les mains traînent derrière.
#[derive(Clone, Copy)]
pub struct Spring {
    pub quick: f32,
    pub ground: bool,
}

const HIPS: Spring = Spring { quick: 1.088, ground: false };
const CHEST: Spring = Spring { quick: 0.91, ground: false };
const HEAD: Spring = Spring { quick: 0.792, ground: false };
const HAND: Spring = Spring { quick: 0.734, ground: false };
const GROUND: Spring = Spring { quick: 1.27, ground: true };

macro_rules! pose {
    ($($name:ident = $rest:expr, $spring:expr);* $(;)?) => {
        /// Position du corps. Bassin `x y z`, déplacement `gx gz`, tour `gy`,
        /// bascule `gp gr`, tête en bas `inv`, saut `j`, hanches `h*`, buste `c*`, tête `n*` (`p` penche, `y`
        /// tourne, `r` incline). Mains `l* r*` : vers l'extérieur, le haut,
        /// l'avant. Pieds `a* b*` : pareil, talon levé `p`, pointe ouverte `t`.
        #[derive(Clone, Copy, Debug)]
        pub struct Pose { $(pub $name: f32),* }
        pub const REST: Pose = Pose { $($name: $rest),* };
        /// Aucun mouvement.
        pub const STILL: Pose = Pose { $($name: 0.0),* };
        pub const CHANNELS: usize = [$(stringify!($name)),*].len();
        /// Le ressort de chaque articulation, dans l'ordre de [`Pose`].
        pub const SPRINGS: [Spring; CHANNELS] = [$($spring),*];
        impl Pose {
            pub fn channels(&mut self) -> [&mut f32; CHANNELS] { [$(&mut self.$name),*] }
            pub fn values(&self) -> [f32; CHANNELS] { [$(self.$name),*] }
        }
    };
}
pose!(
    x = 0.0, HIPS;
    y = 0.06, HIPS;
    z = 0.0, HIPS;
    gx = 0.0, GROUND;
    gz = 0.0, GROUND;
    gy = 0.0, GROUND;
    gp = 0.0, GROUND;
    gr = 0.0, GROUND;
    inv = 0.0, HIPS;
    j = 0.0, GROUND;
    hy = 0.0, HIPS;
    hr = 0.0, HIPS;
    hp = 0.0, HIPS;
    cy = 0.0, CHEST;
    cp = 0.0, CHEST;
    cr = 0.0, CHEST;
    ny = 0.0, HEAD;
    np = 0.0, HEAD;
    nr = 0.0, HEAD;
    lx = 0.2, HAND;
    ly = -0.88, HAND;
    lz = 0.12, HAND;
    lh = 0.35, HAND;
    rx = 0.2, HAND;
    ry = -0.88, HAND;
    rz = 0.12, HAND;
    rh = 0.35, HAND;
    ax = 0.0, GROUND;
    ay = 0.0, GROUND;
    az = 0.0, GROUND;
    ap = 0.0, GROUND;
    at = 0.25, GROUND;
    bx = 0.0, GROUND;
    by = 0.0, GROUND;
    bz = 0.0, GROUND;
    bp = 0.0, GROUND;
    bt = 0.25, GROUND;
);

impl Pose {
    pub fn mix(self, o: &Self, k: f32) -> Self {
        let mut out = self;
        for (a, b) in out.channels().into_iter().zip(o.values()) {
            *a = lerp(*a, b, k);
        }
        out
    }
    /// Gestes amplifiés : `own`, le style de chaque danseur ; `soft`, la souplesse.
    pub fn bigger(mut self, own: f32, soft: f32) -> Self {
        let p = &mut self;
        for (v, k) in [
            (&mut p.hr, 1.35),
            (&mut p.hy, 1.3),
            (&mut p.hp, 1.2),
            (&mut p.cr, 1.4),
            (&mut p.cy, 1.25),
            (&mut p.cp, 1.15),
            (&mut p.nr, 1.25),
            (&mut p.x, 1.3),
            (&mut p.z, 1.3),
            (&mut p.y, 1.1),
        ] {
            *v *= lerp(1.0, k * own, (soft * 1.3).min(1.0));
        }
        self
    }
    /// Bras et tête d'une autre pose.
    pub fn with_arms(self, o: &Self) -> Self {
        Self {
            lx: o.lx,
            ly: o.ly,
            lz: o.lz,
            lh: o.lh,
            rx: o.rx,
            ry: o.ry,
            rz: o.rz,
            rh: o.rh,
            ny: o.ny,
            np: o.np,
            nr: o.nr,
            ..self
        }
    }
    /// La même pose, gauche et droite échangées.
    pub fn mirror(self) -> Self {
        let p = self;
        Self {
            x: -p.x,
            gx: -p.gx,
            gy: -p.gy,
            gr: -p.gr,
            hy: -p.hy,
            hr: -p.hr,
            cy: -p.cy,
            cr: -p.cr,
            ny: -p.ny,
            nr: -p.nr,
            lx: p.rx,
            ly: p.ry,
            lz: p.rz,
            lh: p.rh,
            rx: p.lx,
            ry: p.ly,
            rz: p.lz,
            rh: p.lh,
            ax: p.bx,
            ay: p.by,
            az: p.bz,
            ap: p.bp,
            at: p.bt,
            bx: p.ax,
            by: p.ay,
            bz: p.az,
            bp: p.ap,
            bt: p.at,
            ..p
        }
    }
}

/// Les deux bras à la même place : `x` vers l'extérieur, `y` le haut, `z` l'avant.
pub const fn arms(x: f32, y: f32, z: f32) -> Pose {
    Pose { lx: x, ly: y, lz: z, rx: x, ry: y, rz: z, ..REST }
}

pub fn s(b: f32) -> f32 {
    (PI * b).sin()
}
pub fn c(b: f32) -> f32 {
    (PI * b).cos()
}
/// 1 sur le battement, 0 entre deux.
pub fn h(b: f32) -> f32 {
    0.5 + 0.5 * (2.0 * PI * b).cos()
}
/// D'un côté à l'autre, avec un passage vif.
pub fn q(b: f32) -> f32 {
    (3.0 * c(b)).tanh()
}
pub fn up(v: f32) -> f32 {
    v.max(0.0)
}
/// Une valeur par battement ; `k` : vivacité du passage.
pub fn keys(b: f32, v: &[f32], k: f32) -> f32 {
    let n = b.floor();
    let at = |i: f32| v[(i as i64).rem_euclid(v.len() as i64) as usize];
    lerp(at(n - 1.0), at(n), ease((b - n) * k))
}
/// Reste toujours positif, entre 0 et `n`.
pub fn wrap(a: f32, n: f32) -> f32 {
    a.rem_euclid(n)
}
/// Un tour complet, pendant les `len` derniers battements de chaque période.
pub fn spin(b: f32, per: f32, len: f32) -> f32 {
    2.0 * PI * ((b / per).floor() + ease((wrap(b, per) - (per - len)) / len))
}
/// Va-et-vient en ligne droite, de -1 à 1.
pub fn tri(b: f32) -> f32 {
    (wrap(b, 2.0) - 1.0).abs() * 2.0 - 1.0
}
/// Choc sur le battement, qui retombe vite.
pub fn hit(b: f32, k: f32) -> f32 {
    (-wrap(b, 1.0) * k).exp()
}
