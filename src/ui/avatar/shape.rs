//! Des surfaces tendues entre des anneaux : la forme est recalculée à chaque
//! image, les triangles restent les mêmes.

use super::space::{M3, V3, between, v};
use std::f32::consts::{PI, TAU};
use std::ops::Range;

/// Reflet d'un tissu : mat, sans être plat.
pub const CLOTH: f32 = 14.0;

pub struct Mat {
    pub color: [f32; 3],
    /// Netteté du reflet.
    pub gloss: f32,
    /// Couleur unie, sans lumière.
    pub flat: bool,
}

/// Repère où sont posés les points d'une surface : corps, tête, main…
#[derive(Clone, Copy)]
pub struct Space {
    pub m: M3,
    /// Le même, pour les normales.
    pub nm: M3,
    pub t: V3,
    pub on: bool,
}

impl Space {
    pub fn new(q: M3, r: V3, t: V3) -> Self {
        Self { m: q.scaled(r), nm: q.scaled(v(1.0 / r.x, 1.0 / r.y, 1.0 / r.z)), t, on: true }
    }
    pub fn at(&self, p: V3) -> V3 {
        self.m * p + self.t
    }
    /// Un repère posé dans celui-ci.
    pub fn child(&self, q: M3, r: V3, t: V3) -> Self {
        let c = Self::new(q, r, t);
        Self { m: self.m * c.m, nm: self.nm * c.nm, t: self.at(t), on: self.on }
    }
}

pub const ONE: M3 = M3(v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0));

pub struct Part {
    pub verts: Range<usize>,
    pub tris: Range<usize>,
    pub mat: u8,
    pub space: u8,
    /// Visible des deux côtés.
    pub both: bool,
}

/// `n` rangs de `w` points.
#[derive(Clone, Copy)]
pub struct Loft {
    at: usize,
    pub n: usize,
    pub w: usize,
    tris: (usize, usize),
}

impl Loft {
    /// Numéro d'un point, pour [`Shape::weld`].
    pub fn id(&self, i: usize, j: usize) -> usize {
        self.at + i * self.w + j
    }
}

pub struct Shape {
    pub loc: Vec<V3>,
    pub nor: Vec<V3>,
    /// Éclat de la couleur : 1, ou moins dans un pli.
    pub tone: Vec<f32>,
    pub tris: Vec<[u32; 3]>,
    pub parts: Vec<Part>,
    pub mats: Vec<Mat>,
    pub spaces: Vec<Space>,
    circles: Vec<Vec<(f32, f32)>>,
}

impl Shape {
    pub fn new(spaces: usize) -> Self {
        let circle =
            |w: usize| (0..w).map(move |j| (TAU * j as f32 / w as f32).sin_cos()).map(|(s, c)| (c, s));
        Self {
            loc: Vec::new(),
            nor: Vec::new(),
            tone: Vec::new(),
            tris: Vec::new(),
            parts: Vec::new(),
            mats: Vec::new(),
            spaces: vec![Space::new(ONE, v(1.0, 1.0, 1.0), V3::default()); spaces],
            circles: (0..=40).map(|w| circle(w).collect()).collect(),
        }
    }

    pub fn mat(&mut self, color: [f32; 3], gloss: f32) -> u8 {
        self.mats.push(Mat { color, gloss, flat: false });
        (self.mats.len() - 1) as u8
    }
    pub fn flat(&mut self, color: [f32; 3]) -> u8 {
        self.mats.push(Mat { color, gloss: 0.0, flat: true });
        (self.mats.len() - 1) as u8
    }

    /// Cosinus et sinus du point `j` sur `w`.
    pub fn cs(&self, w: usize, j: usize) -> (f32, f32) {
        self.circles[w][j]
    }

    pub fn loft(&mut self, (n, w): (usize, usize), mat: u8, space: u8) -> Loft {
        self.loft_with((n, w), mat, space, |_, _| false)
    }

    /// Comme `loft`, mais visible des deux côtés : une jupe montre son envers.
    pub fn loft_both(&mut self, (n, w): (usize, usize), mat: u8, space: u8) -> Loft {
        self.add_loft((n, w), mat, space, |_, _| false, true)
    }

    /// `skip(i, j)` : carreaux laissés ouverts.
    pub fn loft_with(
        &mut self,
        (n, w): (usize, usize),
        mat: u8,
        space: u8,
        skip: impl Fn(usize, usize) -> bool,
    ) -> Loft {
        self.add_loft((n, w), mat, space, skip, false)
    }

    fn add_loft(
        &mut self,
        (n, w): (usize, usize),
        mat: u8,
        space: u8,
        skip: impl Fn(usize, usize) -> bool,
        both: bool,
    ) -> Loft {
        let (at, from) = (self.loc.len(), self.tris.len());
        for j in 0..w {
            for i in (0..n - 1).filter(|i| !skip(*i, j)) {
                let [a, b] = [i * w + j, i * w + (j + 1) % w].map(|k| (at + k) as u32);
                let w = w as u32;
                self.tris.extend([[a, a + w, b], [b, a + w, b + w]]);
            }
        }
        let end = at + n * w;
        self.loc.resize(end, V3::default());
        self.nor.resize(end, V3::default());
        self.tone.resize(end, 1.0);
        let tris = (from, self.tris.len());
        self.parts.push(Part { verts: at..end, tris: from..tris.1, mat, space, both });
        Loft { at, n, w, tris }
    }

    pub fn put(&mut self, l: Loft, i: usize, j: usize, p: V3) {
        self.loc[l.at + i * l.w + j] = p;
    }
    pub fn get(&self, l: Loft, i: usize, j: usize) -> V3 {
        self.loc[l.at + i * l.w + j]
    }
    /// Point entre deux colonnes.
    pub fn between(&self, l: Loft, i: usize, f: f32) -> V3 {
        let m = f.floor();
        self.get(l, i, m as usize).lerp(self.get(l, i, m as usize + 1), f - m)
    }

    pub fn ring(&mut self, l: Loft, i: usize, o: V3, (u, w): (V3, V3), (r, d): (f32, f32)) {
        let k = l.at + i * l.w;
        for (p, (c, s)) in self.loc[k..k + l.w].iter_mut().zip(&self.circles[l.w]) {
            *p = o + u * (c * r) + w * (s * d);
        }
    }

    /// Nuance des rangs entiers.
    pub fn rib(&mut self, l: Loft, rows: &[(usize, f32)]) {
        for (i, k) in rows {
            self.tone[l.at + i * l.w..l.at + (i + 1) * l.w].fill(*k);
        }
    }

    /// Calcule les normales de la surface.
    pub fn done(&mut self, l: Loft) {
        let range = l.at..l.at + l.n * l.w;
        self.nor[range.clone()].fill(V3::default());
        for t in &self.tris[l.tris.0..l.tris.1] {
            let [a, b, c] = t.map(|k| self.loc[k as usize]);
            let n = (b - a).cross(c - a);
            for k in t {
                self.nor[*k as usize] += n;
            }
        }
        for n in &mut self.nor[range] {
            *n = *n * (1.0 / n.len().max(1e-12));
        }
    }

    /// Efface la couture entre deux surfaces qui se touchent.
    pub fn weld(&mut self, a: usize, b: usize) {
        let n = (self.nor[a] + self.nor[b]) * 0.5;
        (self.nor[a], self.nor[b]) = (n, n);
    }

    /// Tube le long de `pts` ; `side` : direction du premier point de l'anneau.
    pub fn sweep(&mut self, l: Loft, pts: &[V3], radius: impl Fn(f32, usize) -> f32, flat: f32, side: V3) {
        let (mut u, n) = (side, pts.len());
        for i in 0..n {
            let d = pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)];
            let d = d.unit();
            u = perpendicular(u, d);
            let r = radius(i as f32 / (n - 1) as f32, i);
            self.ring(l, i, pts[i], (u, u.cross(d)), (r, r * flat));
        }
        self.done(l);
    }

    pub fn tube(&mut self, w: usize, mat: u8, space: u8, pts: &[V3], radius: impl Fn(f32) -> f32) {
        let l = self.loft((pts.len(), w), mat, space);
        self.sweep(l, pts, |t, _| radius(t), 1.0, v(0.0, 0.0, 1.0));
    }

    /// Boule étirée.
    pub fn ball(&mut self, mat: u8, space: u8, o: V3, r: V3) {
        self.ball_at(mat, space, (o, ONE), r, (8, 10));
    }
    pub fn ball_at(&mut self, mat: u8, space: u8, (o, q): (V3, M3), r: V3, (n, w): (usize, usize)) {
        let l = self.loft((n, w), mat, space);
        for i in 0..n {
            // De bas en haut : les normales sortent.
            let (s, c) = (PI * i as f32 / (n - 1) as f32).sin_cos();
            for j in 0..w {
                let (x, z) = self.cs(w, j);
                let p = v(x * s, -c, z * s);
                self.put(l, i, j, o + q * v(p.x * r.x, p.y * r.y, p.z * r.z));
                self.nor[l.id(i, j)] = (q * v(p.x / r.x, p.y / r.y, p.z / r.z)).unit();
            }
        }
    }

    /// Anneau dans le plan de `q` ; `arc` : tour entier ou demi-tour.
    pub fn torus(
        &mut self,
        mat: u8,
        space: u8,
        (o, q): (V3, M3),
        (r, thick, high): (f32, f32, f32),
        arc: f32,
    ) {
        const N: usize = 33;
        let l = self.loft((N, 7), mat, space);
        for i in 0..N {
            let (s, c) = (arc * i as f32 / (N - 1) as f32).sin_cos();
            for j in 0..7 {
                let (a, b) = self.cs(7, j);
                let p = v(c * (r + a * thick), s * (r + a * thick) * high, b * thick);
                self.put(l, i, j, o + q * p);
                self.nor[l.id(i, j)] = q * v(a * c, a * s, b);
            }
        }
    }

    /// Disque épais, tourné vers le côté.
    pub fn puck(&mut self, mat: u8, space: u8, o: V3, (r, thick): (f32, f32)) {
        let l = self.loft((6, 20), mat, space);
        let h = thick / 2.0;
        for (i, (x, r)) in [(-h, 0.0), (-h, r), (-h, r), (h, r), (h, r), (h, 0.0)].into_iter().enumerate() {
            self.ring(l, i, o + v(x, 0.0, 0.0), (v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)), (r, r));
        }
        self.done(l);
    }
}

/// `u`, redressé à angle droit de `t`.
pub fn perpendicular(u: V3, t: V3) -> V3 {
    let w = u - t * u.dot(t);
    if w.dot(w) < 1e-8 {
        return t.cross(if t.x.abs() < 0.8 { v(1.0, 0.0, 0.0) } else { v(0.0, 0.0, 1.0) }).unit();
    }
    w.unit()
}

/// Articulation entre `a` et `b`, pour deux os de longueur `len`.
pub fn bend(a: V3, b: V3, len: f32, pole: V3) -> V3 {
    let d = b - a;
    a.lerp(b, 0.5) + perpendicular(pole, d.unit()) * (len * len - d.dot(d) * 0.25).max(0.0).sqrt()
}

/// Deux os, au raccord arrondi.
pub struct Limb {
    a: V3,
    m: V3,
    b: V3,
    u: V3,
    pub d: V3,
    pub e: V3,
    cut: f32,
    rad: f32,
}

impl Limb {
    pub fn new(a: V3, m: V3, b: V3, u: V3, rad: f32) -> Self {
        let (d, e) = ((m - a).unit(), (b - m).unit());
        let bent = 1.0 - d.lerp(e, 0.5).len();
        let cut = (0.11 + rad / (m - a).len().max(0.01) * 0.52 + bent * 0.23).min(0.43);
        Self { a, m, b, u: perpendicular(u, d), d, e, cut, rad }
    }
    /// Centre de l'anneau à `f` (0 à 1) et ses deux axes.
    pub fn frame(&self, f: f32) -> (V3, V3, V3) {
        let k = (f * 2.0 - 1.0 + self.cut) / (2.0 * self.cut);
        let (o, t) = if k <= 0.0 {
            (self.a.lerp(self.m, f * 2.0), self.d)
        } else if k >= 1.0 {
            (self.m.lerp(self.b, f * 2.0 - 1.0), self.e)
        } else {
            let (l, r) = (self.m.lerp(self.a, self.cut), self.m.lerp(self.b, self.cut));
            (l.lerp(self.m, k).lerp(self.m.lerp(r, k), k), self.d.lerp(self.e, k).unit())
        };
        let x = between(self.d, t) * self.u;
        (o, x, x.cross(t))
    }
    pub fn ring(&self, s: &mut Shape, l: Loft, i: usize, f: f32, (w, h): (f32, f32)) {
        let (o, x, y) = self.frame(f);
        s.ring(l, i, o, (x, y), (w * self.rad, h * self.rad));
    }
}

/// Rotation limitée à `most` autour de celle qui amène `a` sur `b`.
pub fn between_at_most(a: V3, b: V3, most: f32) -> M3 {
    let angle = a.dot(b).clamp(-1.0, 1.0).acos();
    if angle <= most {
        return between(a, b);
    }
    let side = perpendicular(b, a);
    between(a, a * most.cos() + side * most.sin())
}
