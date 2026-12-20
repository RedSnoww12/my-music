//! Poses tenues, pour les accents, les arrêts et les finales.

use crate::ui::avatar::pose::{Pose, REST, arms};

/// Toutes, pour en tirer une au hasard.
pub const ALL: [Pose; 13] = [STAR, SKY, HIP, CROSSED, KNEE, GAZE, BOW, ARMS, GUITAR, ARCH, BYE, HEART, READY];

pub const STAR: Pose =
    Pose { ax: 0.36, bx: 0.36, y: 0.05, lh: 1.0, rh: 1.0, np: -0.12, ..arms(0.7, 0.65, 0.1) };

pub const SKY: Pose = Pose {
    rx: 0.3,
    ry: 0.95,
    rz: 0.15,
    lx: 0.25,
    ly: -0.42,
    lz: 0.12,
    hr: 0.2,
    x: 0.16,
    ax: 0.2,
    ap: 0.4,
    cr: -0.1,
    nr: 0.1,
    ny: 0.2,
    rh: 0.15,
    y: 0.06,
    ..REST
};

pub const HIP: Pose =
    Pose { hr: 0.22, x: 0.18, cr: -0.12, y: 0.05, ax: 0.14, ap: 0.3, nr: 0.1, ..arms(0.2, -0.42, 0.12) };

pub const CROSSED: Pose = Pose {
    lx: -0.32,
    ly: -0.18,
    lz: 0.5,
    rx: -0.32,
    ry: -0.1,
    rz: 0.55,
    cp: -0.1,
    y: 0.06,
    ax: 0.2,
    bx: 0.2,
    np: -0.08,
    nr: 0.1,
    ..REST
};

pub const KNEE: Pose =
    Pose { y: 0.52, az: 0.35, bz: -0.3, bp: 0.8, lh: 1.0, rh: 1.0, np: -0.15, ..arms(0.75, 0.55, 0.2) };

pub const GAZE: Pose = Pose {
    gy: 0.9,
    ny: -0.8,
    lx: 0.2,
    ly: -0.42,
    lz: 0.1,
    rx: 0.3,
    ry: -0.6,
    rz: 0.2,
    hr: 0.14,
    y: 0.06,
    ap: 0.3,
    ..REST
};

pub const BOW: Pose = Pose { y: 0.34, cp: 0.75, np: 0.5, ax: 0.14, bx: 0.14, ..arms(0.2, -0.9, 0.3) };

pub const ARMS: Pose = Pose {
    lx: -0.2,
    ly: 0.6,
    lz: 0.5,
    rx: 0.85,
    ry: 0.35,
    rz: 0.1,
    cr: 0.18,
    ny: -0.5,
    y: 0.12,
    ax: 0.2,
    bx: 0.2,
    ..REST
};

pub const GUITAR: Pose = Pose {
    lx: 0.78,
    ly: 0.15,
    lz: 0.35,
    rx: 0.45,
    ry: 0.9,
    rz: 0.1,
    cp: -0.2,
    np: -0.2,
    ax: 0.4,
    bx: 0.4,
    y: 0.16,
    ..REST
};

pub const ARCH: Pose = Pose {
    lx: 0.3,
    ly: 0.9,
    lz: 0.1,
    rx: 0.8,
    ry: 0.1,
    rz: 0.1,
    cr: 0.2,
    cp: -0.15,
    bx: 0.3,
    bp: 0.7,
    x: -0.12,
    lh: 0.9,
    rh: 0.9,
    nr: 0.15,
    ..REST
};

pub const BYE: Pose = Pose { cp: 0.8, np: 0.4, y: 0.08, lh: 0.9, rh: 0.9, ..arms(0.75, -0.2, -0.1) };

pub const HEART: Pose =
    Pose { lh: 0.6, rh: 0.6, hr: 0.14, x: 0.1, nr: 0.14, y: 0.05, ..arms(-0.04, 0.9, 0.2) };

pub const READY: Pose = Pose { y: 0.1, cp: 0.5, np: 0.55, ax: 0.06, bx: 0.06, ..arms(0.15, -0.9, 0.25) };
