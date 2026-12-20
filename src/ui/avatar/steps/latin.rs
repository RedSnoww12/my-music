//! Danses latines.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, keys, s, spin, tri, up, wrap};
use std::f32::consts::PI;

pub const STEPS: &[Step] = &[
    BOSSA, SALSA, MAMBO, CHACHA, CUMBIA, SAMBA, RUMBA, LAMBADA, MERENGUE, TANGO, PASO, FLAMENCO, BACHATA,
    REGGAETON, ZOUK,
];

pub const BOSSA: Step = Step::new("Bossa nova", 8, 1, bossa);
pub const SALSA: Step = Step::new("Salsa", 16, 3, salsa);
pub const MAMBO: Step = Step::new("Mambo", 8, 3, mambo);
pub const CHACHA: Step = Step::new("Cha-cha-cha", 8, 2, chacha);
pub const CUMBIA: Step = Step::new("Cumbia", 8, 1, cumbia);
pub const SAMBA: Step = Step::new("Samba", 8, 3, samba);
pub const RUMBA: Step = Step::new("Rumba", 8, 1, rumba);
pub const LAMBADA: Step = Step::new("Lambada", 8, 3, lambada);
pub const MERENGUE: Step = Step::new("Merengue", 8, 2, merengue);
pub const TANGO: Step = Step::new("Tango", 8, 1, tango);
pub const PASO: Step = Step::new("Paso doble", 8, 3, paso);
pub const FLAMENCO: Step = Step::new("Flamenco", 8, 2, flamenco);
pub const BACHATA: Step = Step::new("Bachata", 16, 2, bachata);
pub const REGGAETON: Step = Step::new("Reggaeton", 8, 3, reggaeton);
pub const ZOUK: Step = Step::new("Zouk", 8, 1, zouk);

fn bossa(b: f32) -> Pose {
    Pose {
        az: 0.2 * s(b / 2.0),
        bz: -0.2 * s(b / 2.0),
        ay: 0.07 * up(s(b)),
        by: 0.07 * up(-s(b)),
        hr: 0.14 * s(b),
        x: 0.08 * s(b),
        y: 0.07 + 0.03 * h(b),
        lx: 0.3,
        ly: -0.35 + 0.06 * s(b),
        lz: 0.45,
        rx: 0.3,
        ry: -0.35 - 0.06 * s(b),
        rz: 0.45,
        nr: 0.1 * s(b / 2.0),
        cr: -0.06 * s(b),
        ..REST
    }
}

fn salsa(b: f32) -> Pose {
    Pose {
        az: keys(b, &[0.34, 0.34, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.0, -0.34, -0.34, 0.0, 0.0], 2.2),
        ay: 0.1 * up(s(b)),
        by: 0.1 * up(-s(b)),
        hr: 0.24 * s(b),
        hy: 0.35 * s(b),
        x: 0.1 * s(b),
        y: 0.08,
        cy: -0.15 * s(b),
        lx: 0.4,
        ly: -0.25 + 0.12 * s(b),
        lz: 0.5 + 0.15 * s(b),
        rx: 0.4,
        ry: -0.25 - 0.12 * s(b),
        rz: 0.5 - 0.15 * s(b),
        gy: spin(b, 16.0, 2.5),
        ..REST
    }
}

fn mambo(b: f32) -> Pose {
    Pose {
        az: keys(b, &[0.36, 0.0, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, -0.36, 0.0], 2.2),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        hr: 0.26 * s(b),
        hy: 0.25 * s(b),
        y: 0.1 + 0.04 * h(b),
        lx: 0.45,
        ly: -0.2 + 0.18 * s(b),
        lz: 0.45,
        rx: 0.45,
        ry: -0.2 - 0.18 * s(b),
        rz: 0.45,
        cr: -0.12 * s(b),
        ..REST
    }
}

fn chacha(b: f32) -> Pose {
    let m = wrap(b, 4.0);
    let t = if (2.0..3.5).contains(&m) { s((m - 2.0) * 2.0 + 0.5) } else { 0.0 };
    Pose {
        gx: 0.2 * s(b / 4.0),
        az: keys(b, &[0.34, 0.0, 0.0, 0.0, -0.3, 0.0, 0.0, 0.0], 2.2),
        ay: 0.12 * up(s(b)) + 0.12 * up(t),
        by: 0.12 * up(-s(b)) + 0.12 * up(-t),
        hr: 0.26 * s(b) + 0.12 * t,
        hy: 0.3 * s(b),
        y: 0.08,
        lx: 0.55,
        ly: -0.15,
        lz: 0.4 + 0.15 * s(b),
        rx: 0.55,
        ry: -0.15,
        rz: 0.4 - 0.15 * s(b),
        ..REST
    }
}

fn cumbia(b: f32) -> Pose {
    Pose {
        bz: keys(b, &[-0.32, 0.0, 0.0, 0.0], 2.2),
        az: keys(b, &[0.0, 0.0, -0.32, 0.0], 2.2),
        gy: 0.35 * keys(b, &[1.0, 0.0, -1.0, 0.0], 1.5),
        ay: 0.1 * up(s(b)),
        by: 0.1 * up(-s(b)),
        hr: 0.2 * s(b),
        y: 0.1 + 0.05 * h(b),
        rx: 0.5,
        ry: 0.2 + 0.1 * s(b),
        rz: 0.4,
        lx: 0.2,
        ly: -0.45,
        lz: 0.15,
        cr: 0.08 * s(b),
        rh: 0.5,
        ..REST
    }
}

fn samba(b: f32) -> Pose {
    Pose {
        az: 0.26 * s(b),
        bz: -0.26 * s(b),
        ay: 0.14 * up(c(b)),
        by: 0.14 * up(-c(b)),
        j: 0.03 * h(2.0 * b),
        y: 0.12 + 0.07 * h(2.0 * b),
        hr: 0.28 * s(2.0 * b),
        hy: 0.4 * s(b),
        lx: 0.7,
        ly: 0.2 + 0.2 * s(b),
        lz: 0.2,
        rx: 0.7,
        ry: 0.2 - 0.2 * s(b),
        rz: 0.2,
        ap: 0.25,
        bp: 0.25,
        gy: 0.4 * s(b / 8.0),
        ..REST
    }
}

fn rumba(b: f32) -> Pose {
    Pose {
        x: 0.18 * s(b / 2.0),
        hr: 0.3 * s(b / 2.0),
        hy: 0.35 * s(b / 2.0),
        cr: -0.2 * s(b / 2.0),
        gx: 0.16 * keys(b / 2.0, &[0.0, 1.0, 0.0, -1.0], 1.3),
        lx: 0.6 + 0.2 * s(b / 4.0),
        ly: 0.15 + 0.3 * s(b / 4.0),
        lz: 0.35,
        rx: 0.6 - 0.2 * s(b / 4.0),
        ry: 0.15 - 0.3 * s(b / 4.0),
        rz: 0.35,
        y: 0.08,
        bp: 0.3 * up(s(b / 2.0)),
        ap: 0.3 * up(-s(b / 2.0)),
        ny: 0.25 * s(b / 4.0),
        lh: 0.9,
        rh: 0.9,
        ..REST
    }
}

fn lambada(b: f32) -> Pose {
    Pose {
        hr: 0.34 * s(b),
        x: 0.16 * s(b),
        hy: 0.3 * s(b),
        cr: -0.22 * s(b),
        cp: -0.1 + 0.16 * s(b / 2.0),
        y: 0.18 + 0.05 * h(b),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        lx: -0.1,
        ly: -0.1,
        lz: 0.6,
        rx: 0.55,
        ry: 0.35,
        rz: 0.4,
        nr: 0.16 * s(b),
        gy: spin(b, 16.0, 4.0),
        ..REST
    }
}

fn merengue(b: f32) -> Pose {
    Pose {
        ay: 0.14 * up(s(b)),
        by: 0.14 * up(-s(b)),
        hr: 0.3 * s(b),
        x: 0.11 * s(b),
        y: 0.09,
        cr: -0.12 * s(b),
        gy: b * PI / 16.0,
        ..arms(0.42, -0.2, 0.48)
    }
}

fn tango(b: f32) -> Pose {
    Pose {
        gy: keys(b, &[0.9, 0.9, 0.9, 0.9, -0.9, -0.9, -0.9, -0.9], 1.6),
        gx: 0.28 * keys(b, &[-0.6, 0.0, 0.6, 1.0, 0.6, 0.0, -0.6, -1.0], 1.4),
        az: 0.4 * up(s(b / 2.0)),
        bz: 0.4 * up(-s(b / 2.0)),
        y: keys(b, &[0.06, 0.06, 0.06, 0.24], 2.0),
        ny: keys(b, &[0.0, 0.0, 0.0, -0.8, 0.0, 0.0, 0.0, 0.8], 5.0),
        lx: 0.78,
        ly: 0.12,
        lz: 0.25,
        rx: -0.1,
        ry: -0.05,
        rz: 0.6,
        cr: keys(b, &[0.0, 0.0, 0.0, -0.2, 0.0, 0.0, 0.0, 0.2], 2.0),
        ..REST
    }
}

fn paso(b: f32) -> Pose {
    Pose {
        cp: -0.18,
        y: 0.04 + 0.03 * h(b),
        ay: 0.2 * up(s(b)),
        by: 0.2 * up(-s(b)),
        gy: 0.8 * keys(b / 4.0, &[1.0, -1.0], 1.6),
        lx: keys(b / 4.0, &[0.3, -0.2], 1.6),
        ly: keys(b / 4.0, &[0.75, -0.2], 1.6),
        lz: 0.45,
        rx: keys(b / 4.0, &[-0.2, 0.3], 1.6),
        ry: keys(b / 4.0, &[-0.2, 0.75], 1.6),
        rz: 0.45,
        ny: -0.5 * keys(b / 4.0, &[1.0, -1.0], 1.6),
        np: -0.12,
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}

fn flamenco(b: f32) -> Pose {
    Pose {
        y: 0.1,
        ay: 0.16 * up(s(2.0 * b)),
        by: 0.16 * up(-s(2.0 * b)),
        cp: -0.14,
        cy: 0.4 * s(b / 4.0),
        lx: 0.12 + 0.3 * c(b / 4.0),
        ly: 0.82,
        lz: 0.15,
        rx: 0.4,
        ry: -0.2 + 0.35 * s(b / 4.0),
        rz: -0.1 + 0.35 * c(b / 4.0),
        ny: -0.45 * s(b / 4.0),
        np: -0.1,
        hr: 0.14 * s(b / 4.0),
        gy: spin(b, 16.0, 4.0),
        ..REST
    }
}

fn bachata(b: f32) -> Pose {
    Pose {
        gx: 0.3 * tri(b / 4.0),
        ay: 0.08 * up(s(b)),
        by: 0.08 * up(-s(b)),
        hr: keys(b, &[0.06, -0.06, 0.06, 0.34, -0.06, 0.06, -0.06, -0.34], 2.2),
        hy: 0.2 * s(b),
        y: 0.08 + 0.04 * h(b),
        x: 0.1 * s(b / 4.0),
        lx: -0.05,
        ly: -0.15,
        lz: 0.55,
        rx: 0.55,
        ry: 0.1 + 0.08 * s(b),
        rz: 0.4,
        cr: -0.1 * s(b / 4.0),
        nr: 0.1 * s(b / 4.0),
        ..REST
    }
}

fn reggaeton(b: f32) -> Pose {
    Pose {
        y: 0.28 + 0.1 * h(b),
        ax: 0.28,
        bx: 0.28,
        z: -0.1 + 0.14 * s(2.0 * b),
        hp: 0.3 * s(2.0 * b),
        cp: 0.22 - 0.1 * s(2.0 * b),
        hr: 0.2 * s(b),
        lx: 0.35,
        ly: -0.25,
        lz: 0.5,
        rx: 0.4,
        ry: 0.5 + 0.15 * h(b),
        rz: 0.3,
        np: 0.15 * h(b),
        ..REST
    }
}

fn zouk(b: f32) -> Pose {
    Pose {
        x: 0.2 * s(b / 2.0),
        hr: 0.24 * s(b / 2.0),
        cr: 0.2 * s(b / 2.0 - 0.4),
        nr: 0.28 * s(b / 2.0 - 0.7),
        cp: 0.12 * c(b / 2.0),
        y: 0.14 + 0.05 * c(b),
        gy: 0.4 * s(b / 8.0),
        ay: 0.06 * up(s(b / 1.0)),
        by: 0.06 * up(-s(b / 1.0)),
        ..arms(-0.1, 0.0, 0.55)
    }
}
