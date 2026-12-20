//! Pop, disco et K-pop.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, keys, q, s, spin, tri, up, wrap};
use crate::ui::avatar::space::{ease, lerp};

pub const STEPS: &[Step] = &[
    GROOVE, SNAP, GRAPEVINE, KPOP, CLAPS, DISCO, COEUR, SHIMMY, VOGUE, DEUXTEMPS, FIEVRE, HANCHES, HUSTLE,
    TWIST, LASSO, LOCOMOTION, MACARENA, BODYROLL,
];

pub const GROOVE: Step = Step::new("Balancé", 8, 3, groove);
pub const SNAP: Step = Step::new("Claquements de doigts", 8, 1, snap);
pub const GRAPEVINE: Step = Step::new("Pas de vigne", 8, 3, grapevine);
pub const KPOP: Step = Step::new("Pas K-pop", 8, 3, kpop);
pub const CLAPS: Step = Step::new("Mains frappées", 8, 1, claps);
pub const DISCO: Step = Step::new("Disco", 8, 3, disco);
pub const COEUR: Step = Step::new("Cœur au-dessus", 8, 3, coeur);
pub const SHIMMY: Step = Step::new("Shimmy", 8, 1, shimmy);
pub const VOGUE: Step = Step::new("Vogue", 8, 1, vogue);
pub const DEUXTEMPS: Step = Step::new("Deux temps", 8, 3, deuxtemps);
pub const FIEVRE: Step = Step::new("Moulinet disco", 8, 3, fievre);
pub const HANCHES: Step = Step::new("Coups de hanches", 8, 1, hanches);
pub const HUSTLE: Step = Step::new("Hustle", 8, 3, hustle);
pub const TWIST: Step = Step::new("Twist", 8, 2, twist);
pub const LASSO: Step = Step::new("Lasso", 8, 1, lasso);
pub const LOCOMOTION: Step = Step::new("Petit train", 8, 2, locomotion);
pub const MACARENA: Step = Step::new("Macarena", 16, 2, macarena);
pub const BODYROLL: Step = Step::new("Ondulation", 8, 1, bodyroll);

fn groove(b: f32) -> Pose {
    Pose {
        x: 0.12 * s(b),
        y: 0.06 + 0.09 * h(b),
        hr: 0.14 * s(b),
        cr: -0.14 * s(b),
        cy: 0.3 * s(b),
        nr: 0.14 * s(b),
        lx: 0.35,
        ly: -0.42 + 0.28 * s(b),
        lz: 0.5,
        rx: 0.35,
        ry: -0.42 - 0.28 * s(b),
        rz: 0.5,
        ay: 0.1 * up(s(b)),
        by: 0.1 * up(-s(b)),
        ..REST
    }
}

fn snap(b: f32) -> Pose {
    Pose {
        x: 0.14 * s(b / 2.0),
        y: 0.06 + 0.07 * h(b),
        cr: -0.1 * s(b / 2.0),
        hr: 0.12 * s(b / 2.0),
        lx: 0.35,
        ly: 0.05 + 0.12 * q(b / 2.0),
        lz: 0.45,
        rx: 0.35,
        ry: 0.05 - 0.12 * q(b / 2.0),
        rz: 0.45,
        nr: 0.16 * s(b / 2.0),
        lh: 0.6 * h(b + 0.5),
        rh: 0.6 * h(b + 0.5),
        ax: 0.1 * up(-s(b / 2.0)),
        bx: 0.1 * up(s(b / 2.0)),
        ay: 0.1 * up(s(b / 2.0)),
        by: 0.1 * up(-s(b / 2.0)),
        ..REST
    }
}

fn grapevine(b: f32) -> Pose {
    Pose {
        gx: keys(b, &[-0.1, 0.12, 0.34, 0.34, 0.1, -0.12, -0.34, -0.34], 1.5),
        az: keys(b, &[0.0, -0.22, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.0, 0.0, -0.22, 0.0, 0.0], 2.2),
        ay: 0.16 * up(s(b)),
        by: 0.16 * up(-s(b)),
        y: 0.07 + 0.06 * h(b),
        lh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        rh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        ..arms(0.45, keys(b, &[-0.3, -0.3, -0.3, 0.5], 2.2), 0.4)
    }
}

fn kpop(b: f32) -> Pose {
    Pose {
        lx: keys(b + (0.0), &[0.2, 0.6, -0.35, 0.3, 0.45, -0.3, 0.7, 0.1], 3.6),
        ly: keys(b + (0.0), &[-0.2, 0.3, 0.25, 0.8, -0.4, -0.1, 0.1, 0.5], 3.6),
        lz: keys(b + (0.0), &[0.6, 0.3, 0.6, 0.1, 0.4, 0.6, 0.2, 0.5], 3.6),
        rx: keys(b + (4.0), &[0.2, 0.6, -0.35, 0.3, 0.45, -0.3, 0.7, 0.1], 3.6),
        ry: keys(b + (4.0), &[-0.2, 0.3, 0.25, 0.8, -0.4, -0.1, 0.1, 0.5], 3.6),
        rz: keys(b + (4.0), &[0.6, 0.3, 0.6, 0.1, 0.4, 0.6, 0.2, 0.5], 3.6),
        x: 0.16 * q(b / 2.0),
        y: 0.08 + 0.12 * h(b),
        hr: 0.18 * q(b / 2.0),
        cr: -0.14 * q(b / 2.0),
        cy: 0.2 * q(b),
        ay: 0.1 * up(q(b)),
        by: 0.1 * up(-q(b)),
        ax: 0.14,
        bx: 0.14,
        lh: 0.8 * h(b / 2.0),
        rh: 0.8 * h(b / 2.0),
        np: 0.12 * h(b),
        ..REST
    }
}

fn claps(b: f32) -> Pose {
    Pose {
        gx: 0.15 * s(b / 2.0),
        y: 0.05 + 0.09 * h(b),
        ay: 0.14 * up(s(b)),
        by: 0.14 * up(-s(b)),
        cr: 0.1 * s(b / 2.0),
        nr: 0.14 * s(b / 2.0),
        ..arms(lerp(0.35, -0.42, (h(b + 1.0)).powi(2)), 0.15 + 0.45 * (0.5 + 0.5 * s(b / 4.0)), 0.62)
    }
}

fn disco(b: f32) -> Pose {
    let u = (q(b) + 1.0) / 2.0;
    Pose {
        x: 0.12 * q(b),
        y: 0.05 + 0.09 * h(b),
        hr: 0.16 * q(b),
        cy: 0.35 * q(b),
        ny: 0.3 * q(b),
        lx: 0.3,
        ly: -0.35,
        lz: 0.2,
        rx: lerp(-0.45, 0.62, u),
        ry: lerp(-0.5, 0.78, u),
        rz: lerp(0.5, 0.2, u),
        bx: 0.15,
        ap: 0.0,
        bp: 0.4 * (1.0 - u),
        bt: 0.5,
        ..REST
    }
}

fn coeur(b: f32) -> Pose {
    let k = ease((wrap(b, 4.0) - 0.4) * 2.0) * (1.0 - ease((wrap(b, 4.0) - 3.3) * 2.0));
    Pose {
        x: 0.14 * s(b / 2.0),
        cr: 0.12 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        nr: 0.16 * s(b / 2.0),
        y: 0.06 + 0.07 * h(b),
        lh: 0.6,
        rh: 0.6,
        ..arms(lerp(0.5, -0.02, k), lerp(-0.2, 0.86, k), lerp(0.4, 0.22, k))
    }
}

fn shimmy(b: f32) -> Pose {
    Pose {
        cy: 0.3 * s(4.0 * b),
        cr: 0.08 * s(b / 2.0),
        cp: 0.16 + 0.14 * s(b / 2.0),
        y: 0.14 + 0.05 * h(b),
        x: 0.1 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        lh: 0.9,
        rh: 0.9,
        ..arms(0.6, -0.2, 0.3)
    }
}

fn vogue(b: f32) -> Pose {
    Pose {
        lx: keys(b, &[0.3, -0.2, 0.8, 0.35, -0.3, 0.1, 0.5, 0.9], 3.4),
        ly: keys(b, &[0.75, 0.35, 0.0, 0.5, 0.1, 0.9, -0.35, 0.2], 3.4),
        lz: keys(b, &[0.2, 0.6, 0.1, 0.45, 0.6, 0.1, -0.1, 0.0], 3.4),
        rx: keys(b, &[0.75, 0.35, 0.2, -0.4, -0.3, 0.85, 0.3, 0.9], 3.4),
        ry: keys(b, &[-0.1, 0.7, 0.8, -0.1, 0.5, 0.1, 0.8, 0.2], 3.4),
        rz: keys(b, &[0.1, 0.1, 0.1, 0.5, 0.5, 0.0, 0.1, 0.0], 3.4),
        lh: 0.9,
        rh: 0.9,
        cy: keys(b, &[0.3, -0.3, 0.0, 0.5, -0.5, 0.0, 0.4, -0.2], 3.0),
        hr: 0.2 * q(b / 2.0),
        x: 0.12 * q(b / 2.0),
        ny: keys(b, &[-0.3, 0.3, 0.0, -0.6, 0.6, 0.0, -0.4, 0.3], 3.0),
        y: keys(b, &[0.06, 0.1, 0.06, 0.2, 0.2, 0.04, 0.1, 0.06], 2.0),
        bx: 0.15,
        bp: 0.3,
        ..REST
    }
}

fn deuxtemps(b: f32) -> Pose {
    Pose {
        gx: 0.22 * s(b / 2.0),
        y: 0.06 + 0.08 * h(b),
        ax: 0.18 * up(-c(b / 2.0)),
        bx: 0.18 * up(c(b / 2.0)),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        cr: -0.12 * s(b / 2.0),
        np: 0.1 * h(b),
        ..arms(0.4, -0.25 + 0.2 * h(b + 0.5), 0.5)
    }
}

fn fievre(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.08 * h(b),
        x: 0.08 * s(b / 2.0),
        hr: 0.1 * s(b),
        lx: -0.1 + 0.12 * c(2.0 * b),
        ly: -0.15 + 0.22 * s(2.0 * b),
        lz: 0.72,
        rx: -0.1 - 0.12 * c(2.0 * b),
        ry: -0.15 - 0.22 * s(2.0 * b),
        rz: 0.72 + 0.1 * c(2.0 * b),
        cy: 0.35 * s(b / 4.0),
        ny: 0.3 * s(b / 4.0),
        ..REST
    }
}

fn hanches(b: f32) -> Pose {
    Pose {
        x: 0.2 * q(b),
        hr: 0.3 * q(b),
        y: 0.1 + 0.05 * h(b),
        cr: -0.2 * q(b),
        lx: 0.2,
        ly: -0.42,
        lz: 0.12,
        rx: lerp(0.2, 0.4, h(b / 4.0)),
        ry: lerp(-0.42, 0.7, h(b / 4.0)),
        rz: 0.15,
        ax: 0.12,
        bx: 0.12,
        nr: 0.1 * q(b),
        rh: 0.8,
        ..REST
    }
}

fn hustle(b: f32) -> Pose {
    Pose {
        gz: 0.2 * keys(b, &[1.0, 0.5, 0.0, -0.5, -1.0, -0.5, 0.0, 0.5], 1.3),
        ay: 0.16 * up(s(b)),
        by: 0.16 * up(-s(b)),
        y: 0.07 + 0.06 * h(b),
        hr: 0.14 * s(b),
        lh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        rh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        gy: spin(b, 16.0, 3.0),
        ..arms(keys(b, &[0.3, 0.3, 0.3, -0.2], 2.0), keys(b, &[-0.4, -0.4, -0.4, 0.3], 2.0), 0.5)
    }
}

fn twist(b: f32) -> Pose {
    Pose {
        y: 0.16 + 0.14 * (0.5 + 0.5 * s(b / 4.0)),
        hy: 0.65 * s(b),
        cy: -0.5 * s(b),
        x: 0.06 * s(b),
        at: 0.25 + 0.6 * s(b),
        bt: 0.25 - 0.6 * s(b),
        ap: 0.25,
        bp: 0.25,
        lx: 0.35 + 0.3 * s(b),
        ly: -0.3,
        lz: 0.45,
        rx: 0.35 - 0.3 * s(b),
        ry: -0.3,
        rz: 0.45,
        cr: 0.12 * s(b / 4.0),
        ..REST
    }
}

fn lasso(b: f32) -> Pose {
    Pose {
        rx: 0.2 + 0.3 * c(b),
        ry: 0.88,
        rz: 0.3 * s(b),
        lx: 0.35,
        ly: -0.35,
        lz: 0.3,
        hr: 0.2 * s(b),
        hy: 0.2 * s(b),
        x: 0.1 * s(b),
        y: 0.14 + 0.07 * h(b),
        ax: 0.2,
        bx: 0.2,
        np: -0.1,
        cr: 0.08 * s(b / 2.0),
        rh: 0.0,
        ..REST
    }
}

fn locomotion(b: f32) -> Pose {
    Pose {
        lx: 0.25,
        ly: -0.3 + 0.22 * c(b),
        lz: 0.35 + 0.25 * s(b),
        rx: 0.25,
        ry: -0.3 + 0.22 * c(b + 1.0),
        rz: 0.35 + 0.25 * s(b + 1.0),
        gx: 0.3 * tri(b / 8.0),
        ay: 0.2 * up(s(b)),
        by: 0.2 * up(-s(b)),
        y: 0.12 + 0.06 * h(b),
        cp: 0.14,
        gy: 0.5 * tri(b / 8.0),
        lh: 0.0,
        rh: 0.0,
        ..REST
    }
}

fn macarena(b: f32) -> Pose {
    Pose {
        y: 0.06 + 0.05 * h(b),
        hr: 0.16 * s(b),
        hy: 0.2 * s(b),
        lx: keys(
            b / 1.0,
            &[0.1, 0.1, 0.1, 0.1, -0.6, -0.6, 0.35, 0.35, -0.4, -0.4, 0.3, 0.3, 0.3, 0.3, 0.3, 0.3],
            2.2,
        ),
        ly: keys(
            b,
            &[-0.7, 0.0, 0.0, 0.0, 0.0, 0.05, 0.7, 0.7, -0.5, -0.5, -0.7, -0.7, -0.6, -0.6, -0.6, -0.6],
            2.2,
        ),
        lz: keys(
            b,
            &[0.2, 0.9, 0.9, 0.9, 0.55, 0.55, -0.05, -0.05, 0.5, 0.5, -0.25, -0.25, 0.2, 0.2, 0.2, 0.2],
            2.2,
        ),
        rx: keys(
            b,
            &[0.1, 0.1, 0.1, 0.1, 0.1, -0.6, -0.6, 0.35, 0.35, -0.4, -0.4, 0.3, 0.3, 0.3, 0.3, 0.3],
            2.2,
        ),
        ry: keys(
            b,
            &[0.0, 0.0, 0.0, 0.0, 0.0, 0.05, 0.05, 0.7, 0.7, -0.5, -0.5, -0.7, -0.6, -0.6, -0.6, -0.6],
            2.2,
        ),
        rz: keys(
            b,
            &[0.9, 0.9, 0.9, 0.9, 0.9, 0.55, 0.55, -0.05, -0.05, 0.5, 0.5, -0.25, 0.2, 0.2, 0.2, 0.2],
            2.2,
        ),
        ..REST
    }
}

fn bodyroll(b: f32) -> Pose {
    Pose {
        cp: 0.32 * s(b / 1.0),
        z: -0.16 * s(b - 0.45),
        np: 0.3 * s(b + 0.5),
        hp: -0.28 * s(b - 0.45),
        y: 0.14 + 0.08 * c(b),
        ..arms(0.35, -0.55 + 0.1 * s(b), 0.3)
    }
}
