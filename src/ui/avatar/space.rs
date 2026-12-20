//! Le strict nécessaire de géométrie : vecteurs et rotations.

use std::f32::consts::PI;
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl Add for V3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}
impl Sub for V3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        v(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = Self;
    fn neg(self) -> Self {
        self * -1.0
    }
}

impl V3 {
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: Self) -> Self {
        v(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Longueur 1, ou vers le haut si le vecteur est nul.
    pub fn unit(self) -> Self {
        let n = self.len();
        if n > 1e-6 { self * (1.0 / n) } else { v(0.0, 1.0, 0.0) }
    }
    pub fn lerp(self, o: Self, k: f32) -> Self {
        self + (o - self) * k
    }
}

/// Rotation, par ses trois axes.
#[derive(Clone, Copy)]
pub struct M3(pub V3, pub V3, pub V3);

impl Mul<V3> for M3 {
    type Output = V3;
    fn mul(self, p: V3) -> V3 {
        self.0 * p.x + self.1 * p.y + self.2 * p.z
    }
}
impl Mul for M3 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self(self * o.0, self * o.1, self * o.2)
    }
}

impl M3 {
    /// Étire chaque axe.
    pub fn scaled(self, r: V3) -> Self {
        Self(self.0 * r.x, self.1 * r.y, self.2 * r.z)
    }
    /// Entre deux rotations.
    pub fn towards(self, o: Self, k: f32) -> Self {
        let y = self.1.lerp(o.1, k).unit();
        let x = self.0.lerp(o.0, k);
        let x = (x - y * x.dot(y)).unit();
        Self(x, y, x.cross(y))
    }
}

/// Tourne de `y`, puis penche de `x`, puis incline de `z`.
pub fn turn(x: f32, y: f32, z: f32) -> M3 {
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
    M3(v(cy, 0.0, -sy), v(0.0, 1.0, 0.0), v(sy, 0.0, cy))
        * M3(v(1.0, 0.0, 0.0), v(0.0, cx, sx), v(0.0, -sx, cx))
        * M3(v(cz, sz, 0.0), v(-sz, cz, 0.0), v(0.0, 0.0, 1.0))
}

/// Plus petite rotation qui amène `a` sur `b` (longueur 1 tous les deux).
pub fn between(a: V3, b: V3) -> M3 {
    let (w, c) = (a.cross(b), a.dot(b));
    if c < -0.999 {
        return turn(PI, 0.0, 0.0);
    }
    let k = 1.0 / (1.0 + c);
    let col = |e: V3| e * c + w.cross(e) + w * (w.dot(e) * k);
    M3(col(v(1.0, 0.0, 0.0)), col(v(0.0, 1.0, 0.0)), col(v(0.0, 0.0, 1.0)))
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
/// Départ et arrivée en douceur, de 0 à 1.
pub fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotations_keep_lengths_and_reach_their_goal() {
        let m = turn(0.4, -1.2, 2.0);
        assert!(((m * v(1.0, 2.0, 3.0)).len() - v(1.0, 2.0, 3.0).len()).abs() < 1e-4);
        let (a, b) = (v(0.0, 1.0, 0.0), v(0.6, -0.5, 0.2).unit());
        assert!((between(a, b) * a - b).len() < 1e-4);
    }
}
