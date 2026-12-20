//! Électro : house, shuffle, jumpstyle.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, keys, q, s, spin, up, wrap};
use crate::ui::avatar::space::lerp;

pub const STEPS: &[Step] =
    &[LIQUIDE, DROP, SHUFFLE, SHAPES, ETOILE, TSTEP, RAVE, TECKTONIK, JUMPSTYLE, POMPE, HARDSTYLE, HAKKEN];

pub const LIQUIDE: Step = Step::new("Mains liquides", 8, 1, liquide);
pub const DROP: Step = Step::new("Attente du drop", 8, 1, drop);
pub const SHUFFLE: Step = Step::new("Shuffle", 8, 3, shuffle);
pub const SHAPES: Step = Step::new("Cutting shapes", 8, 3, shapes);
pub const ETOILE: Step = Step::new("Sauts en étoile", 8, 3, etoile);
pub const TSTEP: Step = Step::new("T-step", 8, 3, tstep);
pub const RAVE: Step = Step::new("Poing levé", 8, 3, rave);
pub const TECKTONIK: Step = Step::new("Tecktonik", 8, 2, tecktonik);
pub const JUMPSTYLE: Step = Step::new("Jumpstyle", 8, 3, jumpstyle);
pub const POMPE: Step = Step::new("Pompe à deux bras", 8, 1, pompe);
pub const HARDSTYLE: Step = Step::new("Coups de talon", 8, 3, hardstyle);
pub const HAKKEN: Step = Step::new("Hakken", 8, 3, hakken);

fn liquide(b: f32) -> Pose {
    Pose {
        lx: 0.15 + 0.35 * c(b / 2.0),
        ly: 0.1 + 0.4 * s(b / 2.0),
        lz: 0.6,
        rx: 0.15 + 0.35 * c(b / 2.0 + 0.8),
        ry: 0.1 - 0.4 * s(b / 2.0 + 0.8),
        rz: 0.6,
        lh: 0.5 + 0.5 * s(b),
        rh: 0.5 - 0.5 * s(b),
        cr: 0.14 * s(b / 2.0),
        cy: 0.22 * s(b / 2.0),
        y: 0.1 + 0.05 * h(b),
        x: 0.12 * s(b / 2.0),
        nr: -0.1 * s(b / 2.0),
        ..REST
    }
}

fn drop(b: f32) -> Pose {
    let u = wrap(b / 8.0, 1.0);
    Pose {
        y: 0.06 + 0.3 * u,
        cp: 0.3 * u,
        hr: 0.05 * s(2.0 * b),
        np: 0.25 * u,
        nr: 0.06 * s(4.0 * b) * u,
        ax: 0.2 * u,
        bx: 0.2 * u,
        lh: 0.0,
        rh: 0.0,
        ..arms(0.35, lerp(-0.5, -0.1, u) + 0.1 * s(4.0 * b) * u, 0.5)
    }
}

fn shuffle(b: f32) -> Pose {
    Pose {
        y: 0.12 + 0.08 * h(b),
        j: 0.04 * h(b + 0.5),
        az: 0.34 * s(b),
        bz: -0.34 * s(b),
        ay: 0.26 * up(c(b)),
        by: 0.26 * up(-c(b)),
        ap: 0.5 * up(-s(b)),
        bp: 0.5 * up(s(b)),
        lx: 0.3,
        ly: -0.4 - 0.3 * s(b),
        lz: 0.35 - 0.45 * s(b),
        rx: 0.3,
        ry: -0.4 + 0.3 * s(b),
        rz: 0.35 + 0.45 * s(b),
        cp: 0.14,
        gy: 0.5 * s(b / 8.0),
        ..REST
    }
}

fn shapes(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.06 * h(b),
        at: 0.2 + 0.8 * q(b),
        bt: 0.2 - 0.8 * q(b),
        ax: 0.16 * up(q(b)),
        bx: 0.16 * up(-q(b)),
        ay: 0.22 * up(s(b)),
        by: 0.22 * up(-s(b)),
        az: 0.2 * up(s(b)),
        bz: 0.2 * up(-s(b)),
        hy: 0.3 * q(b),
        cy: -0.3 * q(b),
        gx: 0.15 * s(b / 4.0),
        ..arms(0.5, -0.35, 0.2)
    }
}

fn etoile(b: f32) -> Pose {
    Pose {
        j: 0.26 * (1.0 - h(b)),
        ax: 0.42 * (1.0 - h(b)),
        bx: 0.42 * (1.0 - h(b)),
        y: 0.02 + 0.16 * h(b),
        lh: 1.0 - h(b),
        rh: 1.0 - h(b),
        ..arms(lerp(0.2, 0.75, 1.0 - h(b)), lerp(-0.6, 0.62, 1.0 - h(b)), 0.12)
    }
}

fn tstep(b: f32) -> Pose {
    Pose {
        gx: 0.3 * s(b / 8.0),
        y: 0.1,
        at: 0.25 + 0.75 * q(b),
        ap: 0.15,
        bx: 0.16,
        by: 0.42 * up(q(b)),
        bz: 0.1,
        cr: -0.12,
        hr: 0.1 * q(b),
        lx: 0.6,
        ly: 0.1 * s(b),
        lz: 0.2,
        rx: 0.55,
        ry: 0.35 * q(b),
        rz: 0.2,
        ..REST
    }
}

fn rave(b: f32) -> Pose {
    Pose {
        j: 0.1 * (1.0 - h(b)),
        y: 0.05 + 0.1 * h(b),
        rx: 0.28,
        ry: 0.55 + 0.42 * (1.0 - h(b)),
        rz: 0.2,
        lx: 0.35,
        ly: -0.45,
        lz: 0.4,
        np: 0.25 * h(b) - 0.1,
        cp: 0.12 * h(b),
        cr: -0.1,
        hr: 0.1 * s(b / 2.0),
        ..REST
    }
}

fn tecktonik(b: f32) -> Pose {
    Pose {
        x: 0.1 * s(b / 2.0),
        y: 0.1 + 0.06 * h(b),
        lx: 0.35 * c(b * 1.5),
        ly: 0.45 + 0.4 * s(b * 1.5),
        lz: 0.35,
        rx: 0.35 * c(b * 1.5 + 1.0),
        ry: 0.45 + 0.4 * s(b * 1.5 + 1.0),
        rz: 0.35,
        cy: 0.35 * s(b / 2.0),
        hr: 0.14 * s(b),
        nr: 0.14 * s(b),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        ..REST
    }
}

fn jumpstyle(b: f32) -> Pose {
    Pose {
        j: 0.16 * (1.0 - h(b)),
        y: 0.06 + 0.06 * h(b),
        az: keys(b, &[0.55, 0.0, -0.35, 0.0], 2.2),
        ay: keys(b, &[0.28, 0.0, 0.2, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.55, 0.0, -0.35], 2.2),
        by: keys(b, &[0.0, 0.28, 0.0, 0.2], 2.2),
        cp: -0.06,
        gy: spin(b, 16.0, 2.0),
        ..arms(0.35, -0.5 + 0.2 * h(b), 0.2)
    }
}

fn pompe(b: f32) -> Pose {
    Pose {
        y: 0.05 + 0.16 * h(b),
        j: 0.05 * (1.0 - h(b)),
        np: 0.16 * h(b) - 0.15,
        ax: 0.12,
        bx: 0.12,
        cp: 0.1 * h(b),
        lh: 1.0,
        rh: 1.0,
        ..arms(0.3, lerp(0.3, 0.88, 1.0 - h(b)), 0.25)
    }
}

fn hardstyle(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.05 * h(b),
        j: 0.06 * (1.0 - h(b)),
        az: 0.42 * up(keys(b, &[1.0, 0.0, 1.0, 0.0], 2.2)),
        ap: -0.5 * up(keys(b, &[1.0, 0.0, 1.0, 0.0], 2.2)),
        bz: keys(b, &[0.0, 0.42, 0.0, -0.4], 2.2),
        by: keys(b, &[0.0, 0.05, 0.0, 0.3], 2.2),
        bp: keys(b, &[0.0, -0.5, 0.0, 0.5], 2.2),
        hy: 0.2 * q(b),
        lx: 0.3,
        ly: -0.4 + 0.25 * q(b),
        lz: 0.4,
        rx: 0.3,
        ry: -0.4 - 0.25 * q(b),
        rz: 0.4,
        gx: 0.14 * s(b / 4.0),
        ..REST
    }
}

fn hakken(b: f32) -> Pose {
    Pose {
        y: 0.16 + 0.05 * h(b),
        j: 0.05 * (1.0 - h(b)),
        az: 0.3 * up(q(b)),
        ay: 0.12 * up(q(b)),
        ax: 0.1 * q(b),
        bz: 0.3 * up(-q(b)),
        by: 0.12 * up(-q(b)),
        bx: -0.1 * q(b),
        cy: 0.4 * q(b),
        cp: 0.14,
        lx: 0.2,
        ly: -0.45 + 0.2 * q(b),
        lz: 0.45,
        rx: 0.2,
        ry: -0.45 - 0.2 * q(b),
        rz: 0.45,
        ..REST
    }
}
