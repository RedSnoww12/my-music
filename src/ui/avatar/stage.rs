//! La scène autour des danseurs : le podium, les ondes au sol, les projecteurs
//! et les ombres, dessinés en perspective avec la même caméra.

use super::render::Camera;
use super::space::{V3, v};
use egui::epaint::Mesh;
use egui::{Color32, Rect, vec2};
use std::f32::consts::{PI, TAU};

const SEG: u32 = 80;

/// Ce qui bouge dans la scène.
#[derive(Clone, Copy)]
pub struct Lights {
    /// Couleur du titre.
    pub color: Color32,
    /// Battements écoulés.
    pub beat: f32,
    /// Élan du battement, de 0 à 1.
    pub hop: f32,
    /// 0 en pause, 1 en pleine danse.
    pub amount: f32,
    /// Coup de projecteur sur une pose, de 0 à 1.
    pub spot: f32,
    /// Élargissement du podium : 1 pour un danseur, 1,75 pour trois.
    pub wide: f32,
}

/// Couleur posée par-dessus le fond.
fn veil(c: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Lumière ajoutée au fond, sans le cacher.
fn glow(c: Color32, alpha: f32) -> Color32 {
    let ch = |v: u8| (f32::from(v) * alpha.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_premultiplied(ch(c.r()), ch(c.g()), ch(c.b()), 0)
}

fn bright(c: Color32, k: f32) -> Color32 {
    let ch = |v: u8| (f32::from(v) * k).min(255.0) as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

/// Suite d'anneaux reliés, chacun avec sa couleur.
fn rings(mesh: &mut Mesh, n: u32, rows: u32, at: impl Fn(u32, f32) -> (egui::Pos2, Color32)) {
    let from = mesh.vertices.len() as u32;
    for i in 0..rows {
        for j in 0..n {
            let (p, c) = at(i, j as f32 / n as f32 * TAU);
            mesh.colored_vertex(p, c);
        }
    }
    for i in 0..rows - 1 {
        for j in 0..n {
            let (a, b) = (from + i * n + j, from + i * n + (j + 1) % n);
            mesh.add_triangle(a, a + n, b);
            mesh.add_triangle(b, a + n, b + n);
        }
    }
}

/// Bande au sol entre deux rayons, à la hauteur `y`, aux bords adoucis.
fn band(mesh: &mut Mesh, cam: &Camera, y: f32, (r0, r1): (f32, f32), color: Color32) {
    let soft = cam.soft / cam.scale;
    let radii = [(r0 - soft).max(0.0), r0, r1, r1 + soft * 2.0];
    rings(mesh, SEG, 4, |i, a| {
        let r = radii[i as usize];
        let c = if i == 1 || i == 2 || (i == 0 && r0 == 0.0) { color } else { Color32::TRANSPARENT };
        (cam.project(v(a.cos() * r, y, a.sin() * r)), c)
    });
}

/// Fond : une lueur de la couleur du titre, qui tombe vers le noir.
pub fn backdrop(rect: Rect, color: Color32) -> Mesh {
    let (mut mesh, edge) = (Mesh::default(), Color32::from_rgb(5, 4, 10));
    let center = rect.min + rect.size() * vec2(0.5, 0.42);
    rings(&mut mesh, 64, 9, |i, a| {
        let t = i as f32 / 8.0;
        // Le dernier anneau déborde du cadre : il couvre aussi les coins.
        let r = if i == 8 { 3.0 } else { t * 0.86 };
        let k = 0.36 * (1.0 - (t * 1.14).min(1.0)).powf(1.15);
        let mix = |a: u8, b: u8| (f32::from(b) + (f32::from(a) - f32::from(b)) * k) as u8;
        let c =
            Color32::from_rgb(mix(color.r(), edge.r()), mix(color.g(), edge.g()), mix(color.b(), edge.b()));
        (center + vec2(a.cos() * rect.width() * 0.9, a.sin() * rect.height() * 0.78) * r, c)
    });
    mesh
}

/// Projecteurs, ondes et podium : tout ce qui passe derrière les danseurs.
pub fn floor(cam: &Camera, l: Lights) -> Mesh {
    let mut mesh = Mesh::default();
    beams(&mut mesh, cam, l);
    for i in 0..4 {
        let f = (l.beat / 4.0 + i as f32 / 4.0).fract();
        let r = (1.12 + f * 1.6) * l.wide;
        let c = veil(l.color, (1.0 - f) * (0.12 + 0.5 * l.amount));
        band(&mut mesh, cam, -0.2, (r * 0.985, r), c);
    }
    // Côté du podium, avec un reflet face à la salle.
    let view = cam.view();
    rings(&mut mesh, SEG, 3, |i, a| {
        let (r, y) = [(1.1, -0.22), (1.07, -0.12), (1.02, -0.02)][i as usize];
        let n = view * v(a.cos(), 0.0, a.sin());
        let shine = (0.8 + 0.75 * (n.z * 0.95 - n.x * 0.35).max(0.0).powi(10)) * (0.7 + 0.2 * i as f32);
        let p = cam.project(v(a.cos() * r * l.wide, y, a.sin() * r * l.wide));
        (p, bright(Color32::from_rgb(34, 28, 48), shine))
    });
    band(&mut mesh, cam, -0.02, (0.0, 1.02 * l.wide), Color32::from_rgb(33, 28, 47));
    let lit = bright(l.color, 0.75 + 0.45 * l.hop);
    band(&mut mesh, cam, -0.03, (1.018 * l.wide, 1.038 * l.wide), lit);
    band(&mut mesh, cam, -0.005, (0.0, 0.95 * l.wide), Color32::from_rgb(58, 49, 80));
    let pool = 0.8 * (1.0 - 0.06 * l.hop) * l.wide;
    band(&mut mesh, cam, -0.002, (0.0, pool), veil(l.color, 0.27 + 0.33 * l.hop));
    mesh
}

/// Quatre faisceaux qui se balancent au-dessus de la scène.
fn beams(mesh: &mut Mesh, cam: &Camera, l: Lights) {
    for i in 0..4 {
        let k = i as f32 - 1.5;
        let angle = k * -0.16 + 0.16 * l.amount * (l.beat * PI / 4.0 + i as f32 * 1.4).sin();
        let top = v(k * 1.7, 4.3, -1.6);
        let foot = top + v(angle.sin(), -angle.cos(), 0.0) * 6.0;
        let (a, b) = (cam.project(top), cam.project(foot));
        let wide = (cam.project(foot + v(0.65, 0.0, 0.0)) - b).length();
        let side = (b - a).rot90().normalized() * wide;
        let light = 0.17 + 0.12 * l.hop + 0.24 * l.spot;
        let from = mesh.vertices.len() as u32;
        for (t, strength) in [(0.0, 1.0), (0.62, 0.85), (1.0, 0.0)] {
            for (x, edge) in [(-1.0, 0.0), (-0.93, 1.0), (0.0, 1.25), (0.93, 1.0), (1.0, 0.0)] {
                let p = a + (b - a) * t + side * (x * t);
                mesh.colored_vertex(p, glow(l.color, light * strength * edge));
            }
        }
        for row in 0..2 {
            for j in 0..4 {
                let n = from + row * 5 + j;
                mesh.add_triangle(n, n + 5, n + 1);
                mesh.add_triangle(n + 1, n + 5, n + 6);
            }
        }
    }
}

/// Ombre ronde au sol, de rayon `r`.
pub fn shadow(cam: &Camera, at: V3, r: f32, alpha: f32) -> Mesh {
    let mut mesh = Mesh::default();
    rings(&mut mesh, 28, 4, |i, a| {
        let (k, dark) = [(0.0, 1.0), (0.35, 0.8), (0.7, 0.28), (1.0, 0.0)][i as usize];
        let p = cam.project(v(at.x + a.cos() * r * k, 0.0, at.z + a.sin() * r * k));
        (p, Color32::from_black_alpha((alpha * dark * 255.0) as u8))
    });
    mesh
}
