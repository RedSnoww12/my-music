//! Tout en douceur.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, s, up};
use crate::ui::avatar::space::lerp;
use std::f32::consts::PI;

pub const STEPS: &[Step] = &[RESPIRE, BALANCIER, PLUMES, CONTEMPORAIN, SPIRALE, TAICHI, SLOW, FLOTTE];

pub const RESPIRE: Step = Step::new("Respiration", 8, 0, respire);
pub const BALANCIER: Step = Step::new("Balancier", 8, 2, balancier);
pub const PLUMES: Step = Step::new("Plumes", 8, 1, plumes);
pub const CONTEMPORAIN: Step = Step::new("Contemporain", 8, 2, contemporain);
pub const SPIRALE: Step = Step::new("Spirale", 16, 2, spirale);
pub const TAICHI: Step = Step::new("Tai-chi", 8, 1, taichi);
pub const SLOW: Step = Step::new("Slow", 8, 1, slow);
pub const FLOTTE: Step = Step::new("Bras au vent", 8, 2, flotte);

fn respire(b: f32) -> Pose {
    Pose {
        y: 0.1 * (0.5 + 0.5 * c(b / 4.0)),
        cp: -0.1 * (0.5 - 0.5 * c(b / 4.0)),
        np: -0.2 * (0.5 - 0.5 * c(b / 4.0)),
        ap: 0.4 * (0.5 - 0.5 * c(b / 4.0)),
        bp: 0.4 * (0.5 - 0.5 * c(b / 4.0)),
        lh: 0.9,
        rh: 0.9,
        ..arms(lerp(0.2, 0.45, 0.5 - 0.5 * c(b / 4.0)), lerp(-0.75, 0.8, 0.5 - 0.5 * c(b / 4.0)), 0.25)
    }
}

fn balancier(b: f32) -> Pose {
    Pose {
        x: 0.2 * s(b / 2.0),
        cr: 0.2 * s(b / 2.0),
        lx: 0.35 + 0.35 * s(b / 2.0),
        ly: -0.5 + 0.3 * (s(b / 2.0)).abs(),
        lz: 0.2,
        rx: 0.35 - 0.35 * s(b / 2.0),
        ry: -0.5 + 0.3 * (s(b / 2.0)).abs(),
        rz: 0.2,
        nr: 0.2 * s(b / 2.0 - 0.3),
        y: 0.12 - 0.05 * (s(b / 2.0)).abs(),
        ax: 0.15,
        bx: 0.15,
        ap: 0.4 * up(s(b / 2.0)),
        bp: 0.4 * up(-s(b / 2.0)),
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}

fn plumes(b: f32) -> Pose {
    Pose {
        lx: 0.6,
        ly: 0.3 * s(b / 2.0),
        lz: 0.3 + 0.15 * c(b / 2.0),
        rx: 0.6,
        ry: 0.3 * s(b / 2.0 - 0.5),
        rz: 0.3 + 0.15 * c(b / 2.0 - 0.5),
        lh: 0.5 + 0.5 * c(b / 2.0),
        rh: 0.5 + 0.5 * c(b / 2.0 - 0.5),
        x: 0.12 * s(b / 4.0),
        cr: 0.1 * s(b / 4.0),
        y: 0.08 + 0.04 * c(b / 2.0),
        nr: 0.12 * s(b / 4.0 - 0.3),
        ..REST
    }
}

fn contemporain(b: f32) -> Pose {
    Pose {
        x: 0.16 * s(b / 4.0),
        cr: 0.3 * s(b / 4.0),
        cp: 0.2 * c(b / 4.0),
        cy: 0.35 * s(b / 4.0 + 0.4),
        y: 0.16 + 0.12 * c(b / 4.0),
        lx: 0.7,
        ly: 0.55 * s(b / 4.0),
        lz: 0.35 * c(b / 4.0),
        rx: 0.7,
        ry: -0.55 * s(b / 4.0 - 0.4),
        rz: 0.35 * c(b / 4.0 + 0.5),
        nr: 0.25 * s(b / 4.0 - 0.3),
        by: 0.2 * up(s(b / 4.0)),
        bx: 0.35 * up(s(b / 4.0)),
        gy: 0.6 * s(b / 8.0),
        ..REST
    }
}

fn spirale(b: f32) -> Pose {
    Pose {
        gy: b * PI / 8.0,
        cy: 0.4 * s(b / 4.0),
        cr: 0.2 * s(b / 4.0),
        lx: 0.75,
        ly: 0.3 * s(b / 4.0),
        lz: 0.3,
        rx: 0.2,
        ry: 0.7 + 0.2 * s(b / 4.0),
        rz: 0.3,
        y: 0.12 + 0.08 * c(b / 4.0),
        ay: 0.07 * up(s(b)),
        by: 0.07 * up(-s(b)),
        np: -0.12,
        lh: 0.9,
        rh: 0.9,
        ..REST
    }
}

fn taichi(b: f32) -> Pose {
    Pose {
        y: 0.22 + 0.06 * c(b / 4.0),
        x: 0.2 * s(b / 4.0),
        ax: 0.25,
        bx: 0.25,
        lx: 0.1 + 0.3 * c(b / 4.0),
        ly: -0.15 + 0.2 * s(b / 4.0),
        lz: 0.7,
        rx: 0.1 - 0.3 * c(b / 4.0),
        ry: -0.15 - 0.2 * s(b / 4.0),
        rz: 0.7,
        cy: 0.4 * s(b / 4.0),
        ny: 0.2 * s(b / 4.0),
        ..REST
    }
}

fn slow(b: f32) -> Pose {
    Pose {
        x: 0.12 * s(b / 2.0),
        cr: -0.1 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        nr: 0.14 * s(b / 2.0),
        y: 0.06 + 0.02 * c(b),
        ay: 0.05 * up(s(b / 2.0)),
        by: 0.05 * up(-s(b / 2.0)),
        gy: 0.3 * s(b / 8.0),
        ..arms(-0.1, -0.1, 0.55)
    }
}

fn flotte(b: f32) -> Pose {
    Pose {
        lx: 0.32 - 0.22 * s(b / 2.0),
        ly: 0.82,
        lz: 0.12,
        rx: 0.32 + 0.22 * s(b / 2.0),
        ry: 0.82,
        rz: 0.12,
        cr: 0.16 * s(b / 2.0),
        x: 0.08 * s(b / 2.0),
        nr: 0.18 * s(b / 2.0 - 0.2),
        y: 0.06 + 0.04 * h(b / 2.0),
        hr: 0.08 * s(b / 2.0),
        ..REST
    }
}
