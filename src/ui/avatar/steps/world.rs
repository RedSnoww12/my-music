//! Danses du monde.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, hit, keys, q, s, spin, tri, up, wrap};
use crate::ui::avatar::space::{ease, lerp};
use std::f32::consts::PI;

pub const STEPS: &[Step] = &[
    SIRTAKI, BOLLYWOOD, BHANGRA, KAZATCHOK, IRLANDAISE, HULA, HAKA, TARENTELLE, ORIENTALE, CANCAN, POLKA,
    ANDRO, GIGUE, HORA, DABKE, COUNTRY, GINGA, ODORI, KATHAK,
];

pub const SIRTAKI: Step = Step::new("Sirtaki", 8, 1, sirtaki);
pub const BOLLYWOOD: Step = Step::new("Bollywood", 8, 2, bollywood);
pub const BHANGRA: Step = Step::new("Bhangra", 8, 3, bhangra);
pub const KAZATCHOK: Step = Step::new("Kazatchok", 8, 3, kazatchok).floor(0.9);
pub const IRLANDAISE: Step = Step::new("Danse irlandaise", 8, 3, irlandaise);
pub const HULA: Step = Step::new("Hula", 8, 1, hula);
pub const HAKA: Step = Step::new("Haka", 8, 3, haka);
pub const TARENTELLE: Step = Step::new("Tarentelle", 8, 3, tarentelle);
pub const ORIENTALE: Step = Step::new("Danse orientale", 8, 1, orientale);
pub const CANCAN: Step = Step::new("Cancan", 16, 3, cancan);
pub const POLKA: Step = Step::new("Polka", 8, 3, polka);
pub const ANDRO: Step = Step::new("An dro breton", 8, 1, andro);
pub const GIGUE: Step = Step::new("Gigue", 8, 2, gigue);
pub const HORA: Step = Step::new("Hora", 8, 2, hora);
pub const DABKE: Step = Step::new("Dabké", 12, 3, dabke);
pub const COUNTRY: Step = Step::new("Danse en ligne", 16, 2, country);
pub const GINGA: Step = Step::new("Capoeira", 8, 2, ginga);
pub const ODORI: Step = Step::new("Bon odori", 8, 1, odori);
pub const KATHAK: Step = Step::new("Kathak", 8, 2, kathak);

fn sirtaki(b: f32) -> Pose {
    Pose {
        gx: 0.25 * s(b / 8.0),
        az: keys(b, &[0.0, 0.35, 0.0, 0.0], 2.2),
        ay: keys(b, &[0.0, 0.32, 0.0, 0.0], 2.2),
        ax: keys(b, &[0.0, -0.3, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.35], 2.2),
        by: keys(b, &[0.0, 0.0, 0.0, 0.32], 2.2),
        bx: keys(b, &[0.0, 0.0, 0.0, -0.3], 2.2),
        y: keys(b, &[0.2, 0.06, 0.2, 0.06], 2.2),
        cr: 0.06 * s(b / 2.0),
        ..arms(0.95, 0.08, 0.0)
    }
}

fn bollywood(b: f32) -> Pose {
    Pose {
        y: 0.14 + 0.08 * h(b),
        hr: 0.24 * s(b),
        x: 0.12 * s(b),
        lx: keys(b, &[0.4, 0.4, 0.55, 0.55], 2.2),
        ly: keys(b, &[0.75, 0.75, 0.0, 0.0], 2.2),
        lz: 0.2,
        rx: keys(b, &[0.55, 0.55, 0.4, 0.4], 2.2),
        ry: keys(b, &[0.0, 0.0, 0.75, 0.75], 2.2),
        rz: 0.25,
        nr: 0.2 * s(b / 2.0),
        ay: 0.28 * up(s(b)),
        by: 0.1 * up(-s(b)),
        cr: -0.12 * s(b / 2.0),
        gy: 0.5 * s(b / 8.0),
        ..REST
    }
}

fn bhangra(b: f32) -> Pose {
    Pose {
        j: 0.14 * (1.0 - h(b)),
        y: 0.06 + 0.1 * h(b),
        cr: 0.14 * s(b),
        ay: 0.42 * up(s(b)),
        az: 0.18 * up(s(b)),
        by: 0.42 * up(-s(b)),
        bz: 0.18 * up(-s(b)),
        nr: 0.14 * s(b),
        ..arms(0.5, 0.68 + 0.2 * s(b), 0.12)
    }
}

fn kazatchok(b: f32) -> Pose {
    Pose {
        y: 0.5 + 0.06 * h(b),
        j: 0.05 * (1.0 - h(b)),
        az: 0.72 * up(q(b)),
        ay: 0.16 * up(q(b)),
        ap: -0.4 * up(q(b)),
        bz: 0.72 * up(-q(b)),
        by: 0.16 * up(-q(b)),
        bp: -0.4 * up(-q(b)),
        cp: -0.08,
        ..arms(-0.42, -0.08, 0.45)
    }
}

fn irlandaise(b: f32) -> Pose {
    Pose {
        j: 0.14 * (1.0 - h(b)),
        y: 0.02 + 0.06 * h(b),
        az: 0.45 * up(s(b)),
        ay: 0.3 * up(s(b)),
        ax: -0.15 * up(s(b)),
        by: 0.4 * up(-s(b)),
        bz: -0.2 * up(-s(b)),
        bx: -0.15 * up(-s(b)),
        ap: 0.6 * (1.0 - h(b)),
        bp: 0.6 * (1.0 - h(b)),
        np: -0.06,
        ..arms(0.04, -0.95, 0.0)
    }
}

fn hula(b: f32) -> Pose {
    Pose {
        x: 0.15 * s(b),
        z: 0.08 * c(b),
        hr: 0.2 * s(b),
        y: 0.15,
        lx: keys(b / 2.0, &[0.8, 0.8, -0.4, -0.4], 1.2),
        ly: 0.08 + 0.14 * s(b),
        lz: 0.4,
        rx: keys(b / 2.0, &[-0.4, -0.4, 0.8, 0.8], 1.2),
        ry: 0.08 - 0.14 * s(b),
        rz: 0.4,
        ny: keys(b / 2.0, &[-0.4, -0.4, 0.4, 0.4], 1.2),
        gx: 0.2 * s(b / 4.0),
        ..REST
    }
}

fn haka(b: f32) -> Pose {
    Pose {
        y: 0.34 + 0.06 * h(b),
        ax: 0.38,
        bx: 0.38,
        lx: keys(b, &[0.2, -0.35, 0.55, -0.3], 4.0),
        ly: keys(b, &[-0.6, -0.15, 0.25, 0.1], 4.0),
        lz: keys(b, &[0.35, 0.55, 0.4, 0.6], 4.0),
        rx: keys(b, &[0.2, 0.3, -0.3, 0.55], 4.0),
        ry: keys(b, &[-0.6, -0.1, 0.1, 0.25], 4.0),
        rz: keys(b, &[0.35, 0.6, 0.6, 0.4], 4.0),
        cp: 0.12 * hit(b, 5.0),
        np: -0.1,
        ay: 0.22 * up(keys(b, &[0.0, 0.0, 0.0, 1.0], 3.0)),
        lh: keys(b, &[1.0, 0.0, 0.0, 0.0], 2.2),
        rh: keys(b, &[1.0, 0.0, 0.0, 0.0], 2.2),
        ..REST
    }
}

fn tarentelle(b: f32) -> Pose {
    Pose {
        j: 0.1 * (1.0 - h(b)),
        y: 0.04 + 0.07 * h(b),
        ay: 0.35 * up(s(b)),
        by: 0.35 * up(-s(b)),
        az: 0.2 * up(s(b)),
        bz: 0.2 * up(-s(b)),
        lx: 0.28,
        ly: 0.75,
        lz: 0.2,
        rx: lerp(0.28, 0.1, h(b)),
        ry: 0.75,
        rz: 0.25,
        cr: 0.14 * s(b / 2.0),
        gy: spin(b, 8.0, 3.0),
        lh: 0.7,
        rh: 0.7,
        ..REST
    }
}

fn orientale(b: f32) -> Pose {
    Pose {
        hr: 0.32 * s(2.0 * b) * (0.6 + 0.4 * s(b / 8.0)),
        x: 0.12 * s(b / 2.0),
        z: 0.08 * c(b / 2.0),
        y: 0.12,
        cr: -0.1 * s(b / 2.0),
        lx: 0.75,
        ly: 0.25 * s(b / 2.0),
        lz: 0.25,
        rx: 0.45,
        ry: 0.75 + 0.12 * s(b / 2.0 + 0.5),
        rz: 0.12,
        nr: 0.12 * s(b / 2.0),
        gy: 0.45 * s(b / 8.0),
        bp: 0.4,
        bx: 0.05,
        ..REST
    }
}

fn cancan(b: f32) -> Pose {
    Pose {
        ay: keys(b, &[0.4, 0.0, 0.95, 0.0, 0.0, 0.0, 0.0, 0.0], 2.2),
        az: keys(b, &[0.25, 0.0, 0.75, 0.0, 0.0, 0.0, 0.0, 0.0], 2.2),
        by: keys(b, &[0.0, 0.0, 0.0, 0.0, 0.4, 0.0, 0.95, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.75, 0.0], 2.2),
        j: 0.07 * (1.0 - h(b)),
        y: 0.06,
        cp: -0.1,
        nr: 0.12 * s(b / 4.0),
        ..arms(0.42, -0.4 + 0.1 * h(b), 0.4)
    }
}

fn polka(b: f32) -> Pose {
    Pose {
        j: 0.1 * (1.0 - h(b)),
        gy: b * PI / 8.0,
        y: 0.05 + 0.08 * h(b),
        ay: 0.3 * up(s(b)),
        az: 0.15 * up(s(b)),
        by: 0.3 * up(-s(b)),
        bz: 0.15 * up(-s(b)),
        lx: 0.2,
        ly: -0.45,
        lz: 0.12,
        rx: 0.7,
        ry: 0.35,
        rz: 0.2,
        cr: 0.1 * s(b / 2.0),
        ..REST
    }
}

fn andro(b: f32) -> Pose {
    Pose {
        gx: 0.28 * tri(b / 8.0),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        y: 0.06 + 0.05 * h(b),
        lh: 0.0,
        rh: 0.0,
        ..arms(0.2, -0.3 + 0.3 * s(b / 2.0), 0.45 + 0.2 * c(b / 2.0))
    }
}

fn gigue(b: f32) -> Pose {
    Pose {
        ay: 0.25 * up(s(2.0 * b)),
        az: 0.3 * up(s(2.0 * b)),
        by: 0.25 * up(-s(2.0 * b)),
        bz: 0.3 * up(-s(2.0 * b)),
        ax: -0.1 * up(s(b)),
        bx: -0.1 * up(-s(b)),
        j: 0.06 * (1.0 - h(2.0 * b)),
        y: 0.04 + 0.05 * h(2.0 * b),
        lh: 0.0,
        rh: 0.0,
        ..arms(0.18, -0.45, 0.05)
    }
}

fn hora(b: f32) -> Pose {
    Pose {
        gx: 0.3 * tri(b / 8.0),
        az: keys(b, &[0.0, 0.25, 0.0, 0.35], 2.2),
        ay: keys(b, &[0.0, 0.05, 0.0, 0.3], 2.2),
        bz: keys(b, &[0.2, 0.0, 0.35, 0.0], 2.2),
        by: keys(b, &[0.05, 0.0, 0.3, 0.0], 2.2),
        j: 0.05 * (1.0 - h(b)),
        y: 0.06 + 0.06 * h(b),
        ..arms(0.85, 0.2, 0.05)
    }
}

fn dabke(b: f32) -> Pose {
    Pose {
        gx: 0.22 * tri(b / 8.0),
        az: keys(b, &[0.0, 0.25, 0.0, 0.0, 0.0, 0.4], 2.2),
        ay: keys(b, &[0.0, 0.1, 0.0, 0.0, 0.0, 0.35], 2.2),
        bz: keys(b, &[0.25, 0.0, 0.25, 0.0, 0.0, 0.0], 2.2),
        by: 0.1 * up(-s(b)),
        y: keys(b, &[0.08, 0.08, 0.08, 0.08, 0.08, 0.2], 2.2),
        j: 0.05 * (1.0 - h(b)),
        lh: 0.0,
        rh: 0.0,
        ..arms(0.75, -0.1, 0.1)
    }
}

fn country(b: f32) -> Pose {
    Pose {
        gx: 0.25 * tri(b / 4.0),
        ax: 0.12,
        ay: keys(b, &[0.1, 0.0, 0.1, 0.12, 0.0, 0.1, 0.0, 0.32], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0], 2.2),
        bp: keys(b, &[0.0, 0.0, 0.0, -0.4, 0.0, 0.0, 0.0, 0.0], 2.2),
        by: keys(b, &[0.0, 0.12, 0.0, 0.06, 0.1, 0.0, 0.1, 0.0], 2.2),
        az: keys(b, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.25], 2.2),
        y: 0.08 + 0.05 * h(b),
        gy: PI / 2.0 * (b / 16.0).floor() + PI / 2.0 * ease(wrap(b, 16.0) - 15.0),
        np: 0.12 * h(b),
        ..arms(0.22, -0.5, 0.22)
    }
}

fn ginga(b: f32) -> Pose {
    Pose {
        gx: 0.22 * s(b / 2.0),
        gy: 0.35 * s(b / 2.0),
        az: -0.5 * up(s(b / 2.0)),
        ax: 0.1,
        bz: -0.5 * up(-s(b / 2.0)),
        bx: 0.1,
        y: 0.3 + 0.06 * c(b),
        cp: 0.24,
        lx: lerp(0.6, -0.2, 0.5 + 0.5 * s(b / 2.0)),
        ly: 0.05,
        lz: lerp(-0.1, 0.55, 0.5 + 0.5 * s(b / 2.0)),
        rx: lerp(-0.2, 0.6, 0.5 + 0.5 * s(b / 2.0)),
        ry: 0.05,
        rz: lerp(0.55, -0.1, 0.5 + 0.5 * s(b / 2.0)),
        np: -0.2,
        ..REST
    }
}

fn odori(b: f32) -> Pose {
    Pose {
        lx: keys(b / 2.0, &[0.3, 0.5, 0.0, 0.0], 1.4),
        ly: keys(b / 2.0, &[0.6, -0.2, 0.1, 0.1], 1.4),
        lz: keys(b / 2.0, &[0.3, 0.4, 0.6, 0.6], 1.4),
        rx: keys(b / 2.0, &[0.5, 0.3, 0.0, 0.0], 1.4),
        ry: keys(b / 2.0, &[-0.2, 0.6, 0.1, 0.1], 1.4),
        rz: keys(b / 2.0, &[0.4, 0.3, 0.6, 0.6], 1.4),
        az: 0.18 * up(s(b / 2.0)),
        bz: 0.18 * up(-s(b / 2.0)),
        ay: 0.1 * up(s(b / 2.0)),
        by: 0.1 * up(-s(b / 2.0)),
        y: 0.1,
        cr: 0.08 * s(b / 2.0),
        lh: 1.0,
        rh: 1.0,
        gy: b * PI / 16.0,
        ..REST
    }
}

fn kathak(b: f32) -> Pose {
    Pose {
        ay: 0.12 * up(s(2.0 * b)),
        by: 0.12 * up(-s(2.0 * b)),
        y: 0.07,
        lx: keys(b / 2.0, &[0.85, -0.1, 0.3, -0.1], 1.5),
        ly: keys(b / 2.0, &[0.1, 0.1, 0.85, 0.1], 1.5),
        lz: keys(b / 2.0, &[0.1, 0.6, 0.15, 0.6], 1.5),
        rx: keys(b / 2.0, &[-0.1, 0.85, 0.3, -0.1], 1.5),
        ry: keys(b / 2.0, &[0.1, 0.1, 0.85, 0.1], 1.5),
        rz: keys(b / 2.0, &[0.6, 0.1, 0.15, 0.6], 1.5),
        ny: 0.35 * q(b / 2.0),
        lh: 1.0,
        rh: 1.0,
        gy: spin(b, 16.0, 5.0),
        ..REST
    }
}
