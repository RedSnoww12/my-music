//! Swing, charleston et claquettes.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, h, keys, q, s, spin, tri, up};
use crate::ui::avatar::space::lerp;

pub const STEPS: &[Step] = &[CHARLESTON, SUZIEQ, SHORTY, MAINSFOLLES, LINDY, CLAQUETTES, GENOUX, CAMEL];

pub const CHARLESTON: Step = Step::new("Charleston", 8, 3, charleston);
pub const SUZIEQ: Step = Step::new("Suzie Q", 8, 2, suzieq);
pub const SHORTY: Step = Step::new("Shorty George", 8, 2, shorty);
pub const MAINSFOLLES: Step = Step::new("Mains jazz", 8, 2, mainsfolles);
pub const LINDY: Step = Step::new("Lindy hop", 12, 3, lindy);
pub const CLAQUETTES: Step = Step::new("Claquettes", 8, 3, claquettes);
pub const GENOUX: Step = Step::new("Genoux croisés", 8, 2, genoux);
pub const CAMEL: Step = Step::new("Camel walk", 8, 1, camel);

fn charleston(b: f32) -> Pose {
    Pose {
        y: 0.12 + 0.05 * h(b),
        az: keys(b, &[0.5, 0.0, 0.0, 0.0], 2.2),
        ay: keys(b, &[0.22, 0.0, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, -0.45, 0.0], 2.2),
        by: keys(b, &[0.0, 0.0, 0.18, 0.0], 2.2),
        at: 0.25 + 0.5 * s(b + 0.5),
        bt: 0.25 + 0.5 * s(b + 0.5),
        lx: 0.4,
        ly: -0.4,
        lz: 0.55 * s(b / 2.0),
        rx: 0.4,
        ry: -0.4,
        rz: -0.55 * s(b / 2.0),
        cp: 0.12,
        cy: 0.2 * s(b / 2.0),
        ..REST
    }
}

fn suzieq(b: f32) -> Pose {
    Pose {
        gx: 0.26 * tri(b / 8.0),
        at: 0.2 + 0.8 * q(b),
        bt: 0.2 - 0.8 * q(b),
        bx: -0.14 * up(q(b)),
        ax: -0.14 * up(-q(b)),
        bz: 0.18 * up(q(b)),
        az: 0.18 * up(-q(b)),
        y: 0.18 + 0.05 * h(b),
        cp: 0.2,
        hy: 0.3 * q(b),
        lh: 0.0,
        rh: 0.0,
        ..arms(-0.1, -0.15, 0.6)
    }
}

fn shorty(b: f32) -> Pose {
    Pose {
        y: 0.36 + 0.05 * h(b),
        hr: 0.2 * s(b),
        x: 0.14 * s(b),
        gz: 0.24 * tri(b / 8.0),
        ay: 0.1 * up(s(b)),
        by: 0.1 * up(-s(b)),
        lx: 0.4,
        ly: -0.65 + 0.15 * s(b),
        lz: 0.1,
        rx: 0.4,
        ry: -0.65 - 0.15 * s(b),
        rz: 0.1,
        cp: 0.24,
        at: 0.25 - 0.3 * s(b),
        bt: 0.25 + 0.3 * s(b),
        lh: 1.0,
        rh: 1.0,
        np: -0.2,
        ..REST
    }
}

fn mainsfolles(b: f32) -> Pose {
    Pose {
        lh: 0.75 + 0.25 * s(6.0 * b),
        rh: 0.75 + 0.25 * s(6.0 * b + 1.0),
        y: 0.12 + 0.07 * h(b),
        gx: 0.2 * s(b / 4.0),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        cr: 0.12 * s(b / 2.0),
        np: -0.08,
        hr: 0.1 * s(b),
        ..arms(0.65, 0.35 + 0.15 * s(b / 2.0), 0.35)
    }
}

fn lindy(b: f32) -> Pose {
    Pose {
        y: 0.16 + 0.09 * h(b),
        cp: 0.26,
        az: keys(b, &[-0.35, 0.0, 0.0, 0.15, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.1, 0.0, 0.0, 0.35, 0.0], 2.2),
        ay: 0.18 * up(s(b)),
        by: 0.18 * up(-s(b)),
        lx: 0.65,
        ly: -0.05 + 0.15 * s(b),
        lz: 0.35,
        rx: 0.5,
        ry: -0.3 - 0.2 * s(b),
        rz: 0.35,
        gy: spin(b, 12.0, 3.0),
        hr: 0.12 * s(b),
        ..REST
    }
}

fn claquettes(b: f32) -> Pose {
    Pose {
        y: 0.07 + 0.04 * h(2.0 * b),
        ay: 0.16 * up(s(2.0 * b)),
        az: 0.22 * up(s(2.0 * b)),
        ap: -0.35 * up(s(2.0 * b)),
        by: 0.16 * up(-s(2.0 * b)),
        bz: 0.22 * up(-s(2.0 * b)),
        bp: -0.35 * up(-s(2.0 * b)),
        gx: 0.22 * s(b / 4.0),
        cr: 0.12 * s(b / 4.0),
        ..arms(0.5, -0.3 + 0.12 * s(b), 0.3)
    }
}

fn genoux(b: f32) -> Pose {
    Pose {
        y: 0.32 + 0.05 * h(b),
        ax: 0.2 * s(b),
        bx: 0.2 * s(b),
        cp: 0.5,
        np: -0.4,
        at: 0.25 - 0.4 * s(b),
        bt: 0.25 - 0.4 * s(b),
        ..arms(lerp(-0.35, 0.15, 0.5 + 0.5 * s(b)), -0.75, 0.5)
    }
}

fn camel(b: f32) -> Pose {
    Pose {
        ap: 0.7 * up(s(b)),
        bp: 0.7 * up(-s(b)),
        az: 0.2 * s(b),
        bz: -0.2 * s(b),
        y: 0.14 + 0.05 * h(b),
        cp: 0.14 + 0.14 * s(b),
        np: -0.16 * s(b),
        hr: 0.16 * s(b),
        lx: 0.25,
        ly: -0.6,
        lz: 0.25 * s(b),
        rx: 0.25,
        ry: -0.6,
        rz: -0.25 * s(b),
        gx: 0.25 * tri(b / 8.0),
        gy: 0.6 * q(b / 8.0),
        ..REST
    }
}
