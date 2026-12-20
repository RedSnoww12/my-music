//! Danse classique et danses de cour.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, s, up, wrap};
use crate::ui::avatar::space::{ease, lerp};
use std::f32::consts::PI;

pub const STEPS: &[Step] =
    &[REVERENCE, MENUET, VALSE, BALLET, BATTEMENT, PIROUETTE, JETE, TOURNEJETE, ARABESQUE];

pub const REVERENCE: Step = Step::new("Révérence", 12, 0, reverence);
pub const MENUET: Step = Step::new("Menuet", 12, 1, menuet);
pub const VALSE: Step = Step::new("Valse", 12, 3, valse);
pub const BALLET: Step = Step::new("Bras de ballet", 6, 1, ballet);
pub const BATTEMENT: Step = Step::new("Grands battements", 6, 2, battement);
pub const PIROUETTE: Step = Step::new("Pirouette", 12, 2, pirouette);
pub const JETE: Step = Step::new("Grand jeté", 12, 3, jete);
pub const TOURNEJETE: Step = Step::new("Tours chaînés", 12, 3, tournejete);
pub const ARABESQUE: Step = Step::new("Arabesque", 12, 1, arabesque);

fn reverence(b: f32) -> Pose {
    let k = ease(wrap(b, 12.0) / 3.0) * (1.0 - ease((wrap(b, 12.0) - 7.0) / 4.0));
    Pose {
        y: 0.04 + 0.34 * k,
        bz: -0.5 * k,
        bp: 0.6 * k,
        cp: 0.45 * k,
        np: 0.35 * k,
        lx: lerp(0.3, 0.85, k),
        ly: lerp(-0.6, -0.1, k),
        lz: 0.1,
        rx: lerp(0.3, -0.1, k),
        ry: lerp(-0.6, -0.05, k),
        rz: lerp(0.2, 0.6, k),
        lh: 0.9,
        rh: 0.9,
        ..REST
    }
}

fn menuet(b: f32) -> Pose {
    Pose {
        y: 0.06 + 0.05 * s(b * 2.0 / 3.0),
        ay: 0.08 * up(s(b / 1.5)),
        by: 0.08 * up(-s(b / 1.5)),
        az: 0.18 * up(s(b / 3.0)),
        ap: 0.4 * up(s(b / 3.0)),
        bz: 0.18 * up(-s(b / 3.0)),
        bp: 0.4 * up(-s(b / 3.0)),
        lx: 0.5,
        ly: -0.15,
        lz: 0.35,
        rx: 0.45,
        ry: 0.4 + 0.1 * s(b / 3.0),
        rz: 0.4,
        nr: 0.1 * s(b / 3.0),
        gy: 0.6 * s(b / 12.0),
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}

fn valse(b: f32) -> Pose {
    Pose {
        gy: b * PI / 3.0,
        gx: 0.28 * s(b / 6.0),
        gz: 0.2 * c(b / 6.0),
        y: 0.06 - 0.05 * s(b * 2.0 / 3.0),
        j: 0.03 + 0.03 * s(b * 2.0 / 3.0),
        ap: 0.35 + 0.3 * s(b * 2.0 / 3.0),
        bp: 0.35 + 0.3 * s(b * 2.0 / 3.0),
        ay: 0.1 * up(s(b * 2.0 / 3.0)),
        by: 0.1 * up(-s(b * 2.0 / 3.0)),
        lx: 0.82,
        ly: 0.1,
        lz: 0.25,
        rx: 0.1,
        ry: -0.05,
        rz: 0.62,
        cr: 0.1 * s(b / 3.0),
        nr: -0.1 * s(b / 3.0),
        ..REST
    }
}

fn ballet(b: f32) -> Pose {
    let t = s(b / 6.0);
    let u = 0.5 + 0.5 * t;
    Pose {
        ap: 0.8 * u,
        bp: 0.8 * u,
        j: 0.06 * u,
        y: 0.14 * (1.0 - u),
        at: 0.9,
        bt: 0.9,
        ax: -0.05,
        bx: -0.05,
        np: -0.2 * u,
        cr: 0.08 * s(b / 3.0),
        ..arms(lerp(0.12, 0.2, u) + 0.45 * s(u), lerp(-0.8, 0.9, u), 0.3)
    }
}

fn battement(b: f32) -> Pose {
    let k = up((2.0 * PI * b / 6.0).sin());
    let g = up(-(2.0 * PI * b / 6.0).sin());
    Pose {
        az: 0.8 * k,
        ay: 0.95 * k,
        ap: 0.7 * k,
        bz: 0.8 * g,
        by: 0.95 * g,
        bp: 0.7 * g,
        y: 0.02,
        np: -0.06,
        at: 0.6,
        bt: 0.6,
        lh: 0.8,
        rh: 0.8,
        ..arms(0.82, 0.15, 0.15)
    }
}

fn pirouette(b: f32) -> Pose {
    let m = wrap(b, 12.0);
    let k = ease((m - 3.0) / 1.2) * (1.0 - ease((m - 10.0) / 1.4));
    Pose {
        gy: 4.0 * PI * ((b / 12.0).floor() + ease((m - 3.6) / 6.0)),
        y: lerp(0.2, 0.0, k),
        j: 0.05 * k,
        ap: 0.8 * k,
        ay: 0.0,
        bx: -0.02 * k,
        by: 0.42 * k,
        bz: 0.12 * k,
        bt: 0.25 + 1.0 * k,
        at: 0.7,
        lx: lerp(0.8, -0.05, k),
        ly: lerp(0.1, -0.05, k),
        lz: lerp(0.2, 0.68, k),
        rx: lerp(0.5, -0.05, k),
        ry: lerp(0.2, -0.05, k),
        rz: lerp(0.5, 0.68, k),
        ..REST
    }
}

fn jete(b: f32) -> Pose {
    let m = wrap(b, 6.0);
    let k = ease((m - 2.0) * 1.4) * (1.0 - ease((m - 3.4) * 1.6));
    let w = if (b / 6.0).floor() % 2.0 != 0.0 { -1.0 } else { 1.0 };
    Pose {
        gy: 1.25 * w,
        gx: w * lerp(-0.34, 0.34, ease((m - 1.2) / 3.0)),
        j: 0.42 * k,
        y: lerp(0.2 * h(m / 1.5), 0.0, k),
        az: 0.85 * k,
        ay: 0.55 * k,
        ap: 0.7 * k,
        bz: -0.85 * k,
        by: 0.5 * k,
        bp: 0.9 * k,
        lx: lerp(0.35, 0.2, k),
        ly: lerp(-0.4, 0.75, k),
        lz: 0.4,
        rx: 0.8,
        ry: lerp(-0.3, 0.2, k),
        rz: -0.1,
        np: -0.15 * k,
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}

fn tournejete(b: f32) -> Pose {
    Pose {
        gy: b * PI * 2.0 / 3.0,
        gx: 0.36 * s(b / 6.0),
        ap: 0.8,
        bp: 0.8,
        y: 0.02,
        j: 0.02,
        lh: 0.7,
        rh: 0.7,
        ..arms(
            lerp(0.75, 0.05, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
            0.02,
            lerp(0.2, 0.62, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
        )
    }
}

fn arabesque(b: f32) -> Pose {
    let k = ease(0.5 + 0.75 * s(b / 6.0));
    Pose {
        gy: 1.05,
        cp: 0.42 * k,
        hp: 0.35 * k,
        bz: -1.02 * k,
        by: 0.78 * k,
        bp: 1.1 * k,
        ap: 0.35 * k,
        y: 0.03,
        lx: 0.35 + 0.2 * k,
        ly: lerp(-0.5, 0.45, k),
        lz: lerp(0.3, 0.75, k),
        rx: lerp(0.3, 0.75, k),
        ry: lerp(-0.5, 0.15, k),
        rz: lerp(0.3, -0.2, k),
        np: -0.4 * k,
        ..REST
    }
}
