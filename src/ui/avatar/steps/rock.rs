//! Rock et rock’n’roll.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, keys, q, s, spin, up};

pub const STEPS: &[Step] =
    &[GUITARE, HEADBANG, CORNES, POGO, BATTERIE, MOULIN, SOLO, PIEDSOL, HELICO, ROCKNROLL, JIVE, BOOGIE];

pub const GUITARE: Step = Step::new("Air guitar", 8, 3, guitare);
pub const HEADBANG: Step = Step::new("Headbang", 8, 3, headbang);
pub const CORNES: Step = Step::new("Cornes du diable", 8, 3, cornes);
pub const POGO: Step = Step::new("Pogo", 8, 3, pogo);
pub const BATTERIE: Step = Step::new("Air batterie", 8, 2, batterie);
pub const MOULIN: Step = Step::new("Moulinet de guitare", 8, 3, moulin);
pub const SOLO: Step = Step::new("Solo à genoux", 8, 2, solo);
pub const PIEDSOL: Step = Step::new("Coups de pied", 8, 3, piedsol).floor(0.9);
pub const HELICO: Step = Step::new("Cheveux en hélice", 8, 3, helico);
pub const ROCKNROLL: Step = Step::new("Rock’n’roll", 12, 3, rocknroll);
pub const JIVE: Step = Step::new("Jive", 8, 3, jive);
pub const BOOGIE: Step = Step::new("Boogie-woogie", 12, 3, boogie);

fn guitare(b: f32) -> Pose {
    Pose {
        lx: 0.78,
        ly: -0.02 + 0.08 * s(b / 2.0),
        lz: 0.4,
        rx: -0.12,
        ry: -0.62 + 0.2 * s(2.0 * b),
        rz: 0.42,
        cr: -0.14 + 0.06 * s(b / 2.0),
        cp: -0.12 + 0.2 * h(b),
        np: 0.35 * h(b) - 0.1,
        y: 0.16 + 0.07 * h(b),
        ax: 0.35,
        bx: 0.35,
        az: 0.15 * s(b / 4.0),
        cy: 0.25 * s(b / 4.0),
        by: 0.2 * up(s(b / 4.0)),
        ..REST
    }
}

fn headbang(b: f32) -> Pose {
    Pose {
        np: 0.75 * h(b) - 0.15,
        cp: 0.5 * h(b) - 0.02,
        y: 0.14 + 0.08 * h(b),
        z: -0.12 * h(b),
        ax: 0.3,
        bx: 0.3,
        az: 0.15,
        bz: -0.12,
        nr: 0.12 * s(b / 4.0),
        ..arms(0.35, -0.45, 0.4)
    }
}

fn cornes(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.1 * h(b),
        np: 0.4 * h(b) - 0.1,
        cp: 0.18 * h(b),
        ax: 0.25,
        bx: 0.25,
        hr: 0.08 * s(b),
        ..arms(0.34, 0.62 + 0.25 * (1.0 - h(b)), 0.2)
    }
}

fn pogo(b: f32) -> Pose {
    Pose {
        j: 0.34 * (1.0 - h(b)),
        y: 0.02 + 0.2 * h(b),
        ap: 0.5 * (1.0 - h(b)),
        bp: 0.5 * (1.0 - h(b)),
        gy: 0.45 * s(b / 4.0),
        nr: 0.16 * s(b / 2.0),
        ..arms(0.28, -0.4 + 0.35 * (1.0 - h(b)), 0.25)
    }
}

fn batterie(b: f32) -> Pose {
    Pose {
        lx: 0.1,
        ly: -0.1 + 0.35 * up(s(2.0 * b)),
        lz: 0.6,
        rx: keys(b, &[0.1, 0.1, 0.5, 0.1], 3.0),
        ry: 0.0 + 0.4 * up(-s(2.0 * b)),
        rz: 0.6,
        y: 0.24 + 0.04 * h(b),
        cp: 0.14 + 0.1 * h(b),
        np: 0.35 * h(b),
        by: 0.08 * up(s(b)),
        ax: 0.2,
        bx: 0.2,
        cy: keys(b, &[0.0, 0.0, -0.4, 0.0], 3.0),
        lh: 0.0,
        rh: 0.0,
        ..REST
    }
}

fn moulin(b: f32) -> Pose {
    Pose {
        lx: 0.75,
        ly: 0.1,
        lz: 0.35,
        rx: 0.3 + 0.5 * c(b),
        ry: 0.1 + 0.8 * s(b),
        rz: 0.3,
        cr: -0.12 + 0.08 * s(b),
        cp: -0.12,
        np: 0.25 * h(b) - 0.1,
        y: 0.14 + 0.05 * h(b),
        ax: 0.34,
        bx: 0.34,
        az: 0.15,
        hy: 0.2,
        lh: 0.2,
        rh: 0.0,
        ..REST
    }
}

fn solo(b: f32) -> Pose {
    Pose {
        y: 0.5 + 0.03 * h(b),
        cp: -0.38 + 0.08 * s(b / 2.0),
        np: -0.25,
        lx: 0.72,
        ly: 0.2 + 0.06 * s(b / 2.0),
        lz: 0.35,
        rx: -0.1,
        ry: -0.5 + 0.14 * s(4.0 * b),
        rz: 0.42,
        ax: 0.2,
        bx: 0.2,
        az: -0.25,
        bz: 0.2,
        cr: -0.1 + 0.1 * s(b / 2.0),
        lh: 0.2,
        rh: 0.0,
        ..REST
    }
}

fn piedsol(b: f32) -> Pose {
    Pose {
        ay: 0.55 * up(keys(b, &[1.0, 0.0, 0.0, 0.0], 3.0)),
        az: 0.6 * up(keys(b, &[1.0, 0.0, 0.0, 0.0], 3.0)),
        by: 0.55 * up(keys(b, &[0.0, 0.0, 1.0, 0.0], 3.0)),
        bz: 0.6 * up(keys(b, &[0.0, 0.0, 1.0, 0.0], 3.0)),
        y: 0.08 + 0.07 * h(b),
        cp: keys(b, &[-0.16, 0.1, -0.16, 0.1], 2.2),
        lh: 0.0,
        rh: 0.0,
        cy: 0.3 * q(b / 2.0),
        ..arms(0.4, -0.2, 0.35)
    }
}

fn helico(b: f32) -> Pose {
    Pose {
        np: 0.4 + 0.35 * c(b),
        nr: 0.45 * s(b),
        cp: 0.4 + 0.1 * c(b),
        cr: 0.14 * s(b),
        y: 0.2,
        ax: 0.34,
        bx: 0.34,
        hr: 0.05 * s(b),
        ..arms(0.25, -0.75, 0.4)
    }
}

fn rocknroll(b: f32) -> Pose {
    Pose {
        y: 0.1,
        j: 0.06 * (1.0 - h(b)),
        az: 0.6 * up(keys(b, &[1.0, 0.0, 0.0, 0.0, 0.0, 0.0], 2.2)),
        ay: 0.4 * up(keys(b, &[1.0, 0.3, 0.0, 0.0, 0.0, 0.0], 2.2)),
        bz: 0.6 * up(keys(b, &[0.0, 0.0, 1.0, 0.0, 0.0, 0.0], 2.2)),
        by: 0.4 * up(keys(b, &[0.0, 0.0, 1.0, 0.3, 0.0, 0.0], 2.2)),
        lx: 0.5,
        ly: -0.2 + 0.3 * s(b),
        lz: 0.45,
        rx: 0.5,
        ry: -0.2 - 0.3 * s(b),
        rz: 0.45,
        cy: 0.35 * s(b / 2.0),
        gy: spin(b, 12.0, 2.0),
        ..REST
    }
}

fn jive(b: f32) -> Pose {
    Pose {
        ay: 0.45 * up(s(b)),
        az: 0.4 * up(s(b)),
        by: 0.45 * up(-s(b)),
        bz: 0.4 * up(-s(b)),
        ap: 0.4 * up(s(b)),
        bp: 0.4 * up(-s(b)),
        j: 0.06 * (1.0 - h(b)),
        y: 0.08 + 0.06 * h(b),
        lx: 0.5,
        ly: -0.2 + 0.2 * s(b),
        lz: 0.4,
        rx: 0.5,
        ry: 0.35,
        rz: 0.3,
        hr: -0.16 * s(b),
        cr: 0.1 * s(b),
        rh: 0.8,
        ..REST
    }
}

fn boogie(b: f32) -> Pose {
    Pose {
        az: keys(b, &[0.4, 0.0, 0.0, -0.2, 0.0, 0.0], 2.2),
        ay: keys(b, &[0.25, 0.0, 0.0, 0.1, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.4, 0.0, 0.0, 0.15, 0.0], 2.2),
        by: keys(b, &[0.0, 0.25, 0.0, 0.0, 0.14, 0.0], 2.2),
        j: 0.04 * (1.0 - h(b)),
        y: 0.12 + 0.06 * h(b),
        lx: 0.6,
        ly: -0.1 + 0.25 * s(b),
        lz: 0.35,
        rx: 0.6,
        ry: -0.1 - 0.25 * s(b),
        rz: 0.35,
        cy: 0.25 * s(b / 2.0),
        gy: spin(b, 12.0, 2.0),
        ..REST
    }
}
