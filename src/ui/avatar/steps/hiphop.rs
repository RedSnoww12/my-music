//! Hip-hop : debout, breakdance et popping.

use super::Step;
use crate::ui::avatar::pose::{Pose, REST, arms, c, h, hit, keys, q, s, up, wrap};
use crate::ui::avatar::space::{ease, lerp};
use std::f32::consts::PI;

pub const STEPS: &[Step] = &[
    BOUNCE, SMURF, CABBAGE, ROGER, RUNNING, LOCK, DAB, TOPROCK, SIXSTEP, HEADSPIN, SIGNE, MILLY, WHIP, NAE,
    POPPING, TUTTING, VAGUE, ROBOT, KRUMP, WINDMILL, FREEZE, HEELTOE, MOONWALK, SHOOT,
];

pub const BOUNCE: Step = Step::new("Bounce", 8, 1, bounce);
pub const SMURF: Step = Step::new("Smurf", 8, 2, smurf);
pub const CABBAGE: Step = Step::new("Cabbage patch", 8, 2, cabbage);
pub const ROGER: Step = Step::new("Roger rabbit", 8, 2, roger);
pub const RUNNING: Step = Step::new("Running man", 8, 3, running);
pub const LOCK: Step = Step::new("Locking", 8, 2, lock);
pub const DAB: Step = Step::new("Dab", 8, 1, dab);
pub const TOPROCK: Step = Step::new("Toprock", 8, 3, toprock);
pub const SIXSTEP: Step = Step::new("Six-step", 8, 3, sixstep).floor(1.5);
pub const HEADSPIN: Step = Step::new("Headspin", 8, 3, headspin).floor(2.0);
pub const SIGNE: Step = Step::new("Salut au public", 8, 1, signe);
pub const MILLY: Step = Step::new("Milly rock", 8, 3, milly);
pub const WHIP: Step = Step::new("Whip", 8, 3, whip);
pub const NAE: Step = Step::new("Nae nae", 8, 3, nae);
pub const POPPING: Step = Step::new("Popping", 8, 2, popping);
pub const TUTTING: Step = Step::new("Tutting", 8, 2, tutting);
pub const VAGUE: Step = Step::new("Vague", 8, 1, vague);
pub const ROBOT: Step = Step::new("Robot", 8, 2, robot);
pub const KRUMP: Step = Step::new("Krump", 8, 3, krump);
pub const WINDMILL: Step = Step::new("Coupole", 8, 3, windmill).floor(2.0);
pub const FREEZE: Step = Step::new("Freeze renversé", 8, 1, freeze).floor(2.0);
pub const HEELTOE: Step = Step::new("Talon-pointe", 8, 2, heeltoe);
pub const MOONWALK: Step = Step::new("Moonwalk", 8, 2, moonwalk);
pub const SHOOT: Step = Step::new("Shoot", 8, 3, shoot);

fn bounce(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.16 * h(b),
        cp: 0.12 * h(b),
        np: 0.26 * h(b),
        x: 0.09 * s(b / 2.0),
        cr: 0.12 * s(b / 2.0),
        lx: 0.4,
        ly: -0.3 + 0.12 * h(b),
        lz: 0.45,
        rx: 0.4,
        ry: 0.1 + 0.35 * h(b),
        rz: 0.5,
        ax: 0.14,
        bx: 0.14,
        ..REST
    }
}

fn smurf(b: f32) -> Pose {
    Pose {
        lx: 0.2 + 0.3 * s(b),
        ly: -0.15 + 0.25 * s(b),
        lz: 0.55,
        rx: 0.2 - 0.3 * s(b),
        ry: -0.15 + 0.25 * s(b),
        rz: 0.55,
        cr: 0.14 * s(b),
        x: 0.12 * s(b),
        y: 0.14 + 0.08 * h(b),
        cp: 0.1,
        nr: 0.1 * s(b),
        lh: 0.4,
        rh: 0.4,
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        ..REST
    }
}

fn cabbage(b: f32) -> Pose {
    Pose {
        lx: -0.05 + 0.3 * c(b),
        ly: -0.2,
        lz: 0.5 + 0.22 * s(b),
        rx: -0.05 - 0.3 * c(b),
        ry: -0.2,
        rz: 0.5 + 0.22 * s(b),
        x: 0.12 * c(b),
        y: 0.12 + 0.07 * h(b),
        cy: -0.3 * c(b),
        hr: 0.1 * c(b),
        cp: 0.12,
        lh: 0.0,
        rh: 0.0,
        ax: 0.12,
        bx: 0.12,
        ..REST
    }
}

fn roger(b: f32) -> Pose {
    Pose {
        az: -0.34 * up(s(b)),
        ax: -0.14 * up(s(b)),
        ay: 0.3 * up(s(b)),
        bz: -0.34 * up(-s(b)),
        bx: -0.14 * up(-s(b)),
        by: 0.3 * up(-s(b)),
        j: 0.04 * (1.0 - h(b)),
        y: 0.1 + 0.08 * h(b),
        cp: lerp(0.2, -0.08, h(b)),
        lh: 0.0,
        rh: 0.0,
        ..arms(0.5, -0.1 + 0.2 * h(b), lerp(0.5, -0.2, h(b)))
    }
}

fn running(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.07 * h(b),
        j: 0.04 * (1.0 - h(b)),
        ay: 0.5 * up(s(b)),
        az: 0.28 * s(b + 0.3),
        by: 0.5 * up(-s(b)),
        bz: -0.28 * s(b + 0.3),
        lx: 0.22,
        ly: -0.35,
        lz: 0.25 - 0.5 * s(b),
        rx: 0.22,
        ry: -0.35,
        rz: 0.25 + 0.5 * s(b),
        cp: 0.12,
        gy: 0.6,
        ..REST
    }
}

fn lock(b: f32) -> Pose {
    Pose {
        lx: keys(b, &[0.35, 0.35, 0.5, -0.2], 4.0),
        ly: keys(b, &[-0.4, 0.75, -0.15, -0.1], 4.0),
        lz: keys(b, &[0.4, 0.2, 0.3, 0.6], 4.0),
        rx: keys(b, &[0.35, 0.35, 0.5, 0.8], 4.0),
        ry: keys(b, &[-0.4, 0.75, -0.15, 0.25], 4.0),
        rz: keys(b, &[0.4, 0.2, 0.3, 0.4], 4.0),
        cp: keys(b, &[0.35, -0.1, 0.3, 0.0], 4.0),
        y: keys(b, &[0.24, 0.04, 0.2, 0.08], 4.0),
        ay: keys(b, &[0.0, 0.0, 0.0, 0.3], 3.0),
        np: keys(b, &[0.2, -0.1, 0.1, 0.0], 4.0),
        ny: keys(b, &[0.0, 0.0, 0.0, 0.6], 4.0),
        lh: 0.0,
        rh: keys(b, &[0.0, 0.8, 0.0, 0.3], 4.0),
        ax: 0.14,
        bx: 0.14,
        ..REST
    }
}

fn dab(b: f32) -> Pose {
    let g = wrap(b, 8.0) < 4.0;
    let k = ease((wrap(b, 4.0) - 1.6) * 4.0) * (1.0 - ease((wrap(b, 4.0) - 3.4) * 3.0));
    let o = super::pop::GROOVE.at(b);
    Pose {
        lx: lerp(o.lx, if g { 0.8 } else { -0.55 }, k),
        ly: lerp(o.ly, if g { 0.62 } else { 0.35 }, k),
        lz: lerp(o.lz, if g { 0.1 } else { 0.62 }, k),
        rx: lerp(o.rx, if g { -0.55 } else { 0.8 }, k),
        ry: lerp(o.ry, if g { 0.35 } else { 0.62 }, k),
        rz: lerp(o.rz, if g { 0.62 } else { 0.1 }, k),
        np: 0.55 * k,
        ny: (if g { -0.6 } else { 0.6 }) * k,
        cr: (if g { 0.22 } else { -0.22 }) * k,
        y: 0.08 + 0.1 * k,
        ..o
    }
}

fn toprock(b: f32) -> Pose {
    Pose {
        y: 0.1 + 0.07 * h(b),
        gy: 0.35 * q(b / 2.0),
        az: 0.4 * up(s(b / 2.0)),
        ax: -0.22 * up(s(b / 2.0)),
        ay: 0.15 * up(s(b)),
        bz: 0.4 * up(-s(b / 2.0)),
        bx: -0.22 * up(-s(b / 2.0)),
        by: 0.15 * up(-s(b)),
        lx: lerp(-0.35, 0.75, 0.5 + 0.5 * c(b)),
        rx: lerp(-0.35, 0.75, 0.5 + 0.5 * c(b)),
        ly: -0.1,
        ry: -0.2,
        lz: 0.45,
        rz: 0.55,
        cp: 0.16,
        ..REST
    }
}

fn sixstep(b: f32) -> Pose {
    let k = b * 2.0;
    let w = 2.0 * PI * k / 6.0;
    Pose {
        y: 0.55,
        cp: 0.5,
        gy: 0.35 * s(k / 6.0),
        lx: 0.35 + 0.2 * (w).cos(),
        ly: -0.95,
        lz: 0.35,
        rx: 0.35 - 0.2 * (w).cos(),
        ry: -0.95,
        rz: 0.35,
        ax: 0.35 * up((w).cos()),
        az: 0.5 * (w).sin(),
        ay: 0.04,
        bx: 0.35 * up(-(w).cos()),
        bz: 0.5 * (w + PI).sin(),
        by: 0.04,
        x: 0.12 * (w).cos(),
        np: -0.35,
        lh: 1.0,
        rh: 1.0,
        ..REST
    }
}

fn headspin(b: f32) -> Pose {
    Pose {
        inv: 1.0,
        gr: PI,
        gy: b * PI * 0.75,
        y: 0.0,
        ax: 0.55 + 0.2 * s(b / 2.0),
        bx: 0.55 - 0.2 * s(b / 2.0),
        ay: 0.12,
        by: 0.12,
        az: 0.3 * s(b / 2.0),
        bz: -0.3 * s(b / 2.0),
        ..arms(0.62, 0.75, 0.35)
    }
}

fn signe(b: f32) -> Pose {
    Pose {
        rx: 0.4 + 0.18 * s(b),
        ry: 0.82,
        rz: 0.15,
        lx: 0.25,
        ly: -0.45,
        lz: 0.2,
        y: 0.1 + 0.09 * h(b),
        x: 0.1 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        rh: 1.0,
        nr: 0.1 * s(b / 2.0),
        np: -0.06,
        cr: 0.06 * s(b),
        ..REST
    }
}

fn milly(b: f32) -> Pose {
    let k = ease(0.5 + 2.0 * c(b / 2.0));
    Pose {
        lx: lerp(0.35, 0.5 + 0.3 * s(2.0 * b), k),
        ly: lerp(-0.5, 0.1 + 0.2 * c(2.0 * b), k),
        lz: 0.45,
        rx: lerp(0.5 + 0.3 * s(2.0 * b), 0.35, k),
        ry: lerp(0.1 + 0.2 * c(2.0 * b), -0.5, k),
        rz: 0.45,
        x: 0.16 * c(b / 2.0),
        cr: 0.12 * c(b / 2.0),
        y: 0.1 + 0.1 * h(b),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        np: 0.1 * h(b),
        ..REST
    }
}

fn whip(b: f32) -> Pose {
    Pose {
        y: keys(b, &[0.14, 0.26, 0.14, 0.2], 3.0),
        rx: keys(b, &[0.2, -0.05, 0.2, 0.4], 3.0),
        ry: keys(b, &[-0.2, 0.2, -0.2, -0.3], 3.0),
        rz: keys(b, &[0.4, 0.8, 0.4, 0.4], 3.0),
        lx: keys(b, &[0.4, 0.4, 0.2, -0.05], 3.0),
        ly: keys(b, &[-0.3, -0.3, -0.2, 0.2], 3.0),
        lz: keys(b, &[0.4, 0.2, 0.4, 0.8], 3.0),
        cr: keys(b, &[0.0, -0.22, 0.0, 0.22], 3.0),
        ax: 0.24,
        bx: 0.24,
        cy: keys(b, &[0.0, 0.3, 0.0, -0.3], 3.0),
        lh: 0.0,
        rh: 0.0,
        np: 0.12 * h(b),
        ..REST
    }
}

fn nae(b: f32) -> Pose {
    Pose {
        rx: 0.22 + 0.14 * s(b),
        ry: 0.86,
        rz: 0.12,
        lx: 0.35,
        ly: -0.5,
        lz: 0.25,
        x: 0.16 * s(b),
        hr: 0.18 * s(b),
        cr: -0.14 * s(b),
        y: 0.2 + 0.08 * h(b),
        ax: 0.24,
        bx: 0.24,
        rh: 1.0,
        nr: 0.14 * s(b),
        ..REST
    }
}

fn popping(b: f32) -> Pose {
    Pose {
        cp: 0.14 * hit(b, 6.0),
        cr: keys(b, &[0.2, 0.0, -0.2, 0.0], 3.0) + 0.04 * hit(b, 8.0),
        lx: keys(b, &[0.8, 0.6, 0.3, 0.6], 2.5),
        ly: keys(b, &[0.1, -0.2, 0.3, -0.2], 2.5) + 0.08 * hit(b, 8.0),
        lz: 0.3,
        rx: keys(b, &[0.3, 0.6, 0.8, 0.6], 2.5),
        ry: keys(b, &[0.3, -0.2, 0.1, -0.2], 2.5) + 0.08 * hit(b, 8.0),
        rz: 0.3,
        y: 0.1 + 0.07 * hit(b, 6.0),
        x: 0.1 * keys(b, &[1.0, 0.0, -1.0, 0.0], 2.0),
        nr: 0.1 * hit(b, 7.0),
        lh: 0.9,
        rh: 0.9,
        ny: keys(b, &[-0.5, 0.0, 0.5, 0.0], 2.0),
        ..REST
    }
}

fn tutting(b: f32) -> Pose {
    Pose {
        lx: keys(b, &[0.3, -0.3, 0.3, 0.65, 0.0, -0.3, 0.5, 0.0], 5.0),
        ly: keys(b, &[0.2, 0.2, 0.75, 0.2, 0.2, 0.75, 0.0, -0.1], 5.0),
        lz: keys(b, &[0.55, 0.6, 0.2, 0.2, 0.6, 0.3, 0.5, 0.65], 5.0),
        rx: keys(b, &[0.3, 0.6, 0.3, -0.3, 0.0, 0.5, -0.3, 0.0], 5.0),
        ry: keys(b, &[0.2, 0.2, 0.75, 0.2, 0.35, 0.0, 0.4, 0.1], 5.0),
        rz: keys(b, &[0.55, 0.2, 0.2, 0.6, 0.6, 0.5, 0.5, 0.65], 5.0),
        ny: keys(b, &[0.0, -0.5, 0.0, 0.5, 0.0, 0.0, 0.4, 0.0], 5.0),
        y: 0.07 + 0.03 * h(b),
        cy: keys(b, &[0.0, 0.15, 0.0, -0.15], 5.0),
        lh: 1.0,
        rh: 1.0,
        ..REST
    }
}

fn vague(b: f32) -> Pose {
    Pose {
        lx: 0.86,
        ly: 0.4 * s(b),
        lz: 0.12 * c(b),
        rx: 0.86,
        ry: 0.4 * s(b - 0.9),
        rz: 0.12 * c(b - 0.9),
        cr: 0.18 * s(b - 0.45),
        nr: -0.15 * s(b - 0.45),
        x: 0.07 * s(b - 0.45),
        y: 0.09 + 0.05 * c(b),
        hr: -0.1 * s(b - 0.45),
        ax: 0.12,
        bx: 0.12,
        ..REST
    }
}

fn robot(b: f32) -> Pose {
    Pose {
        y: keys(b, &[0.04, 0.12, 0.04, 0.1], 6.0),
        cy: keys(b, &[0.5, 0.0, -0.5, 0.0], 6.0),
        ny: keys(b, &[-0.5, 0.5, 0.4, 0.0], 6.0),
        nr: keys(b, &[0.0, 0.2, 0.0, -0.2], 6.0),
        cr: keys(b, &[0.0, 0.15, 0.0, -0.15], 6.0),
        lx: keys(b, &[0.4, 0.4, 0.8, 0.4], 6.0),
        ly: keys(b, &[0.0, -0.5, 0.0, 0.5], 6.0),
        lz: keys(b, &[0.5, 0.5, 0.0, 0.1], 6.0),
        rx: keys(b, &[0.4, 0.8, 0.4, 0.4], 6.0),
        ry: keys(b, &[-0.5, 0.0, 0.5, -0.5], 6.0),
        rz: keys(b, &[0.5, 0.0, 0.1, 0.5], 6.0),
        ..REST
    }
}

fn krump(b: f32) -> Pose {
    Pose {
        y: 0.2 + 0.12 * h(b),
        cp: 0.2 + 0.25 * h(b),
        j: 0.04 * (1.0 - h(b)),
        ay: 0.32 * up(keys(b, &[1.0, 0.0, 0.0, 0.0], 2.2)),
        lx: keys(b, &[0.6, -0.2, 0.5, 0.3], 4.0),
        ly: keys(b, &[0.6, -0.4, -0.2, 0.3], 4.0),
        lz: keys(b, &[0.2, 0.7, 0.5, 0.6], 4.0),
        rx: keys(b, &[0.3, 0.6, -0.2, 0.5], 4.0),
        ry: keys(b, &[-0.3, 0.6, -0.4, 0.2], 4.0),
        rz: keys(b, &[0.6, 0.2, 0.7, 0.5], 4.0),
        ax: 0.28,
        bx: 0.28,
        np: -0.2 * h(b),
        cy: 0.3 * q(b),
        ..REST
    }
}

fn windmill(b: f32) -> Pose {
    Pose {
        gp: -1.35 + 0.25 * s(b / 1.0),
        gr: 0.5 * s(b + 0.5),
        j: -0.7,
        y: 0.0,
        gy: b * PI,
        ax: 0.55,
        bx: 0.55,
        ay: 0.35 + 0.3 * s(b),
        by: 0.35 - 0.3 * s(b),
        az: 0.35,
        bz: 0.35,
        np: 0.5,
        cp: 0.3,
        ..arms(0.1, -0.15, 0.55)
    }
}

fn freeze(b: f32) -> Pose {
    let k = ease(wrap(b, 8.0) * 1.2) * (1.0 - ease((wrap(b, 8.0) - 7.0) * 1.4));
    Pose {
        inv: 0.0,
        gr: 0.0,
        y: 0.5,
        ax: 0.0,
        ay: 0.0,
        az: 0.0,
        bx: 0.0,
        by: 0.0,
        bz: 0.0,
        gy: 0.0,
        cp: 0.6,
        np: -0.3,
        ..arms(0.3, -0.9, 0.45)
    }
    .mix(
        &Pose {
            inv: 1.0,
            gr: PI - 0.18,
            y: 0.0,
            lx: 0.5,
            ly: 0.78,
            lz: 0.35,
            rx: 0.62,
            ry: 0.7,
            rz: 0.3,
            ax: 0.5,
            ay: 0.15,
            az: 0.35,
            bx: 0.1,
            by: 0.6,
            bz: 0.25,
            gy: 0.3 + 0.04 * s(b),
            cp: 0.0,
            np: 0.0,
            ..arms(0.3, -0.9, 0.45)
        },
        k,
    )
}

fn heeltoe(b: f32) -> Pose {
    Pose {
        at: 0.25 + 0.6 * q(b),
        bt: 0.25 + 0.6 * q(b),
        ap: 0.35 * up(-q(b)),
        bp: 0.35 * up(-q(b)),
        ax: 0.08 * up(q(b)),
        bx: 0.08 * up(q(b)),
        ay: 0.12 * up(s(b / 2.0)),
        by: 0.12 * up(-s(b / 2.0)),
        y: 0.1 + 0.06 * h(b),
        lx: 0.4,
        ly: -0.35 + 0.12 * s(b),
        lz: 0.4,
        rx: 0.4,
        ry: -0.35 - 0.12 * s(b),
        rz: 0.4,
        cp: 0.12,
        gx: 0.1 * s(b / 4.0),
        ..REST
    }
}

fn moonwalk(b: f32) -> Pose {
    let t = wrap(b / 8.0, 2.0);
    let a = t < 1.0;
    Pose {
        gy: if a { 1.45 } else { -1.45 },
        gx: (if a { 1.0 } else { -1.0 }) * (0.5 - wrap(t, 1.0)),
        y: 0.07,
        az: 0.32 * s(b),
        bz: -0.32 * s(b),
        ap: 0.75 * up(s(b)),
        bp: 0.75 * up(-s(b)),
        lx: 0.15,
        ly: -0.8,
        lz: -0.3 * s(b),
        rx: 0.15,
        ry: -0.8,
        rz: 0.3 * s(b),
        np: 0.08 * h(b),
        cp: 0.06,
        ..REST
    }
}

fn shoot(b: f32) -> Pose {
    Pose {
        j: 0.12 * (1.0 - h(b)),
        y: 0.06 + 0.12 * h(b),
        by: 0.42 * up(s(b + 0.5)),
        bz: 0.5 * up(s(b + 0.5)),
        bx: 0.12,
        cp: -0.05,
        gx: 0.12 * s(b / 4.0),
        ..arms(0.45, -0.2 + 0.35 * (1.0 - h(b)), 0.3)
    }
}
