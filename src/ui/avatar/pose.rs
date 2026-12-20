//! La pose du corps, et les outils pour la faire varier avec le battement.

use super::space::{ease, lerp};
use std::f32::consts::PI;

macro_rules! pose {
    ($($name:ident = $rest:expr),* $(,)?) => {
        /// Position du corps. Bassin `x y z`, déplacement `gx gz`, tour `gy`,
        /// bascule `gp gr`, tête en bas `inv`, saut `j`, hanches `h*`, buste `c*`, tête `n*` (`p` penche, `y`
        /// tourne, `r` incline). Mains `l* r*` : vers l'extérieur, le haut,
        /// l'avant. Pieds `a* b*` : pareil, talon levé `p`, pointe ouverte `t`.
        #[derive(Clone, Copy, Debug)]
        pub struct Pose { $(pub $name: f32),* }
        pub const REST: Pose = Pose { $($name: $rest),* };
        pub const CHANNELS: usize = [$(stringify!($name)),*].len();
        impl Pose {
            pub fn channels(&mut self) -> [&mut f32; CHANNELS] { [$(&mut self.$name),*] }
            pub fn values(&self) -> [f32; CHANNELS] { [$(self.$name),*] }
        }
    };
}
pose!(
    x = 0.0,
    y = 0.06,
    z = 0.0,
    gx = 0.0,
    gz = 0.0,
    gy = 0.0,
    gp = 0.0,
    gr = 0.0,
    inv = 0.0,
    j = 0.0,
    hy = 0.0,
    hr = 0.0,
    hp = 0.0,
    cy = 0.0,
    cp = 0.0,
    cr = 0.0,
    ny = 0.0,
    np = 0.0,
    nr = 0.0,
    lx = 0.2,
    ly = -0.88,
    lz = 0.12,
    lh = 0.35,
    rx = 0.2,
    ry = -0.88,
    rz = 0.12,
    rh = 0.35,
    ax = 0.0,
    ay = 0.0,
    az = 0.0,
    ap = 0.0,
    at = 0.25,
    bx = 0.0,
    by = 0.0,
    bz = 0.0,
    bp = 0.0,
    bt = 0.25,
);

/// Vitesse de chaque articulation, dans l'ordre de [`Pose`], et si c'est un
/// appui, sans rebond : le bassin mène, le buste suit, la tête et les mains
/// traînent derrière.
pub const SPRINGS: [(f32, bool); CHANNELS] = [
    (1.088, false),
    (1.088, false),
    (1.088, false),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.088, false),
    (1.27, true),
    (1.088, false),
    (1.088, false),
    (1.088, false),
    (0.91, false),
    (0.91, false),
    (0.91, false),
    (0.792, false),
    (0.792, false),
    (0.792, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (0.734, false),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
    (1.27, true),
];

/// Aucun mouvement.
pub const STILL: Pose = Pose {
    x: 0.0,
    y: 0.0,
    z: 0.0,
    gx: 0.0,
    gz: 0.0,
    gy: 0.0,
    gp: 0.0,
    gr: 0.0,
    inv: 0.0,
    j: 0.0,
    hy: 0.0,
    hr: 0.0,
    hp: 0.0,
    cy: 0.0,
    cp: 0.0,
    cr: 0.0,
    ny: 0.0,
    np: 0.0,
    nr: 0.0,
    lx: 0.0,
    ly: 0.0,
    lz: 0.0,
    lh: 0.0,
    rx: 0.0,
    ry: 0.0,
    rz: 0.0,
    rh: 0.0,
    ax: 0.0,
    ay: 0.0,
    az: 0.0,
    ap: 0.0,
    at: 0.0,
    bx: 0.0,
    by: 0.0,
    bz: 0.0,
    bp: 0.0,
    bt: 0.0,
};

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
