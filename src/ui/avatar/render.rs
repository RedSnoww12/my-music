//! Dessine les danseurs au processeur, point par point, dans une image : à
//! chaque point la surface la plus proche, puis la lumière du rendu choisi.
//! Pas d'appel direct à la carte graphique : le projet interdit l'`unsafe`.

use super::figure::Figure;
use super::look::Render;
use super::shape::Mat;
use super::space::{M3, V3, ease, turn, v};
use egui::{Color32, ColorImage, Pos2, Rect, pos2, vec2};

/// Le point de vue, et l'endroit de l'écran où tombe `target`.
#[derive(Clone, Copy)]
pub struct Camera {
    pub center: Pos2,
    pub target: V3,
    /// Taille d'une unité à la distance de `target`, en points.
    pub scale: f32,
    /// Distance de l'œil, en unités.
    pub far: f32,
    /// Angle autour des danseurs, et hauteur de l'œil.
    pub yaw: f32,
    pub pitch: f32,
    /// Largeur du bord adouci : un pixel.
    pub soft: f32,
}

impl Camera {
    pub fn view(&self) -> M3 {
        turn(self.pitch, 0.0, 0.0) * turn(0.0, -self.yaw, 0.0)
    }
    pub fn project(&self, p: V3) -> Pos2 {
        let p = self.view() * (p - self.target);
        self.center + vec2(p.x, -p.y) * (self.scale * self.far / (self.far - p.z).max(0.2))
    }
}

/// Un sommet à l'écran : place, proximité, normale vue de l'œil, éclat.
#[derive(Clone, Copy)]
struct Spot {
    x: f32,
    y: f32,
    near: f32,
    n: V3,
    tone: f32,
}

/// Un triangle à l'écran. La part de ses sommets `b` et `c` varie de `db` et
/// `dc` par point, depuis le sommet `a`.
struct Face {
    spots: [u32; 3],
    from: [f32; 2],
    db: [f32; 2],
    dc: [f32; 2],
    mat: u8,
    /// Vu de dos : sa normale est retournée.
    back: bool,
}

/// Le triangle le plus proche en un point ; `near` à 0 : aucun.
#[derive(Clone, Copy, Default)]
struct Cell {
    near: f32,
    face: u32,
}

/// Tableaux gardés d'une image à l'autre.
#[derive(Default)]
pub struct Scratch {
    spots: Vec<Spot>,
    faces: Vec<Face>,
    cells: Vec<Cell>,
}

pub struct Shot {
    pub cam: Camera,
    /// Points d'image par point d'écran.
    pub dense: f32,
    /// Bords lissés ; sinon de gros carrés bien nets.
    pub fine: bool,
    pub render: Render,
    /// Couleur du titre : elle éclaire les danseurs par derrière.
    pub color: [f32; 3],
    /// Rien n'est dessiné au-delà.
    pub clip: Rect,
}

/// Nombre de points d'image au plus.
const MOST: f32 = 4e5;

/// Image des danseurs, chacun posé à sa place, et l'endroit où l'afficher.
pub fn shoot(figures: &[(&Figure, V3)], shot: &Shot, tmp: &mut Scratch) -> Option<(Rect, ColorImage)> {
    let (cam, view) = (shot.cam, shot.cam.view());
    tmp.spots.clear();
    let (mut min, mut max) = (pos2(f32::MAX, f32::MAX), pos2(f32::MIN, f32::MIN));
    for (figure, place) in figures {
        let s = &figure.shape;
        for part in &s.parts {
            let space = s.spaces[usize::from(part.space)];
            let (m, nm, t) = (view * space.m, view * space.nm, view * (space.t + *place - cam.target));
            for k in part.verts.clone() {
                let p = m * s.loc[k] + t;
                let near = 1.0 / (cam.far - p.z).max(0.2);
                let at = cam.center + vec2(p.x, -p.y) * (cam.scale * cam.far * near);
                if space.on {
                    (min, max) = (min.min(at), max.max(at));
                }
                let n = (nm * s.nor[k]).unit();
                tmp.spots.push(Spot { x: at.x, y: at.y, near, n, tone: s.tone[k] });
            }
        }
    }
    let area = Rect::from_min_max(min, max).expand(2.0).intersect(shot.clip);
    if !area.is_positive() {
        return None;
    }
    // Un très grand écran n'a pas besoin de plus de finesse.
    let dense = shot.dense.min((MOST / area.area()).sqrt());
    // Origine sur la grille : les gros carrés ne glissent pas avec les danseurs.
    let grid = |v: f32| (v * dense).floor();
    let (x0, y0) = (grid(area.left()), grid(area.top()));
    // Taille arrondie : la texture change moins souvent de dimensions.
    let size = |v: f32| ((v * dense).ceil() as usize + 1).next_multiple_of(if shot.fine { 32 } else { 4 });
    let (wide, high) = (size(area.width()), size(area.height()));
    // Quatre essais par point d'image, pour des bords lisses.
    let sub = if shot.fine { 2 } else { 1 };
    let (w, h, fine) = (wide * sub, high * sub, dense * sub as f32);
    tmp.cells.clear();
    tmp.cells.resize(w * h, Cell::default());
    for p in &mut tmp.spots {
        (p.x, p.y) = (p.x * fine - x0 * sub as f32 - 0.5, p.y * fine - y0 * sub as f32 - 0.5);
    }
    tmp.faces.clear();
    let (mut from, mut mats) = (0, 0);
    for (figure, _) in figures {
        let s = &figure.shape;
        for part in s.parts.iter().filter(|p| s.spaces[usize::from(p.space)].on) {
            for t in &s.tris[part.tris.clone()] {
                tmp.fill((w, h), t.map(|k| from + k), mats + part.mat, part.both);
            }
        }
        from += s.loc.len() as u32;
        mats += s.mats.len() as u8;
    }
    let all: Vec<&Mat> = figures.iter().flat_map(|(f, _)| &f.shape.mats).collect();
    let light = Lamp::new(shot, &view);
    let seen = |mat: u8, (n, tone): (V3, f32), x: f32, y: f32| {
        light.shade(all[usize::from(mat)], n, tone, vec2(x + x0, y + y0) / dense - cam.center.to_vec2())
    };
    let mut pixels = vec![Color32::TRANSPARENT; wide * high];
    for (y, line) in pixels.chunks_exact_mut(wide).enumerate() {
        let row = |k: usize| &tmp.cells[(y * sub + k) * w..(y * sub + k + 1) * w];
        let (up, down) = (row(0), row(sub - 1));
        for (x, out) in line.iter_mut().enumerate() {
            let (i, j) = (x * sub, y * sub);
            let four = [up[i], up[i + sub - 1], down[i], down[i + sub - 1]];
            if four.iter().all(|c| c.near == 0.0) {
                continue;
            }
            let (px, py) = (x as f32, y as f32);
            let (first, last) = (&tmp.faces[four[0].face as usize], &tmp.faces[four[3].face as usize]);
            if four.iter().all(|c| c.near > 0.0 && tmp.faces[c.face as usize].mat == first.mat) {
                let a = tmp.surface(first, i, j);
                let d = tmp.surface(last, i + sub - 1, j + sub - 1);
                let turned = a.0 - d.0;
                // Surface régulière : un seul calcul suffit. Près du bord, où
                // passe le contour, on reste exigeant.
                let most = if a.0.z > 0.4 { 0.12 } else { 0.012 };
                if turned.dot(turned) < most && (a.1 - d.1).abs() < 0.06 {
                    *out = seen(first.mat, ((a.0 + d.0) * 0.5, a.1), px + 0.5, py + 0.5);
                    continue;
                }
            }
            let mut sum = [0_u16; 4];
            for (k, c) in four.iter().enumerate().filter(|(_, c)| c.near > 0.0) {
                let face = &tmp.faces[c.face as usize];
                let (dx, dy) = (k % 2, k / 2);
                let at = tmp.surface(face, i + dx, j + dy);
                let color = seen(face.mat, at, px + 0.25 + 0.5 * dx as f32, py + 0.25 + 0.5 * dy as f32);
                for (s, v) in sum.iter_mut().zip(color.to_array()) {
                    *s += u16::from(v);
                }
            }
            let [r, g, b, a] = sum.map(|v| (v / 4) as u8);
            *out = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    }
    let rect = Rect::from_min_size(pos2(x0, y0) / dense, vec2(wide as f32, high as f32) / dense);
    Some((rect, ColorImage::new([wide, high], pixels)))
}

/// Plus petit entier au-dessus de `v`, ou 0. Bien plus rapide que `ceil`, qui
/// est un appel de fonction sur les processeurs de base.
fn above(v: f32) -> i32 {
    let i = v as i32;
    if v > i as f32 { i + 1 } else { i.max(0) }
}

impl Scratch {
    #[cfg(test)]
    pub fn size(&self) -> usize {
        self.spots.capacity() + self.faces.capacity() + self.cells.capacity()
    }

    /// Remplit un triangle, là où il passe devant ce qui est déjà dessiné.
    fn fill(&mut self, (w, h): (usize, usize), mut spots: [u32; 3], mat: u8, both: bool) {
        let [a, mut b, mut c] = spots.map(|k| self.spots[k as usize]);
        let mut area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        // Vers l'œil, les sommets tournent à l'envers : l'axe vertical descend.
        let back = area > 0.0;
        if back && !both {
            return;
        }
        if !back {
            (b, c) = (c, b);
            spots.swap(1, 2);
            area = -area;
        }
        if area < 1e-5 {
            return;
        }
        let y0 = above(a.y.min(b.y).min(c.y));
        let y1 = above(a.y.max(b.y).max(c.y) + 1e-3).min(h as i32);
        if y0 >= y1 {
            return;
        }
        let k = 1.0 / area;
        let db = [(c.y - a.y) * k, (a.x - c.x) * k];
        let dc = [(a.y - b.y) * k, (b.x - a.x) * k];
        let slope = (b.near - a.near) * db[0] + (c.near - a.near) * dc[0];
        // Les trois parts doivent rester positives : chacune borne la ligne à
        // gauche ou à droite, et la borne avance d'autant à chaque ligne.
        let top = y0 as f32 - a.y;
        let (p, q) = (top * db[1] - a.x * db[0], top * dc[1] - a.x * dc[0]);
        let (mut left, mut right) = ([(0.0_f32, 0.0_f32); 2], [(w as f32 - 1.0, 0.0_f32); 2]);
        let (mut l, mut r) = (0, 0);
        let parts = [(p, db), (q, dc), (1.0 - p - q, [-db[0] - dc[0], -db[1] - dc[1]])];
        for (v, [across, down]) in parts {
            let t = -1.0 / if across == 0.0 { 1e-12 } else { across };
            let edge = ((v + 1e-4) * t, down * t);
            if across >= 0.0 {
                left[l.min(1)] = edge;
                l += 1;
            } else {
                right[r.min(1)] = edge;
                r += 1;
            }
        }
        let mut start = a.near + (b.near - a.near) * p + (c.near - a.near) * q;
        let fall = (b.near - a.near) * db[1] + (c.near - a.near) * dc[1];
        let face = self.faces.len() as u32;
        let mut shown = false;
        let last = w as f32 - 1.0;
        for line in self.cells[y0 as usize * w..y1 as usize * w].chunks_exact_mut(w) {
            let (from, to) = (left[0].0.max(left[1].0).max(0.0), right[0].0.min(right[1].0).min(last));
            if from <= to {
                let (x0, x1) = (above(from) as usize, to as usize + 1);
                let near = start + slope * x0 as f32;
                for (i, cell) in line.iter_mut().take(x1).skip(x0).enumerate() {
                    let near = near + slope * i as f32;
                    if near > cell.near {
                        *cell = Cell { near, face };
                        shown = true;
                    }
                }
            }
            for edge in left.iter_mut().chain(&mut right) {
                edge.0 += edge.1;
            }
            start += fall;
        }
        if shown {
            self.faces.push(Face { spots, from: [a.x, a.y], db, dc, mat, back });
        }
    }

    /// Normale et éclat d'un triangle en un point.
    fn surface(&self, f: &Face, x: usize, y: usize) -> (V3, f32) {
        let [a, b, c] = f.spots.map(|k| &self.spots[k as usize]);
        let (dx, dy) = (x as f32 - f.from[0], y as f32 - f.from[1]);
        let (p, q) = (dx * f.db[0] + dy * f.db[1], dx * f.dc[0] + dy * f.dc[1]);
        let n = a.n + (b.n - a.n) * p + (c.n - a.n) * q;
        (if f.back { -n } else { n }, a.tone + (b.tone - a.tone) * p + (c.tone - a.tone) * q)
    }
}

/// Les lumières, vues de l'œil.
struct Lamp {
    render: Render,
    up: V3,
    sun: V3,
    half: V3,
    back: V3,
    color: [f32; 3],
    far: f32,
    /// Pour retrouver la place d'un point depuis l'écran.
    unit: f32,
}

impl Lamp {
    fn new(shot: &Shot, view: &M3) -> Self {
        let sun = *view * v(-2.2, 4.2, 4.4).unit();
        Self {
            render: shot.render,
            up: view.1,
            sun,
            half: (sun + v(0.0, 0.0, 1.0)).unit(),
            back: *view * v(2.5, 2.5, -3.5).unit(),
            color: shot.color.map(|c| (c * 0.65 + 255.0 * 0.35) / 255.0 * 0.38),
            far: shot.cam.far,
            unit: 1.0 / (shot.cam.scale * shot.cam.far),
        }
    }

    /// `at` : place à l'écran, depuis le centre de la caméra.
    fn shade(&self, m: &Mat, n: V3, tone: f32, at: egui::Vec2) -> Color32 {
        let c = m.color.map(|c| c * tone);
        if m.flat {
            return paint(c);
        }
        let n = n.unit();
        let eye = v(-at.x * self.unit, at.y * self.unit, 1.0).unit();
        let edge = n.dot(eye).clamp(0.0, 1.0);
        match self.render {
            Render::Toon => {
                let day = n.dot(v(-0.4, 0.65, 0.6));
                let lit = ease((day + 0.12) / 0.04);
                let spark = if day >= 0.74 { 0.08 } else { 0.0 };
                let body = ease((edge - 0.13) / 0.08);
                const SHADE: [f32; 3] = [0.8, 0.66, 0.76];
                const LINE: [f32; 3] = [16.6, 9.4, 24.2];
                paint([0, 1, 2].map(|i| {
                    let flat = c[i] * (SHADE[i] + (0.96 - SHADE[i]) * lit + spark);
                    LINE[i] + (flat - LINE[i]) * body
                }))
            }
            Render::Hologram => {
                // Fines lignes, régulières de haut en bas.
                let y = -at.y * self.unit * self.far;
                let line = 0.86 + 0.14 * ease(((y * 52.0).rem_euclid(1.0) - 0.15) / 0.4);
                let rim = (1.0 - edge) * (1.0 - edge);
                const COLD: [f32; 3] = [10.2, 28.0, 45.9];
                const RIM: [f32; 3] = [89.0, 204.0, 255.0];
                let rgb = [0, 1, 2].map(|i| (c[i] * (0.74 + 0.28 * n.y) + COLD[i] + RIM[i] * rim) * line);
                paint(rgb).gamma_multiply(0.82 + 0.18 * (1.0 - edge))
            }
            Render::Soft | Render::Pixel => {
                let (sky, day, back) =
                    (n.dot(self.up) * 0.5 + 0.5, n.dot(self.sun).max(0.0), n.dot(self.back).max(0.0));
                let power = if m.gloss > 40.0 {
                    0.28
                } else if m.gloss > 14.0 {
                    0.13
                } else {
                    0.06
                };
                let spark =
                    power * 0.25 * (m.gloss * 0.5 + 1.0) * n.dot(self.half).max(0.0).powi(m.gloss as i32);
                let rim = (1.0 - edge).powi(3) * (0.68 + 0.32 * n.y) * 255.0;
                const GROUND: [f32; 3] = [0.604, 0.518, 0.69];
                const SUN: [f32; 3] = [0.5, 0.478, 0.451];
                const RIM: [f32; 3] = [0.13, 0.105, 0.17];
                paint([0, 1, 2].map(|i| {
                    let ambient = (GROUND[i] + (1.0 - GROUND[i]) * sky) * 0.82;
                    let light = ambient + SUN[i] * day + self.color[i] * back;
                    c[i] * light + spark * day * SUN[i] * 255.0 + RIM[i] * rim
                }))
            }
        }
    }
}

fn paint(c: [f32; 3]) -> Color32 {
    let [r, g, b] = c.map(|v| v.clamp(0.0, 255.0) as u8);
    Color32::from_rgb(r, g, b)
}
