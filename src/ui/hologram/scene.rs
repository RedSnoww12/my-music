//! Dessin de la scène : petits haut-parleurs posés sur une eau sombre, et
//! pochettes projetées en lumière. Uniquement des maillages colorés, sans
//! vraie 3D ni effet de carte graphique.
//!
//! La scène a ses propres unités : l'origine est en haut au milieu, elle
//! mesure 640 de haut, et tout est mis à l'échelle de la fenêtre.

use super::sound::{LINE, RAYS, Sound, WAVE};
use crate::api::{Track, resize_google_thumb};
use crate::app::App;
use crate::ui::cover_color::Pixels;
use crate::ui::{animate_color, square_crop, theme};
use egui::epaint::{Mesh, Vertex};
use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, TextureId, Ui, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

/// Aplatissement du haut-parleur, vu de trois quarts, et des cercles au sol.
const FLAT: f32 = 0.22;
const FLOOR: f32 = 0.16;

/// Couleur de lumière, composantes de 0 à 255.
type Light = [f32; 3];
const WHITE: Light = [255.0; 3];

/// Place de la scène dans la fenêtre.
#[derive(Clone, Copy)]
pub struct Layout {
    pub rect: Rect,
    pub origin: Pos2,
    pub scale: f32,
    /// Écart entre deux haut-parleurs, en unités de scène.
    pub spread: f32,
}

/// Ce qui est commun à tous les titres d'une image.
struct Frame<'a> {
    app: &'a App,
    ctx: &'a egui::Context,
    spread: f32,
    sound: &'a Sound,
    /// Horloge des mouvements lents, arrêtée pendant la pause.
    t: f32,
}

pub fn paint(app: &App, ui: &Ui, l: Layout, at: f32, sound: &Sound, t: f32) {
    let painter = ui.painter().with_clip_rect(l.rect);
    let queue = &app.queue_cache.1;
    let color_of = |i: usize| {
        let Some(t) = queue.get(i) else { return vivid(theme::ACCENT) };
        // `get` lance l'analyse la première fois.
        let pixels = cover_url(t).and_then(|u| {
            app.cover_colors.get(&app.ctx, &app.rt, &u);
            app.cover_colors.pixels(&u)
        });
        let target = solid(vivid(pixels.and_then(|p| p.bright).unwrap_or(theme::ACCENT)), 1.0);
        light(animate_color(ui.ctx(), egui::Id::unique("hologram_light").with(&t.video_id), target))
    };
    let (low, high) = (at.max(0.0).floor(), at.max(0.0).ceil());
    let c = blend(color_of(low as usize), color_of(high as usize), (at - low).clamp(0.0, 1.0));

    background(&painter, l.rect, l.origin.y + 500.0 * l.scale, c);
    let base = Pen { p: &painter, o: l.origin, s: l.scale, alpha: 1.0 };
    let far = |i: &usize| (*i as f32 - at).abs();
    let mut shown: Vec<usize> = ((low as usize).saturating_sub(2)..=high as usize + 2)
        .filter(|i| *i < queue.len() && far(i) < 2.0)
        .collect();
    // Les plus éloignés d'abord : le titre du milieu passe devant.
    shown.sort_by(|a, b| far(b).total_cmp(&far(a)));
    let f = Frame { app, ctx: ui.ctx(), spread: l.spread, sound, t };
    for i in &shown {
        f.one(&base, *i as f32 - at, color_of(*i), queue.get(*i));
    }
    if shown.is_empty() {
        f.one(&base, 0.0, c, None);
    }
}

impl Frame<'_> {
    /// Un titre à `u` places du milieu : eau, haut-parleur, puis pochette.
    fn one(&self, base: &Pen, u: f32, c: Light, track: Option<&Track>) {
        let a = u.abs().min(1.0);
        let e = a * a * (3.0 - 2.0 * a);
        let x = u.signum() * (self.spread * a + (u.abs() - 1.0).max(0.0) * 420.0);
        // 1 au milieu, 0 sur les côtés, qui suivent à peine la musique.
        let near = 1.0 - e;
        let alpha = (2.0 - u.abs()).clamp(0.0, 1.0);
        let foot = Pen { o: base.at(x, 530.0 - e * 30.0), alpha, ..*base };
        let pen = Pen { s: base.s * (1.0 - e * 0.42), ..foot };
        let z = self.sound.cone.clamp(-0.1, 1.0) * (0.25 + 0.75 * near);
        self.water(&foot, near, c, z);
        self.rings(&pen, near, c, z);
        let body = Pen { s: pen.s * 0.4, ..pen };
        let eye = speaker(&body, near, c, z, self.sound) * 0.4;
        if let Some(track) = track {
            self.beam(&pen, near, c, z, eye);
            let url = cover_url(track);
            let px = url.and_then(|u| self.app.cover_colors.pixels(&u));
            self.art(&pen, u, near, c, z, cover(self.ctx, track), px.as_deref());
        }
        // Source de lumière, au sommet du dôme.
        pen.glow(0.0, eye, vec2(74.0 + 34.0 * z, 46.0 + 22.0 * z), c, 0.75);
        pen.glow(0.0, eye, vec2(21.0 + 9.0 * z, 10.0 + 5.0 * z), WHITE, 1.0);
    }

    /// Reflets sur l'eau : des colonnes de lumière hachées par les rides.
    fn water(&self, pen: &Pen, near: f32, c: Light, z: f32) {
        const ROWS: u32 = 64;
        const COLS: u32 = 30;
        let (top, bottom, half) = (22.0, 370.0, 120.0 + 190.0 * near);
        let mut m = Mesh::default();
        m.vertices.reserve(((ROWS + 1) * (COLS + 1)) as usize);
        for j in 0..=ROWS {
            let v = j as f32 / ROWS as f32;
            // Les rides s'écartent vers l'avant.
            let y = top + (bottom - top) * v.powf(1.25);
            let fall = (v * 7.0).min(1.0) * (1.0 - v).powf(1.3);
            let wide = 1.0 + 0.25 * v;
            for i in 0..=COLS {
                let x = (i as f32 / COLS as f32 * 2.0 - 1.0) * half;
                let col = |at: f32, w: f32| (-((x - at) / (w * wide)).powi(2)).exp();
                // Trois reflets au milieu, un seul sous les côtés.
                let light = (0.75 - 0.4 * near) * col(0.0, 44.0 + 20.0 * near)
                    + near * 0.62 * (col(-200.0, 42.0) + col(200.0, 42.0));
                let edge = (1.0 - (x / half).powi(8)).max(0.0);
                let row = hash(j) * 50.0;
                let ripple = noise(x / 42.0 + row, j as f32 * 0.55 - self.t * 0.9);
                let a = light * fall * edge * (0.22 + 1.1 * ripple * ripple) * (1.0 + 0.6 * z);
                m.colored_vertex(pen.at(x, y), glowing(c, a * pen.alpha));
            }
        }
        sheet(&mut m, COLS, ROWS);
        pen.p.add(m);
        pen.glow(0.0, 10.0, vec2(230.0 + 170.0 * near, 62.0), c, 0.22 + 0.22 * z);
    }

    /// Cercles au sol ; un coup de basse en envoie un vers l'extérieur.
    fn rings(&self, pen: &Pen, near: f32, c: Light, z: f32) {
        for i in 0..5 {
            let r = 165.0 + 49.0 * i as f32;
            // Le cercle s'éclaire quand une onde le traverse.
            let hit = self.sound.waves.iter().map(|age| {
                let d = (wave_radius(age / WAVE) - r) / 26.0;
                (-d * d).exp() * (1.0 - age / WAVE)
            });
            let a = 0.55 - 0.1 * i as f32 + 0.15 * z + near * hit.sum::<f32>();
            pen.ellipse(8.0, r, 5.0, glowing(c, a * 0.22 * pen.alpha));
            pen.ellipse(8.0, r, 1.7, glowing(blend(c, WHITE, 0.15), a * pen.alpha));
        }
        for age in &self.sound.waves {
            let q = age / WAVE;
            let a = 0.6 * (1.0 - q).powi(2) * near * pen.alpha;
            pen.ellipse(8.0, wave_radius(q), 5.0 * (1.0 - q) + 1.0, glowing(c, a));
        }
    }

    /// Faisceau : de fins rayons qui partent de la source et s'éteignent
    /// dans la pochette. Ils suivent les fréquences du son.
    fn beam(&self, pen: &Pen, near: f32, c: Light, z: f32, eye: f32) {
        const THIN: u32 = 52;
        let (top, half) = (ART_BOTTOM - 40.0, 215.0);
        let mut m = Mesh::default();
        let color = |a: f32| glowing(c, a * pen.alpha);
        for (x, a) in [(half, 0.16), (half * 0.6, 0.16)] {
            let n = m.vertices.len() as u32;
            m.colored_vertex(pen.at(0.0, eye), color(a + 0.16 * z));
            m.colored_vertex(pen.at(-x, top), Color32::TRANSPARENT);
            m.colored_vertex(pen.at(0.0, top), color(0.05 + 0.06 * z));
            m.colored_vertex(pen.at(x, top), Color32::TRANSPARENT);
            m.add_triangle(n, n + 1, n + 2);
            m.add_triangle(n, n + 2, n + 3);
        }
        let start = glowing(blend(c, WHITE, 0.35), 0.3 * pen.alpha);
        for i in 0..THIN {
            let x = (i as f32 + hash(i)) / THIN as f32 * 2.0 - 1.0;
            let band = ((x.abs() * RAYS as f32) as usize).min(RAYS - 1);
            let live = self.sound.rays[band] * near;
            let blink = 0.6 + 0.4 * (self.t * (0.6 + hash(i + 90)) + hash(i + 50) * TAU).sin();
            let a = (0.1 + 0.16 * hash(i + 200)) * blink + 0.3 * live;
            let reach = 0.65 + 0.35 * hash(i + 300) + 0.15 * live;
            let (end_y, w) = (eye + (top - eye) * reach, 1.2 + 2.6 * hash(i + 400));
            let end_x = x * half * reach;
            let n = m.vertices.len() as u32;
            m.colored_vertex(pen.at(0.0, eye), start);
            m.colored_vertex(pen.at(end_x * 0.6 - w, eye + (end_y - eye) * 0.6), color(a));
            m.colored_vertex(pen.at(end_x * 0.6 + w, eye + (end_y - eye) * 0.6), color(a));
            m.colored_vertex(pen.at(end_x, end_y), Color32::TRANSPARENT);
            m.add_triangle(n, n + 1, n + 2);
            m.add_triangle(n + 1, n + 3, n + 2);
        }
        pen.p.add(m);
    }

    /// Pochette en lumière : les parties sombres disparaissent, les bords se
    /// défont en poussière, et les parties claires ressortent en relief. Elle
    /// pivote lentement, et un rayon la redessine de bas en haut.
    #[allow(clippy::too_many_arguments)]
    fn art(
        &self,
        pen: &Pen,
        u: f32,
        near: f32,
        c: Light,
        z: f32,
        image: Option<(TextureId, Rect)>,
        px: Option<&Pixels>,
    ) {
        let t = self.t;
        let bulk = 1.0 + 0.025 * z;
        // Les pochettes de côté regardent vers le milieu et bougent moins.
        let turn = (t * 0.7).sin() * (0.25 + 0.37 * near) - u.clamp(-1.0, 1.0) * 0.4;
        let shape = Relief { px, t, turn: turn.sin_cos(), depth: 1.0 + 0.7 * z, bulk };
        pen.glow(0.0, ART_BOTTOM - ART / 2.0, vec2(330.0, 270.0), c, 0.13 + 0.12 * z);
        self.swirls(pen, near, c, z);

        if let Some((texture, uv)) = image {
            const N: u32 = 36;
            let points: Vec<(Vec2, f32, f32)> = (0..(N + 1) * (N + 1))
                .map(|i| vec2((i % (N + 1)) as f32, (i / (N + 1)) as f32) / N as f32 * 2.0 - Vec2::splat(1.0))
                .map(|g| (g, shape.lum(g), shape.mask(g) * shape.fresh(g.y)))
                .collect();
            let flicker = 0.92 + 0.08 * noise(t * 7.0, 3.0);
            // Les couleurs se séparent un peu, et nettement pendant un parasite.
            let split = 1.6 + 1.2 * z + if burst(t).is_some() { 7.0 } else { 0.0 };
            let [red, green, blue] = blend(WHITE, c, 0.16);
            // Deux tranches de lumière derrière l'image : l'épaisseur se voit
            // quand elle pivote. Puis l'image, en rouge et en bleu-vert.
            for (back, dx, tint, a) in [
                (-64.0, 0.0, c, 0.13),
                (-32.0, 0.0, c, 0.2),
                (0.0, -split, [red, 0.0, 0.0], 1.0),
                (0.0, split, [0.0, green, blue], 1.0),
            ] {
                let mut m = Mesh::with_texture(texture);
                m.vertices.extend(points.iter().map(|(g, lum, light)| {
                    let p = shape.place(*g, *lum, back) + vec2(dx, 0.0);
                    let uv = uv.lerp_inside((*g + Vec2::splat(1.0)) / 2.0);
                    Vertex {
                        pos: pen.at(p.x, p.y),
                        uv,
                        color: glowing(tint, a * light * flicker * pen.alpha),
                    }
                }));
                sheet(&mut m, N, N);
                pen.p.add(m);
            }
            scan_lines(pen, t);
            self.sweep(pen, &shape, c);
        }
        self.contours(pen, &shape, c, z);
        self.dust(pen, &shape, near, c, z);
        self.surface(pen, near, c, z);
        self.glitches(pen, near, c);
    }

    /// Courbes de niveau posées sur le relief de la pochette.
    fn contours(&self, pen: &Pen, shape: &Relief, c: Light, z: f32) {
        let mut m = Mesh::default();
        for j in 0..11 {
            let y = -0.9 + j as f32 * 0.18;
            let line = (0..=48).map(|i| {
                let g = vec2(i as f32 / 24.0 - 1.0, y);
                // Un peu devant l'image : les courbes glissent dessus.
                let lum = shape.lum(g);
                let p = shape.place(g, lum, 26.0);
                let a = shape.mask(g) * (0.05 + (0.28 + 0.2 * z) * lum);
                (pen.at(p.x, p.y), glowing(blend(c, WHITE, 0.35), a * pen.alpha))
            });
            ribbon(&mut m, line, 1.0);
        }
        pen.p.add(m);
    }

    /// Rayon qui monte et redessine la pochette : un trait vif qui suit le
    /// relief, et sa traîne de lumière dessous.
    fn sweep(&self, pen: &Pen, shape: &Relief, c: Light) {
        const COLS: u32 = 48;
        const TRAIL: [(f32, f32); 4] = [(0.0, 0.5), (0.05, 0.22), (0.16, 0.08), (0.36, 0.0)];
        let y = sweep_y(self.t);
        if y.abs() > 1.0 {
            return;
        }
        let spot = |i: u32, dy: f32| {
            let g = vec2(i as f32 / COLS as f32 * 2.0 - 1.0, (y + dy).min(1.0));
            let (lum, side) = (shape.lum(g), 1.0 - g.x.powi(6));
            let p = shape.place(g, lum, 14.0);
            (pen.at(p.x, p.y), (0.3 + 0.7 * shape.mask(g)) * side * (1.0 - y.powi(8)) * pen.alpha)
        };
        let mut m = Mesh::default();
        for (dy, a) in TRAIL {
            for i in 0..=COLS {
                let (p, k) = spot(i, dy);
                m.colored_vertex(p, glowing(c, a * k));
            }
        }
        sheet(&mut m, COLS, TRAIL.len() as u32 - 1);
        for (w, tint, a) in [(7.0, c, 0.35), (2.0, blend(c, WHITE, 0.75), 0.95)] {
            let line = (0..=COLS).map(|i| spot(i, 0.0)).map(|(p, k)| (p, glowing(tint, a * k)));
            ribbon(&mut m, line, w * pen.s.max(0.5));
        }
        pen.p.add(m);
    }

    /// Poussière de lumière qui se détache de la pochette.
    fn dust(&self, pen: &Pen, shape: &Relief, near: f32, c: Light, z: f32) {
        let count = 150 + (260.0 * near) as u32;
        let mut m = Mesh::default();
        for i in 0..count {
            let g = vec2(hash(i * 3), hash(i * 3 + 1)) * 2.2 - Vec2::splat(1.1);
            let inside = g.clamp(Vec2::splat(-0.97), Vec2::splat(0.97));
            let life = (hash(i * 3 + 2) + self.t * (0.05 + 0.09 * hash(i + 7000))).fract();
            let away = 1.0 + life * (0.22 + 0.16 * z);
            let p = shape.at(inside);
            let mid = ART_BOTTOM - ART / 2.0;
            let turn = (self.t * 0.7 + i as f32).sin() * 5.0;
            let at = vec2(p.x * away + g.x * 26.0 + turn, mid + (p.y - mid) * away - life * 26.0);
            let a = (life * PI).sin() * (0.2 + 0.9 * shape.lum(inside)) * (0.7 + 0.5 * z);
            let color = blend(shape.color(inside), blend(c, WHITE, 0.4), 0.55);
            let r = (0.5 + 0.9 * hash(i + 9000)) * pen.s.clamp(0.7, 1.1);
            m.add_colored_rect(
                Rect::from_center_size(pen.at(at.x, at.y), Vec2::splat(r * 2.0)),
                glowing(color, a * pen.alpha),
            );
        }
        pen.p.add(m);
    }

    /// Nappe d'ondes sous la pochette : la forme du son, en direct.
    fn surface(&self, pen: &Pen, near: f32, c: Light, z: f32) {
        let mut m = Mesh::default();
        let gain = self.sound.gain() * near;
        for k in 0..7 {
            let kf = k as f32;
            let half = (300.0 - kf * 27.0) * (0.72 + 0.28 * near);
            let y = ART_BOTTOM - 46.0 + kf * 11.0;
            let points: Vec<(Pos2, f32)> = (0..LINE)
                .map(|i| {
                    let x = i as f32 / (LINE - 1) as f32 * 2.0 - 1.0;
                    let calm = (x * (5.0 + kf) + self.t * 0.9 + kf * 1.7).sin() * 4.0
                        + (x * 13.0 - self.t * 0.6 + kf).sin() * 2.0;
                    let live = (self.sound.line[(i + k * 9) % LINE] * gain).clamp(-1.0, 1.0);
                    let side = 1.0 - x.abs().powi(3);
                    // Plus haut sur les bords : la nappe forme une coupe.
                    let lift = x * x * 26.0;
                    (pen.at(x * half, y + calm - lift - live * 20.0 * side), side.max(0.0))
                })
                .collect();
            let a = (0.34 + 0.22 * z) * (1.0 - kf * 0.07);
            let hot = blend(c, WHITE, 0.3);
            ribbon(&mut m, points.iter().map(|(p, s)| (*p, glowing(c, a * 0.3 * s * pen.alpha))), 3.6);
            ribbon(&mut m, points.iter().map(|(p, s)| (*p, glowing(hot, a * s * pen.alpha))), 1.1);
            for (p, s) in points.iter().skip(k * 2 % 5).step_by(5) {
                let dot = Rect::from_center_size(*p, Vec2::splat(2.6 * pen.s.max(0.6)));
                m.add_colored_rect(dot, glowing(blend(c, WHITE, 0.55), s * 0.8 * pen.alpha));
            }
        }
        pen.p.add(m);
    }

    /// Filets de points qui tournent autour de la pochette.
    fn swirls(&self, pen: &Pen, near: f32, c: Light, z: f32) {
        let mut m = Mesh::default();
        for k in 0..6 {
            let kf = k as f32;
            let seed = hash(k + 500);
            let r = vec2(232.0 + 26.0 * kf * (0.4 + 0.6 * near), 74.0 + 22.0 * seed * kf);
            let y = ART_BOTTOM - ART * (0.3 + 0.13 * kf);
            let tilt = (seed - 0.5) * 0.5;
            let spin = self.t * (0.1 + 0.07 * seed) * if k % 2 == 0 { 1.0 } else { -1.0 } + seed * TAU;
            let line = |i: u32| {
                let a = i as f32 / 110.0 * 3.6 + spin;
                let wave = 1.0 + 0.05 * (a * 4.0 + self.t).sin();
                let (sin, cos) = a.sin_cos();
                let p = vec2(cos * r.x, sin * r.y) * wave;
                let end = (i as f32 / 110.0 * PI).sin();
                (pen.at(p.x, y + p.y + p.x * tilt), end * end * (0.3 + 0.25 * z) * pen.alpha)
            };
            ribbon(&mut m, (0..=110).map(line).map(|(p, a)| (p, glowing(c, a * 0.6))), 1.0);
            for (p, a) in (0..=110).step_by(3).map(line) {
                let dot = Rect::from_center_size(p, Vec2::splat(1.9 * pen.s.max(0.6)));
                m.add_colored_rect(dot, glowing(blend(c, WHITE, 0.3), a * 1.6));
            }
        }
        pen.p.add(m);
    }

    /// Petits traits parasites, comme un signal imparfait.
    fn glitches(&self, pen: &Pen, near: f32, c: Light) {
        let mut m = Mesh::default();
        for i in 0..9 {
            let beat = self.t * 0.8 + hash(i + 40) * 10.0;
            let seed = i * 977 + beat as u32 * 131;
            if hash(seed) > 0.6 {
                continue;
            }
            let side = if hash(seed + 1) > 0.5 { 1.0 } else { -1.0 };
            let x = side * (170.0 + (60.0 + 80.0 * near) * hash(seed + 2));
            let y = ART_BOTTOM - ART * hash(seed + 3);
            let half = 14.0 + 16.0 * hash(seed + 4);
            let a = (beat.fract() * PI).sin() * 0.75 * pen.alpha;
            let hot = glowing(blend(c, WHITE, 0.7), a);
            ribbon(
                &mut m,
                [
                    (-1.0, Color32::TRANSPARENT),
                    (-0.2, glowing(c, a)),
                    (0.5, hot),
                    (1.0, Color32::TRANSPARENT),
                ]
                .into_iter()
                .map(|(q, color)| (pen.at(x + q * half, y), color)),
                3.0 * pen.s.max(0.5),
            );
        }
        pen.p.add(m);
    }
}

/// Côté de la pochette projetée, et hauteur de son bas au-dessus du pied.
const ART: f32 = 390.0;
const ART_BOTTOM: f32 = -128.0;

fn wave_radius(q: f32) -> f32 {
    125.0 + 290.0 * q
}

/// Durée d'un passage du rayon, et d'un cycle de parasites, en secondes.
const SWEEP: f32 = 3.4;
const BURST: f32 = 4.7;

/// Hauteur du rayon, de 1 (bas de la pochette) à -1 (haut), et un peu au-delà.
fn sweep_y(t: f32) -> f32 {
    1.15 - 2.5 * (t / SWEEP).fract()
}

/// Parasite en cours : un numéro qui change plusieurs fois pendant les
/// quelques dixièmes de seconde qu'il dure.
fn burst(t: f32) -> Option<u32> {
    let cycle = (t / BURST) as u32;
    let into = (t / BURST).fract() * BURST - (1.0 + 2.5 * hash(cycle + 600));
    (0.0..0.32).contains(&into).then(|| cycle * 8 + (into * 11.0) as u32)
}

/// Forme de la pochette. Les points sont repérés de -1 à 1.
struct Relief<'a> {
    px: Option<&'a Pixels>,
    t: f32,
    /// Sinus et cosinus de l'angle de la pochette, qui pivote sur elle-même.
    turn: (f32, f32),
    depth: f32,
    bulk: f32,
}

impl Relief<'_> {
    fn color(&self, g: Vec2) -> Light {
        self.px.map_or([128.0; 3], |p| p.at((g + Vec2::splat(1.0)) / 2.0))
    }

    /// Clarté, de 0 à 1 : ce qui est clair est plus près.
    fn lum(&self, g: Vec2) -> f32 {
        let [r, v, b] = self.color(g);
        (0.3 * r + 0.55 * v + 0.15 * b) / 255.0
    }

    fn at(&self, g: Vec2) -> Vec2 {
        self.place(g, self.lum(g), 0.0)
    }

    /// Place dans la scène d'un point de clarté `lum`, avancé de `front`.
    fn place(&self, g: Vec2, lum: f32, front: f32) -> Vec2 {
        let half = ART / 2.0 * self.bulk;
        let mut x = g.x * half;
        let y = g.y * half + (g.y * 5.0 + g.x * 2.0 + self.t * 1.5).sin() * 1.8;
        if let Some(n) = burst(self.t) {
            // Trois bandes se décalent un instant, comme un signal perdu.
            for i in 0..3 {
                let band = hash(n * 3 + i) * 1.8 - 0.9;
                if (g.y - band).abs() < 0.05 + 0.09 * hash(n * 3 + i + 50) {
                    x += 46.0 * (hash(n * 3 + i + 90) - 0.5);
                }
            }
        }
        let depth = (lum - 0.4) * 46.0 * self.depth + front;
        let (sin, cos) = self.turn;
        // Ce qui est plus près de nous est plus grand.
        let near = 900.0 / (900.0 - (depth * cos - x * sin));
        vec2((x * cos + depth * sin) * near, y * near + ART_BOTTOM - ART / 2.0)
    }

    /// Éclat à la hauteur `y` : vif au passage du rayon, puis il retombe.
    fn fresh(&self, y: f32) -> f32 {
        let since = (y - sweep_y(self.t)).rem_euclid(2.5) / 2.5;
        0.76 + 0.24 * (-since * 2.6).exp()
    }

    /// Opacité : pleine au milieu, bord irrégulier qui se défait.
    fn mask(&self, g: Vec2) -> f32 {
        let a = g.y.atan2(g.x);
        let rough = 0.5 * (a * 5.0 + self.t * 0.35).sin()
            + 0.3 * (a * 11.0 - self.t * 0.5).sin()
            + 0.2 * (a * 23.0 + self.t * 0.8).sin();
        let r = (g.x.abs().powi(4) + g.y.abs().powi(4)).powf(0.25) + rough * 0.07;
        // Déchiré comme un nuage, et pas seulement flou.
        // Deux tailles de bruit, de biais : on ne voit pas de carrés.
        let p = vec2(g.x * 0.8 - g.y * 0.6, g.x * 0.6 + g.y * 0.8);
        let bend = vec2((p.y * 5.0 + self.t * 0.2).sin(), (p.x * 5.0).sin()) * 0.12;
        let layer = |k: f32| noise((p.x + bend.x) * k + 20.0, (p.y + bend.y) * k + self.t * 0.25) - 0.5;
        let torn = layer(3.6) * 0.34 + layer(8.0) * 0.2;
        // Toujours éteint avant le bord de l'image, qui se verrait.
        let rim = ((1.0 - g.x.abs().max(g.y.abs())) / 0.16).clamp(0.0, 1.0);
        let k = ((0.95 - r - torn) / 0.26).clamp(0.0, 1.0).min(rim);
        k * k * (3.0 - 2.0 * k)
    }
}

/// Fines lignes sombres qui montent lentement, comme sur un écran de
/// projection, avec des bandes plus marquées qui défilent.
fn scan_lines(pen: &Pen, t: f32) {
    const STEP: f32 = 3.0;
    let half = ART * 0.58;
    let (w, height) = (half * pen.s, half * 2.0 * pen.s);
    let top = pen.at(0.0, ART_BOTTOM - ART / 2.0 - half).y - (t * 4.0).fract() * STEP;
    let mut m = Mesh::default();
    for i in 0..(height / STEP) as u32 {
        let y = top + i as f32 * STEP;
        let band = ((y - pen.o.y) / pen.s * 0.035 + t * 2.2).sin().max(0.0).powi(3);
        // Éteintes vers les bords, sinon on devine un carré.
        let rim = (1.0 - ((y - top) / height * 2.0 - 1.0).abs()) * 4.0;
        let a = (66.0 + 60.0 * band) * pen.alpha * rim.clamp(0.0, 1.0);
        let dark = Color32::from_black_alpha(a as u8);
        let ends = [(-1.0, Color32::TRANSPARENT), (-0.7, dark), (0.7, dark), (1.0, Color32::TRANSPARENT)];
        ribbon(&mut m, ends.into_iter().map(|(x, color)| (pos2(pen.o.x + x * w, y + 0.5), color)), 1.0);
    }
    pen.p.add(m);
}

/// Pièce sombre, à peine teintée, avec l'horizon à la hauteur `horizon`.
fn background(p: &Painter, rect: Rect, horizon: f32, c: Light) {
    let rows = [
        (rect.top(), [2.0, 4.0, 12.0]),
        (horizon - 30.0, blend([2.0, 6.0, 18.0], c, 0.035)),
        (horizon + 20.0, blend([2.0, 5.0, 15.0], c, 0.02)),
        (rect.bottom(), [1.0, 2.0, 10.0]),
    ];
    let mut m = Mesh::default();
    for (y, color) in rows {
        m.colored_vertex(pos2(rect.left(), y), solid(color, 1.0));
        m.colored_vertex(pos2(rect.right(), y), solid(color, 1.0));
    }
    sheet(&mut m, 1, 3);
    p.add(m);
}

/// Halo de la vue épurée : un grand disque de lumière derrière la pochette
/// `cover`. Il gonfle lentement en entier, et une onde plus claire va du
/// centre vers le bord.
pub fn halo(p: &Painter, cover: Rect, color: Color32, sound: &Sound) {
    const SEG: u32 = 96;
    const RINGS: u32 = 28;
    /// Temps que met l'onde pour atteindre le bord, en secondes.
    const TRAVEL: f32 = 1.5;
    let c = blend(light(color), WHITE, 0.12);
    let radius = cover.width() * 1.12 * (1.0 + 0.16 * sound.swell(0.0));
    let mut m = Mesh::default();
    for n in 0..=RINGS {
        let t = n as f32 / RINGS as f32;
        // Plein au centre, puis de plus en plus doux jusqu'au bord.
        let body = 0.56 * (1.0 - t).powf(1.5);
        let wave = sound.swell(t * TRAVEL) * (1.0 - t).powf(0.6);
        let tone = solid(c, body + 0.5 * wave * (1.0 - body));
        for i in 0..SEG {
            let (sin, cos) = (i as f32 / SEG as f32 * TAU).sin_cos();
            m.colored_vertex(cover.center() + vec2(cos, sin) * radius * t, tone);
        }
        if n > 0 {
            bridge(&mut m, (n - 1) * SEG, n * SEG, SEG);
        }
    }
    p.add(m);
}

/// Couleur du halo : celle de la pochette `url`, en vif.
pub fn halo_color(app: &App, url: Option<&str>) -> Color32 {
    let pixels = url.and_then(|u| {
        app.cover_colors.get(&app.ctx, &app.rt, u);
        app.cover_colors.pixels(u)
    });
    solid(vivid(pixels.and_then(|p| p.bright).unwrap_or(theme::ACCENT)), 1.0)
}

/// Rayon et hauteur du haut-parleur.
const R: f32 = 278.0;
const H: f32 = 84.0;
/// Reflets du métal sur la tranche, de gauche à droite.
const METAL: [(f32, Light); 10] = [
    (0.0, [43.0, 48.0, 59.0]),
    (0.06, [12.0, 14.0, 20.0]),
    (0.2, [23.0, 27.0, 36.0]),
    (0.31, [74.0, 82.0, 97.0]),
    (0.39, [22.0, 26.0, 34.0]),
    (0.6, [13.0, 16.0, 23.0]),
    (0.7, [59.0, 67.0, 82.0]),
    (0.8, [18.0, 21.0, 29.0]),
    (0.95, [9.0, 11.0, 16.0]),
    (1.0, [57.0, 64.0, 78.0]),
];
/// Même chose sur la couronne du dessus.
const TOP: [(f32, Light); 5] = [
    (0.0, [89.0, 97.0, 111.0]),
    (0.25, [27.0, 31.0, 40.0]),
    (0.5, [44.0, 50.0, 62.0]),
    (0.75, [20.0, 23.0, 30.0]),
    (1.0, [75.0, 83.0, 98.0]),
];

/// Haut-parleur posé au sol. Renvoie la hauteur de la source de lumière.
fn speaker(pen: &Pen, near: f32, c: Light, z: f32, sound: &Sound) -> f32 {
    // Tranche : la moitié avant du cylindre, plus sombre vers le bas.
    let mut m = Mesh::default();
    const SEG: u32 = 72;
    for i in 0..=SEG {
        let (sin, cos) = (PI * (1.0 - i as f32 / SEG as f32)).sin_cos();
        let metal = ramp(&METAL, (cos + 1.0) / 2.0);
        m.colored_vertex(pen.at(cos * R, sin * R * FLAT), solid(dim(metal, 0.9), pen.alpha));
        m.colored_vertex(pen.at(cos * R, sin * R * FLAT + H), solid(dim(metal, 0.3), pen.alpha));
        if i > 0 {
            strip(&mut m, i * 2 - 2);
        }
    }
    pen.p.add(m);

    // Couronne du dessus, son bord éclairé et ses vis.
    pen.rings(&[(0.0, R), (1.0, R - 31.0)], FLAT, |_, x| ramp(&TOP, (x + 1.0) / 2.0));
    pen.rim(0.0, R, 3.5, solid(blend(c, WHITE, 0.45), (0.5 + 0.3 * z) * pen.alpha));
    for i in 0..8 {
        let (sin, cos) = ((i as f32 + 0.5) / 8.0 * TAU).sin_cos();
        let at = pen.at(cos * (R - 15.0), sin * (R - 15.0) * FLAT);
        pen.p.add(Shape::ellipse_filled(at, vec2(4.5, 2.0) * pen.s, solid([7.0, 8.0, 12.0], pen.alpha)));
    }

    membrane(pen, c, z);
    let eye = dome(pen, c, z);
    sound_line(pen, near, c, sound);
    eye
}

/// Hauteur du cône à la distance `u` du centre (1 : le bord). Creux au
/// repos, il monte avec les basses, et plus encore vers le centre.
fn cone_y(u: f32, z: f32) -> f32 {
    2.0 + 34.0 * (1.0 - u) - z * 66.0 * (1.0 - u).powf(0.75)
}

/// Suspension en caoutchouc, puis cône.
fn membrane(pen: &Pen, c: Light, z: f32) {
    const CONE: usize = 26;
    let mut surface = vec![(2.0, R - 31.0)];
    for i in 0..9 {
        let q = i as f32 / 8.0;
        surface.push((2.0 - (q * PI).sin() * (6.0 + 7.0 * z), 247.0 - q * 30.0));
    }
    let rubber = surface.len();
    surface.extend((0..CONE).map(|i| 1.0 - i as f32 / CONE as f32).map(|u| (cone_y(u, z), 216.0 * u)));
    pen.rings(&surface, FLAT, |n, x| {
        if n == 0 {
            return [3.0, 4.0, 7.0];
        }
        if n < rubber {
            let b = ((n - 1) as f32 / 8.0 * PI).sin();
            return [14.0 + 34.0 * b, 16.0 + 37.0 * b, 22.0 + 46.0 * b];
        }
        let u = 1.0 - (n - rubber) as f32 / CONE as f32;
        let v = 15.0 + u * 20.0 + (n % 2) as f32 * 6.0;
        // Deux reflets, à gauche et à droite du cône.
        let shine = 0.8 + 0.75 * (-((x.abs() - 0.56) / 0.2).powi(2)).exp() - 0.35 * x.abs().powi(6);
        dim(blend([v, v + 3.0, v + 10.0], c, 0.06 + (1.0 - u) * (0.16 + 0.26 * z.max(0.0))), shine)
    });
    for u in [0.97, 0.8, 0.64] {
        let color = solid([190.0, 210.0, 240.0], (0.13 + 0.14 * z) * pen.alpha);
        pen.rim(cone_y(u, z), 216.0 * u, 1.6, color);
    }
}

/// Dôme central et son ombre. Renvoie la hauteur de la source de lumière.
fn dome(pen: &Pen, c: Light, z: f32) -> f32 {
    let y = cone_y(0.3, z) - 2.0;
    let shadow = solid([0.0; 3], 0.5 * pen.alpha);
    pen.p.add(Shape::ellipse_filled(pen.at(0.0, y + 8.0), vec2(90.0, 90.0 * FLAT) * pen.s, shadow));
    let rings: Vec<(f32, f32)> = (0..14)
        .map(|i| i as f32 / 13.0 * PI / 2.0)
        .map(|a| (y - 30.0 * a.sin(), 76.0 * (a * 0.86).cos()))
        .collect();
    pen.rings(&rings, FLAT + 0.03, |n, x| {
        let q = n as f32 / 13.0;
        let v = 24.0 + q * 52.0;
        dim(blend([v, v + 3.0, v + 10.0], c, q * 0.35), 1.0 - 0.3 * x * x)
    });
    y - 32.0
}

/// Ligne lumineuse sur la tranche : la forme du son, en direct.
fn sound_line(pen: &Pen, near: f32, c: Light, sound: &Sound) {
    let gain = sound.gain();
    let points: Vec<Pos2> = (0..LINE)
        .map(|i| {
            let (sin, cos) = (PI * (1.0 - (i as f32 + 0.5) / LINE as f32)).sin_cos();
            let live = (sound.line[i] * gain).clamp(-1.0, 1.0);
            let still = (i as f32 / 7.0).sin() * 0.07;
            let v = still + (live - still) * near;
            pen.at(cos * (R - 0.5), sin * R * FLAT + H * 0.45 - v * 30.0 * sin.max(0.0).powf(0.6))
        })
        .collect();
    for (w, a) in [(22.0, 0.12), (10.0, 0.26), (4.0, 0.95)] {
        pen.p.add(Shape::line(points.clone(), Stroke::new(w * pen.s, glowing(c, a * pen.alpha))));
    }
    if pen.s > 0.2 {
        let dot = glowing(blend(c, WHITE, 0.65), 0.95 * pen.alpha);
        for p in points.iter().step_by(2) {
            pen.p.circle_filled(*p, 3.0 * pen.s, dot);
        }
    }
}

/// Même adresse que la vue normale : la pochette n'est téléchargée qu'une fois.
fn cover_url(t: &Track) -> Option<String> {
    t.thumbnail.as_deref().map(|u| resize_google_thumb(u, 544))
}

/// Texture de la pochette et zone carrée à montrer ; la miniature de la file
/// en attendant la grande image.
fn cover(ctx: &egui::Context, t: &Track) -> Option<(TextureId, Rect)> {
    let load = |url: String| match egui::Image::new(url).load_for_size(ctx, Vec2::splat(ART)) {
        Ok(egui::load::TexturePoll::Ready { texture }) => Some((texture.id, square_crop(texture.size))),
        _ => None,
    };
    load(cover_url(t)?).or_else(|| load(t.thumbnail.clone()?))
}

// ---------------------------------------------------------------------------
// Couleurs

fn light(c: Color32) -> Light {
    [c.r(), c.g(), c.b()].map(f32::from)
}

/// Rend vive une teinte de fond, assombrie pour le texte.
fn vivid(c: Color32) -> Light {
    let c = light(c);
    let max = c.iter().fold(1.0_f32, |m, v| m.max(*v));
    let min = c.iter().fold(255.0_f32, |m, v| m.min(*v));
    // Très peu de gris : la lumière garde une vraie couleur.
    let grey = (min - max * 0.12).max(0.0);
    c.map(|v| ((v - grey) / (max - grey) * 250.0).max(0.0))
}

fn blend(a: Light, b: Light, t: f32) -> Light {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn dim(c: Light, k: f32) -> Light {
    c.map(|v| v * k)
}

/// Lumière qui s'ajoute à ce qui est dessous.
fn glowing(c: Light, a: f32) -> Color32 {
    let [r, g, b] = c.map(|v| (v * a.clamp(0.0, 1.0)).round() as u8);
    Color32::from_rgb_additive(r, g, b)
}

fn solid(c: Light, a: f32) -> Color32 {
    let [r, g, b] = c.map(|v| v.round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// Couleur à la position `t` d'un dégradé.
fn ramp(stops: &[(f32, Light)], t: f32) -> Light {
    let next = stops.iter().position(|s| s.0 >= t).unwrap_or(stops.len() - 1).max(1);
    let ((t0, a), (t1, b)) = (stops[next - 1], stops[next]);
    blend(a, b, ((t - t0) / (t1 - t0)).clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------
// Formes

/// Relie deux paires de sommets qui se suivent, à partir du numéro `v`.
fn strip(m: &mut Mesh, v: u32) {
    m.add_triangle(v, v + 1, v + 2);
    m.add_triangle(v + 2, v + 1, v + 3);
}

/// Relie une grille de sommets, rangée par rangée.
fn sheet(m: &mut Mesh, cols: u32, rows: u32) {
    for j in 0..rows {
        for i in 0..cols {
            let (a, b) = (j * (cols + 1) + i, (j + 1) * (cols + 1) + i);
            m.add_triangle(a, a + 1, b);
            m.add_triangle(b, a + 1, b + 1);
        }
    }
}

/// Ligne presque horizontale dont la couleur change en chemin.
fn ribbon(m: &mut Mesh, points: impl Iterator<Item = (Pos2, Color32)>, width: f32) {
    let half = vec2(0.0, width / 2.0);
    let start = m.vertices.len() as u32;
    for (n, (p, color)) in (0u32..).zip(points) {
        m.colored_vertex(p - half, color);
        m.colored_vertex(p + half, color);
        if n > 0 {
            strip(m, start + n * 2 - 2);
        }
    }
}

/// Nombre fixe entre 0 et 1 tiré de `n` : un hasard toujours pareil.
fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5BD1_E995;
    x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    (x ^ (x >> 16)) as f32 / u32::MAX as f32
}

/// Relief doux et irrégulier, entre 0 et 1.
fn noise(x: f32, y: f32) -> f32 {
    let (x, y) = (x + 1000.0, y + 10_000.0);
    let (ix, iy) = (x.floor(), y.floor());
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (smooth(x - ix), smooth(y - iy));
    let at = |dx: u32, dy: u32| hash((ix as u32 + dx).wrapping_mul(7919).wrapping_add(iy as u32 + dy));
    egui::lerp(egui::lerp(at(0, 0)..=at(1, 0), fx)..=egui::lerp(at(0, 1)..=at(1, 1), fx), fy)
}

/// Relie deux cercles de `seg` sommets, commençant aux numéros `a` et `b`.
fn bridge(m: &mut Mesh, a: u32, b: u32, seg: u32) {
    for i in 0..seg {
        let j = (i + 1) % seg;
        m.add_triangle(a + i, b + i, a + j);
        m.add_triangle(a + j, b + i, b + j);
    }
}

/// Dessine autour d'un point de la scène, à l'échelle.
#[derive(Clone, Copy)]
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    alpha: f32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.s
    }

    /// Halo elliptique, doux jusqu'au bord.
    fn glow(&self, x: f32, y: f32, r: Vec2, c: Light, a: f32) {
        const SEG: u32 = 40;
        const STEPS: [(f32, f32); 6] =
            [(0.12, 0.8), (0.28, 0.52), (0.45, 0.3), (0.65, 0.13), (0.83, 0.04), (1.0, 0.0)];
        let mut m = Mesh::default();
        m.colored_vertex(self.at(x, y), glowing(c, a * self.alpha));
        for (n, (t, k)) in (0u32..).zip(STEPS) {
            let color = glowing(c, a * k * self.alpha);
            for i in 0..SEG {
                let (sin, cos) = (i as f32 / SEG as f32 * TAU).sin_cos();
                m.colored_vertex(self.at(x + cos * r.x * t, y + sin * r.y * t), color);
            }
            if n > 0 {
                bridge(&mut m, 1 + (n - 1) * SEG, 1 + n * SEG, SEG);
            }
        }
        for i in 0..SEG {
            m.add_triangle(0, 1 + i, 1 + (i + 1) % SEG);
        }
        self.p.add(m);
    }

    /// Relie des ellipses `(hauteur, rayon)` de l'extérieur vers l'intérieur.
    /// `color` reçoit le numéro de l'ellipse et le côté (-1 à gauche, 1 à droite).
    fn rings(&self, rings: &[(f32, f32)], flat: f32, color: impl Fn(usize, f32) -> Light) {
        const SEG: u32 = 72;
        let mut m = Mesh::default();
        let mut start = 0;
        for (n, (y, r)) in rings.iter().enumerate() {
            start = m.vertices.len() as u32;
            for i in 0..SEG {
                let (sin, cos) = (i as f32 / SEG as f32 * TAU).sin_cos();
                m.colored_vertex(self.at(cos * r, y + sin * r * flat), solid(color(n, cos), self.alpha));
            }
            if n > 0 {
                bridge(&mut m, start - SEG, start, SEG);
            }
        }
        // La dernière ellipse est remplie.
        for i in 1..SEG - 1 {
            m.add_triangle(start, start + i, start + i + 1);
        }
        self.p.add(m);
    }

    /// Cercle posé au sol.
    fn ellipse(&self, y: f32, r: f32, w: f32, color: Color32) {
        self.oval(y, r, r * FLOOR, w, color);
    }

    /// Cercle sur le haut-parleur.
    fn rim(&self, y: f32, r: f32, w: f32, color: Color32) {
        self.oval(y, r, r * FLAT, w, color);
    }

    fn oval(&self, y: f32, rx: f32, ry: f32, w: f32, color: Color32) {
        let points = (0..96).map(|i| {
            let (sin, cos) = (i as f32 / 96.0 * TAU).sin_cos();
            self.at(cos * rx, y + sin * ry)
        });
        self.p.add(Shape::closed_line(points.collect(), Stroke::new((w * self.s).max(0.6), color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vivid_brightens_a_dark_tint() {
        let c = vivid(Color32::from_rgb(40, 20, 60));
        assert!((c[2] - 250.0).abs() < 0.1, "la couleur dominante est au maximum");
        assert!(c[1] < c[0] && c[0] < c[2], "la teinte reste la même");
        assert!(vivid(Color32::BLACK).iter().all(|v| v.is_finite()));
    }

    #[test]
    fn noise_stays_between_zero_and_one() {
        for i in 0..500 {
            let v = noise(i as f32 * 0.37 - 60.0, i as f32 * -1.7);
            assert!((0.0..=1.0).contains(&v), "{v}");
        }
    }

    #[test]
    fn bursts_are_short_and_rare() {
        let on = (0..10_000).filter(|i| burst(*i as f32 * 0.01).is_some()).count();
        assert!((400..1000).contains(&on), "{on} centièmes de seconde sur 100 s");
    }

    #[test]
    fn cover_turns_and_stays_in_place() {
        let shape = |a: f32| Relief { px: None, t: 0.0, turn: a.sin_cos(), depth: 1.0, bulk: 1.0 };
        let width = |a: f32| (shape(a).at(vec2(1.0, 0.0)) - shape(a).at(vec2(-1.0, 0.0))).x;
        assert!(width(0.6) < width(0.0) * 0.9, "de biais, elle paraît plus étroite");
        assert!(shape(0.6).at(Vec2::ZERO).x.abs() < 10.0);
    }

    #[test]
    fn ramp_covers_both_ends() {
        assert_eq!(ramp(&TOP, 0.0), TOP[0].1);
        assert_eq!(ramp(&TOP, 1.0), TOP[4].1);
    }
}
