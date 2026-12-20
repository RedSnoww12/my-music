//! Afro, amapiano et dancehall.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, keys, q, s, up};

pub const STEPS: &[Step] =
    &[AMAPIANO, AFRO, AZONTO, COUPE, SHAKU, ZANKU, KUDURO, NDOMBOLO, GWARA, SKANK, DANCEHALL];

pub const AMAPIANO: Step = Step::new("Amapiano", 8, 2, amapiano);
pub const AFRO: Step = Step::new("Afrobeat", 8, 3, afro);
pub const AZONTO: Step = Step::new("Azonto", 8, 3, azonto);
pub const COUPE: Step = Step::new("Coupé-décalé", 8, 3, coupe);
pub const SHAKU: Step = Step::new("Shaku shaku", 8, 2, shaku);
pub const ZANKU: Step = Step::new("Zanku", 8, 3, zanku);
pub const KUDURO: Step = Step::new("Kuduro", 8, 3, kuduro);
pub const NDOMBOLO: Step = Step::new("Ndombolo", 8, 2, ndombolo);
pub const GWARA: Step = Step::new("Gwara gwara", 8, 2, gwara);
pub const SKANK: Step = Step::new("Skank reggae", 8, 3, skank);
pub const DANCEHALL: Step = Step::new("Dancehall", 8, 3, dancehall);

fn amapiano(b: f32) -> Pose {
    Pose {
        y: 0.18 + 0.08 * h(2.0 * b),
        gx: 0.2 * s(b / 4.0),
        az: 0.2 * s(b),
        bz: -0.2 * s(b),
        ay: 0.1 * up(s(2.0 * b)),
        by: 0.1 * up(-s(2.0 * b)),
        cp: 0.3,
        cr: 0.16 * s(b / 2.0),
        lx: 0.5,
        ly: -0.5 + 0.15 * s(b),
        lz: 0.1,
        rx: 0.5,
        ry: -0.5 - 0.15 * s(b),
        rz: 0.1,
        hr: 0.18 * s(b),
        np: -0.2,
        ..REST
    }
}

fn afro(b: f32) -> Pose {
    Pose {
        y: 0.2 + 0.1 * h(b),
        cp: 0.26,
        hr: 0.22 * s(b),
        x: 0.12 * s(b),
        ay: 0.22 * up(s(b)),
        by: 0.22 * up(-s(b)),
        ax: 0.12,
        bx: 0.12,
        lx: 0.5,
        ly: -0.35 + 0.2 * s(2.0 * b),
        lz: 0.35,
        rx: 0.5,
        ry: -0.35 - 0.2 * s(2.0 * b),
        rz: 0.35,
        np: -0.15 + 0.12 * h(b),
        cy: 0.2 * s(b),
        ..REST
    }
}

fn azonto(b: f32) -> Pose {
    Pose {
        y: 0.16 + 0.07 * h(b),
        x: 0.1 * s(b),
        hy: 0.35 * s(b),
        bt: 0.25 + 0.6 * s(b),
        bp: 0.35,
        bx: 0.12,
        lx: -0.2,
        ly: -0.45,
        lz: 0.4,
        rx: keys(b, &[-0.3, 0.7, -0.3, 0.1], 2.2),
        ry: keys(b, &[0.0, 0.1, 0.2, 0.75], 2.2),
        rz: keys(b, &[0.6, 0.35, 0.6, 0.4], 2.2),
        cr: 0.14 * s(b),
        cp: 0.12,
        ..REST
    }
}

fn coupe(b: f32) -> Pose {
    Pose {
        hr: 0.3 * s(b),
        x: 0.15 * s(b),
        y: 0.2 + 0.1 * h(b / 2.0),
        lx: 0.45 + 0.3 * s(b),
        ly: -0.1,
        lz: 0.45,
        rx: 0.45 - 0.3 * s(b),
        ry: -0.1,
        rz: 0.45,
        ax: 0.2,
        bx: 0.2,
        cy: 0.2 * s(b),
        lh: 1.0,
        rh: 1.0,
        gy: 0.4 * s(b / 8.0),
        ay: 0.1 * up(s(b)),
        by: 0.1 * up(-s(b)),
        ..REST
    }
}

fn shaku(b: f32) -> Pose {
    Pose {
        lx: -0.25,
        ly: -0.2 + 0.12 * s(b),
        lz: 0.5,
        rx: -0.25,
        ry: -0.2 + 0.12 * s(b),
        rz: 0.55,
        ax: 0.1 + 0.16 * s(b),
        bx: 0.1 - 0.16 * s(b),
        ap: 0.3 * up(s(b)),
        bp: 0.3 * up(-s(b)),
        y: 0.2 + 0.07 * h(b),
        cp: 0.22,
        cr: 0.12 * s(b),
        hr: 0.12 * s(b),
        np: -0.1,
        ..REST
    }
}

fn zanku(b: f32) -> Pose {
    Pose {
        by: 0.45 * up(keys(b, &[0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0], 3.0)),
        bz: 0.45 * up(keys(b, &[0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0], 3.0)),
        y: 0.16 + 0.08 * h(b),
        cp: 0.28,
        lx: 0.4,
        ly: -0.3 + 0.2 * h(b),
        lz: 0.4,
        rx: 0.35,
        ry: 0.1 + 0.3 * h(b),
        rz: 0.3,
        cr: 0.12 * s(b / 2.0),
        hr: 0.12 * s(b),
        lh: 0.0,
        rh: 0.8,
        ..REST
    }
}

fn kuduro(b: f32) -> Pose {
    Pose {
        y: 0.22 + 0.12 * h(b),
        ax: 0.3 * up(q(b)),
        ay: 0.2 * up(s(b)),
        bx: 0.3 * up(-q(b)),
        by: 0.2 * up(-s(b)),
        lx: keys(b, &[0.7, -0.1, 0.5, 0.2], 4.0),
        ly: keys(b, &[0.2, -0.3, 0.6, -0.5], 4.0),
        lz: 0.4,
        rx: keys(b, &[0.2, 0.6, -0.1, 0.6], 4.0),
        ry: keys(b, &[-0.5, 0.5, -0.2, 0.3], 4.0),
        rz: 0.4,
        hr: 0.2 * s(2.0 * b),
        cp: 0.2,
        cr: 0.12 * q(b),
        ..REST
    }
}

fn ndombolo(b: f32) -> Pose {
    Pose {
        hy: 0.2 * s(b),
        hr: 0.28 * c(b),
        x: 0.14 * s(b),
        z: 0.1 * c(b),
        y: 0.28 + 0.05 * s(b / 2.0),
        cp: 0.2,
        ax: 0.22,
        bx: 0.22,
        lh: 0.0,
        rh: 0.0,
        nr: 0.08 * s(b),
        ..arms(0.5, -0.25, 0.35)
    }
}

fn gwara(b: f32) -> Pose {
    Pose {
        bx: 0.1 + 0.15 * s(b),
        by: 0.16 + 0.14 * c(b),
        bz: 0.16 * s(b),
        bt: 0.8,
        rx: 0.45 + 0.2 * c(b),
        ry: -0.1 + 0.3 * s(b),
        rz: 0.45,
        lx: 0.45,
        ly: -0.35,
        lz: 0.2,
        x: -0.12,
        cr: 0.16 * s(b),
        y: 0.16 + 0.06 * h(b),
        cp: 0.14,
        ..REST
    }
}

fn skank(b: f32) -> Pose {
    Pose {
        y: 0.14 + 0.1 * h(b + 0.5),
        ay: 0.34 * up(s(b)),
        az: 0.2 * up(s(b)),
        by: 0.34 * up(-s(b)),
        bz: 0.2 * up(-s(b)),
        lx: 0.28,
        ly: -0.25 - 0.2 * s(b),
        lz: 0.5,
        rx: 0.28,
        ry: -0.25 + 0.2 * s(b),
        rz: 0.5,
        cp: 0.2,
        np: 0.16 * h(b + 0.5),
        cr: 0.1 * s(b),
        ..REST
    }
}

fn dancehall(b: f32) -> Pose {
    Pose {
        y: 0.24 + 0.1 * h(b),
        ax: 0.3,
        bx: 0.3,
        x: 0.16 * s(b / 2.0),
        hr: 0.2 * s(b),
        lx: 0.6,
        ly: 0.35 + 0.25 * s(b),
        lz: 0.35,
        rx: 0.6,
        ry: 0.35 - 0.25 * s(b),
        rz: 0.35,
        cr: 0.18 * s(b / 2.0),
        cp: 0.12,
        ap: 0.3 * up(s(b)),
        bp: 0.3 * up(-s(b)),
        ..REST
    }
}
