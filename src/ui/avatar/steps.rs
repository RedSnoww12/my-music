//! Les pas de danse : chacun donne une pose pour un instant `b`, compté en
//! battements. Il ne dit que ce qui change de la pose de repos.

use super::pose::{Pose, REST, c, h, hit, keys, q, s, spin, tri, up, wrap};
use super::space::{ease, lerp};
use std::f32::consts::PI;

/// Un pas et son nom affiché.
pub struct Step {
    pub id: &'static str,
    pub name: &'static str,
    pose: fn(f32) -> Pose,
}
impl Step {
    pub fn at(&self, b: f32) -> Pose {
        (self.pose)(b)
    }
}
const fn step(id: &'static str, name: &'static str, pose: fn(f32) -> Pose) -> Step {
    Step { id, name, pose }
}

pub const STEPS: &[Step] = &[
    step("groove", "Balancé", groove),
    step("snap", "Claquements de doigts", snap),
    step("grapevine", "Pas de vigne", grapevine),
    step("kpop", "Pas K-pop", kpop),
    step("claps", "Mains frappées", claps),
    step("disco", "Disco", disco),
    step("coeur", "Cœur au-dessus", coeur),
    step("shimmy", "Shimmy", shimmy),
    step("vogue", "Vogue", vogue),
    step("deuxtemps", "Deux temps", deuxtemps),
    step("fievre", "Moulinet disco", fievre),
    step("hanches", "Coups de hanches", hanches),
    step("hustle", "Hustle", hustle),
    step("twist", "Twist", twist),
    step("lasso", "Lasso", lasso),
    step("locomotion", "Petit train", locomotion),
    step("macarena", "Macarena", macarena),
    step("bodyroll", "Ondulation", bodyroll),
    step("liquide", "Mains liquides", liquide),
    step("drop", "Attente du drop", drop),
    step("shuffle", "Shuffle", shuffle),
    step("shapes", "Cutting shapes", shapes),
    step("etoile", "Sauts en étoile", etoile),
    step("tstep", "T-step", tstep),
    step("rave", "Poing levé", rave),
    step("tecktonik", "Tecktonik", tecktonik),
    step("jumpstyle", "Jumpstyle", jumpstyle),
    step("pompe", "Pompe à deux bras", pompe),
    step("hardstyle", "Coups de talon", hardstyle),
    step("hakken", "Hakken", hakken),
    step("bounce", "Bounce", bounce),
    step("smurf", "Smurf", smurf),
    step("cabbage", "Cabbage patch", cabbage),
    step("roger", "Roger rabbit", roger),
    step("running", "Running man", running),
    step("lock", "Locking", lock),
    step("dab", "Dab", dab),
    step("toprock", "Toprock", toprock),
    step("sixstep", "Six-step", sixstep),
    step("headspin", "Headspin", headspin),
    step("signe", "Salut au public", signe),
    step("milly", "Milly rock", milly),
    step("whip", "Whip", whip),
    step("nae", "Nae nae", nae),
    step("popping", "Popping", popping),
    step("tutting", "Tutting", tutting),
    step("vague", "Vague", vague),
    step("robot", "Robot", robot),
    step("krump", "Krump", krump),
    step("windmill", "Coupole", windmill),
    step("freeze", "Freeze renversé", freeze),
    step("heeltoe", "Talon-pointe", heeltoe),
    step("moonwalk", "Moonwalk", moonwalk),
    step("shoot", "Shoot", shoot),
    step("guitare", "Air guitar", guitare),
    step("headbang", "Headbang", headbang),
    step("cornes", "Cornes du diable", cornes),
    step("pogo", "Pogo", pogo),
    step("batterie", "Air batterie", batterie),
    step("moulin", "Moulinet de guitare", moulin),
    step("solo", "Solo à genoux", solo),
    step("piedsol", "Coups de pied", piedsol),
    step("helico", "Cheveux en hélice", helico),
    step("rocknroll", "Rock’n’roll", rocknroll),
    step("jive", "Jive", jive),
    step("boogie", "Boogie-woogie", boogie),
    step("bossa", "Bossa nova", bossa),
    step("salsa", "Salsa", salsa),
    step("mambo", "Mambo", mambo),
    step("chacha", "Cha-cha-cha", chacha),
    step("cumbia", "Cumbia", cumbia),
    step("samba", "Samba", samba),
    step("rumba", "Rumba", rumba),
    step("lambada", "Lambada", lambada),
    step("merengue", "Merengue", merengue),
    step("tango", "Tango", tango),
    step("paso", "Paso doble", paso),
    step("flamenco", "Flamenco", flamenco),
    step("bachata", "Bachata", bachata),
    step("reggaeton", "Reggaeton", reggaeton),
    step("zouk", "Zouk", zouk),
    step("amapiano", "Amapiano", amapiano),
    step("afro", "Afrobeat", afro),
    step("azonto", "Azonto", azonto),
    step("coupe", "Coupé-décalé", coupe),
    step("shaku", "Shaku shaku", shaku),
    step("zanku", "Zanku", zanku),
    step("kuduro", "Kuduro", kuduro),
    step("ndombolo", "Ndombolo", ndombolo),
    step("gwara", "Gwara gwara", gwara),
    step("skank", "Skank reggae", skank),
    step("dancehall", "Dancehall", dancehall),
    step("charleston", "Charleston", charleston),
    step("suzieq", "Suzie Q", suzieq),
    step("shorty", "Shorty George", shorty),
    step("mainsfolles", "Mains jazz", mainsfolles),
    step("lindy", "Lindy hop", lindy),
    step("claquettes", "Claquettes", claquettes),
    step("genoux", "Genoux croisés", genoux),
    step("camel", "Camel walk", camel),
    step("sirtaki", "Sirtaki", sirtaki),
    step("bollywood", "Bollywood", bollywood),
    step("bhangra", "Bhangra", bhangra),
    step("kazatchok", "Kazatchok", kazatchok),
    step("irlandaise", "Danse irlandaise", irlandaise),
    step("hula", "Hula", hula),
    step("haka", "Haka", haka),
    step("tarentelle", "Tarentelle", tarentelle),
    step("orientale", "Danse orientale", orientale),
    step("cancan", "Cancan", cancan),
    step("polka", "Polka", polka),
    step("andro", "An dro breton", andro),
    step("gigue", "Gigue", gigue),
    step("hora", "Hora", hora),
    step("dabke", "Dabké", dabke),
    step("country", "Danse en ligne", country),
    step("ginga", "Capoeira", ginga),
    step("odori", "Bon odori", odori),
    step("kathak", "Kathak", kathak),
    step("reverence", "Révérence", reverence),
    step("menuet", "Menuet", menuet),
    step("valse", "Valse", valse),
    step("ballet", "Bras de ballet", ballet),
    step("battement", "Grands battements", battement),
    step("pirouette", "Pirouette", pirouette),
    step("jete", "Grand jeté", jete),
    step("tournejete", "Tours chaînés", tournejete),
    step("arabesque", "Arabesque", arabesque),
    step("respire", "Respiration", respire),
    step("balancier", "Balancier", balancier),
    step("plumes", "Plumes", plumes),
    step("contemporain", "Contemporain", contemporain),
    step("spirale", "Spirale", spirale),
    step("taichi", "Tai-chi", taichi),
    step("slow", "Slow", slow),
    step("flotte", "Bras au vent", flotte),
];

/// Poses tenues, pour les accents et les finales.
pub const HOLDS: &[(&str, Pose)] = &[
    (
        "etoile",
        Pose {
            lx: 0.7,
            ly: 0.65,
            rx: 0.7,
            ry: 0.65,
            lz: 0.1,
            rz: 0.1,
            ax: 0.36,
            bx: 0.36,
            y: 0.05,
            lh: 1.0,
            rh: 1.0,
            np: -0.12,
            ..REST
        },
    ),
    (
        "ciel",
        Pose {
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
        },
    ),
    (
        "hanche",
        Pose {
            lx: 0.2,
            ly: -0.42,
            lz: 0.12,
            rx: 0.2,
            ry: -0.42,
            rz: 0.12,
            hr: 0.22,
            x: 0.18,
            cr: -0.12,
            y: 0.05,
            ax: 0.14,
            ap: 0.3,
            nr: 0.1,
            ..REST
        },
    ),
    (
        "croises",
        Pose {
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
        },
    ),
    (
        "genou",
        Pose {
            y: 0.52,
            az: 0.35,
            bz: -0.3,
            bp: 0.8,
            lx: 0.75,
            ly: 0.55,
            lz: 0.2,
            rx: 0.75,
            ry: 0.55,
            rz: 0.2,
            lh: 1.0,
            rh: 1.0,
            np: -0.15,
            ..REST
        },
    ),
    (
        "regard",
        Pose {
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
        },
    ),
    (
        "baisse",
        Pose {
            y: 0.34,
            cp: 0.75,
            np: 0.5,
            lx: 0.2,
            ly: -0.9,
            lz: 0.3,
            rx: 0.2,
            ry: -0.9,
            rz: 0.3,
            ax: 0.14,
            bx: 0.14,
            ..REST
        },
    ),
    (
        "bras",
        Pose {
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
        },
    ),
    (
        "guitare",
        Pose {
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
        },
    ),
    (
        "cambre",
        Pose {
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
        },
    ),
    (
        "salut",
        Pose {
            cp: 0.8,
            np: 0.4,
            y: 0.08,
            lx: 0.75,
            ly: -0.2,
            lz: -0.1,
            rx: 0.75,
            ry: -0.2,
            rz: -0.1,
            lh: 0.9,
            rh: 0.9,
            ..REST
        },
    ),
    (
        "coeur",
        Pose {
            lx: -0.04,
            ly: 0.9,
            lz: 0.2,
            rx: -0.04,
            ry: 0.9,
            rz: 0.2,
            lh: 0.6,
            rh: 0.6,
            hr: 0.14,
            x: 0.1,
            nr: 0.14,
            y: 0.05,
            ..REST
        },
    ),
    (
        "depart",
        Pose {
            y: 0.1,
            cp: 0.5,
            np: 0.55,
            lx: 0.15,
            ly: -0.9,
            lz: 0.25,
            rx: 0.15,
            ry: -0.9,
            rz: 0.25,
            ax: 0.06,
            bx: 0.06,
            ..REST
        },
    ),
];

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
        lx: 0.45,
        rx: 0.45,
        ly: keys(b, &[-0.3, -0.3, -0.3, 0.5], 2.2),
        ry: keys(b, &[-0.3, -0.3, -0.3, 0.5], 2.2),
        lz: 0.4,
        rz: 0.4,
        y: 0.07 + 0.06 * h(b),
        lh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        rh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        ..REST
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
        lx: lerp(0.35, -0.42, (h(b + 1.0)).powi(2)),
        ly: 0.15 + 0.45 * (0.5 + 0.5 * s(b / 4.0)),
        lz: 0.62,
        rx: lerp(0.35, -0.42, (h(b + 1.0)).powi(2)),
        ry: 0.15 + 0.45 * (0.5 + 0.5 * s(b / 4.0)),
        rz: 0.62,
        gx: 0.15 * s(b / 2.0),
        y: 0.05 + 0.09 * h(b),
        ay: 0.14 * up(s(b)),
        by: 0.14 * up(-s(b)),
        cr: 0.1 * s(b / 2.0),
        nr: 0.14 * s(b / 2.0),
        ..REST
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
        lx: lerp(0.5, -0.02, k),
        ly: lerp(-0.2, 0.86, k),
        lz: lerp(0.4, 0.22, k),
        rx: lerp(0.5, -0.02, k),
        ry: lerp(-0.2, 0.86, k),
        rz: lerp(0.4, 0.22, k),
        x: 0.14 * s(b / 2.0),
        cr: 0.12 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        nr: 0.16 * s(b / 2.0),
        y: 0.06 + 0.07 * h(b),
        lh: 0.6,
        rh: 0.6,
        ..REST
    }
}
fn shimmy(b: f32) -> Pose {
    Pose {
        cy: 0.3 * s(4.0 * b),
        cr: 0.08 * s(b / 2.0),
        cp: 0.16 + 0.14 * s(b / 2.0),
        y: 0.14 + 0.05 * h(b),
        lx: 0.6,
        ly: -0.2,
        lz: 0.3,
        rx: 0.6,
        ry: -0.2,
        rz: 0.3,
        x: 0.1 * s(b / 2.0),
        hr: 0.1 * s(b / 2.0),
        lh: 0.9,
        rh: 0.9,
        ..REST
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
        lx: 0.4,
        ly: -0.25 + 0.2 * h(b + 0.5),
        lz: 0.5,
        rx: 0.4,
        ry: -0.25 + 0.2 * h(b + 0.5),
        rz: 0.5,
        np: 0.1 * h(b),
        ..REST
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
        lx: keys(b, &[0.3, 0.3, 0.3, -0.2], 2.0),
        ly: keys(b, &[-0.4, -0.4, -0.4, 0.3], 2.0),
        lz: 0.5,
        rx: keys(b, &[0.3, 0.3, 0.3, -0.2], 2.0),
        ry: keys(b, &[-0.4, -0.4, -0.4, 0.3], 2.0),
        rz: 0.5,
        lh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        rh: keys(b, &[0.0, 0.0, 0.0, 1.0], 2.2),
        gy: spin(b, 16.0, 3.0),
        ..REST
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
        lx: 0.35,
        ly: -0.55 + 0.1 * s(b),
        lz: 0.3,
        rx: 0.35,
        ry: -0.55 + 0.1 * s(b),
        rz: 0.3,
        ..REST
    }
}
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
        lx: 0.35,
        ly: lerp(-0.5, -0.1, u) + 0.1 * s(4.0 * b) * u,
        lz: 0.5,
        rx: 0.35,
        ry: lerp(-0.5, -0.1, u) + 0.1 * s(4.0 * b) * u,
        rz: 0.5,
        hr: 0.05 * s(2.0 * b),
        np: 0.25 * u,
        nr: 0.06 * s(4.0 * b) * u,
        ax: 0.2 * u,
        bx: 0.2 * u,
        lh: 0.0,
        rh: 0.0,
        ..REST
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
        lx: 0.5,
        ly: -0.35,
        lz: 0.2,
        rx: 0.5,
        ry: -0.35,
        rz: 0.2,
        gx: 0.15 * s(b / 4.0),
        ..REST
    }
}
fn etoile(b: f32) -> Pose {
    Pose {
        j: 0.26 * (1.0 - h(b)),
        ax: 0.42 * (1.0 - h(b)),
        bx: 0.42 * (1.0 - h(b)),
        y: 0.02 + 0.16 * h(b),
        lx: lerp(0.2, 0.75, 1.0 - h(b)),
        ly: lerp(-0.6, 0.62, 1.0 - h(b)),
        lz: 0.12,
        rx: lerp(0.2, 0.75, 1.0 - h(b)),
        ry: lerp(-0.6, 0.62, 1.0 - h(b)),
        rz: 0.12,
        lh: 1.0 - h(b),
        rh: 1.0 - h(b),
        ..REST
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
        lx: 0.35,
        ly: -0.5 + 0.2 * h(b),
        lz: 0.2,
        rx: 0.35,
        ry: -0.5 + 0.2 * h(b),
        rz: 0.2,
        cp: -0.06,
        gy: spin(b, 16.0, 2.0),
        ..REST
    }
}
fn pompe(b: f32) -> Pose {
    Pose {
        lx: 0.3,
        ly: lerp(0.3, 0.88, 1.0 - h(b)),
        lz: 0.25,
        rx: 0.3,
        ry: lerp(0.3, 0.88, 1.0 - h(b)),
        rz: 0.25,
        y: 0.05 + 0.16 * h(b),
        j: 0.05 * (1.0 - h(b)),
        np: 0.16 * h(b) - 0.15,
        ax: 0.12,
        bx: 0.12,
        cp: 0.1 * h(b),
        lh: 1.0,
        rh: 1.0,
        ..REST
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
        lx: 0.5,
        ly: -0.1 + 0.2 * h(b),
        lz: lerp(0.5, -0.2, h(b)),
        rx: 0.5,
        ry: -0.1 + 0.2 * h(b),
        rz: lerp(0.5, -0.2, h(b)),
        cp: lerp(0.2, -0.08, h(b)),
        lh: 0.0,
        rh: 0.0,
        ..REST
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
    let o = groove(b);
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
        lx: 0.62,
        ly: 0.75,
        lz: 0.35,
        rx: 0.62,
        ry: 0.75,
        rz: 0.35,
        ax: 0.55 + 0.2 * s(b / 2.0),
        bx: 0.55 - 0.2 * s(b / 2.0),
        ay: 0.12,
        by: 0.12,
        az: 0.3 * s(b / 2.0),
        bz: -0.3 * s(b / 2.0),
        ..REST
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
        lx: 0.1,
        ly: -0.15,
        lz: 0.55,
        rx: 0.1,
        ry: -0.15,
        rz: 0.55,
        np: 0.5,
        cp: 0.3,
        ..REST
    }
}
fn freeze(b: f32) -> Pose {
    let k = ease(wrap(b, 8.0) * 1.2) * (1.0 - ease((wrap(b, 8.0) - 7.0) * 1.4));
    Pose {
        inv: 0.0,
        gr: 0.0,
        y: 0.5,
        lx: 0.3,
        ly: -0.9,
        lz: 0.45,
        rx: 0.3,
        ry: -0.9,
        rz: 0.45,
        ax: 0.0,
        ay: 0.0,
        az: 0.0,
        bx: 0.0,
        by: 0.0,
        bz: 0.0,
        gy: 0.0,
        cp: 0.6,
        np: -0.3,
        ..REST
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
            ..REST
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
        lx: 0.45,
        ly: -0.2 + 0.35 * (1.0 - h(b)),
        lz: 0.3,
        rx: 0.45,
        ry: -0.2 + 0.35 * (1.0 - h(b)),
        rz: 0.3,
        cp: -0.05,
        gx: 0.12 * s(b / 4.0),
        ..REST
    }
}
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
        lx: 0.35,
        ly: -0.45,
        lz: 0.4,
        rx: 0.35,
        ry: -0.45,
        rz: 0.4,
        nr: 0.12 * s(b / 4.0),
        ..REST
    }
}
fn cornes(b: f32) -> Pose {
    Pose {
        lx: 0.34,
        ly: 0.62 + 0.25 * (1.0 - h(b)),
        lz: 0.2,
        rx: 0.34,
        ry: 0.62 + 0.25 * (1.0 - h(b)),
        rz: 0.2,
        y: 0.1 + 0.1 * h(b),
        np: 0.4 * h(b) - 0.1,
        cp: 0.18 * h(b),
        ax: 0.25,
        bx: 0.25,
        hr: 0.08 * s(b),
        ..REST
    }
}
fn pogo(b: f32) -> Pose {
    Pose {
        j: 0.34 * (1.0 - h(b)),
        y: 0.02 + 0.2 * h(b),
        lx: 0.28,
        ly: -0.4 + 0.35 * (1.0 - h(b)),
        lz: 0.25,
        rx: 0.28,
        ry: -0.4 + 0.35 * (1.0 - h(b)),
        rz: 0.25,
        ap: 0.5 * (1.0 - h(b)),
        bp: 0.5 * (1.0 - h(b)),
        gy: 0.45 * s(b / 4.0),
        nr: 0.16 * s(b / 2.0),
        ..REST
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
        lx: 0.4,
        ly: -0.2,
        lz: 0.35,
        rx: 0.4,
        ry: -0.2,
        rz: 0.35,
        cp: keys(b, &[-0.16, 0.1, -0.16, 0.1], 2.2),
        lh: 0.0,
        rh: 0.0,
        cy: 0.3 * q(b / 2.0),
        ..REST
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
        lx: 0.25,
        ly: -0.75,
        lz: 0.4,
        rx: 0.25,
        ry: -0.75,
        rz: 0.4,
        hr: 0.05 * s(b),
        ..REST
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
        lx: 0.42,
        ly: -0.2,
        lz: 0.48,
        rx: 0.42,
        ry: -0.2,
        rz: 0.48,
        gy: b * PI / 16.0,
        ..REST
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
        lx: -0.1,
        ly: 0.0,
        lz: 0.55,
        rx: -0.1,
        ry: 0.0,
        rz: 0.55,
        gy: 0.4 * s(b / 8.0),
        ay: 0.06 * up(s(b / 1.0)),
        by: 0.06 * up(-s(b / 1.0)),
        ..REST
    }
}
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
        lx: 0.5,
        ly: -0.25,
        lz: 0.35,
        rx: 0.5,
        ry: -0.25,
        rz: 0.35,
        lh: 0.0,
        rh: 0.0,
        nr: 0.08 * s(b),
        ..REST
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
        lx: -0.1,
        ly: -0.15,
        lz: 0.6,
        rx: -0.1,
        ry: -0.15,
        rz: 0.6,
        hy: 0.3 * q(b),
        lh: 0.0,
        rh: 0.0,
        ..REST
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
        lx: 0.65,
        ly: 0.35 + 0.15 * s(b / 2.0),
        lz: 0.35,
        rx: 0.65,
        ry: 0.35 + 0.15 * s(b / 2.0),
        rz: 0.35,
        lh: 0.75 + 0.25 * s(6.0 * b),
        rh: 0.75 + 0.25 * s(6.0 * b + 1.0),
        y: 0.12 + 0.07 * h(b),
        gx: 0.2 * s(b / 4.0),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        cr: 0.12 * s(b / 2.0),
        np: -0.08,
        hr: 0.1 * s(b),
        ..REST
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
        lx: 0.5,
        ly: -0.3 + 0.12 * s(b),
        lz: 0.3,
        rx: 0.5,
        ry: -0.3 + 0.12 * s(b),
        rz: 0.3,
        gx: 0.22 * s(b / 4.0),
        cr: 0.12 * s(b / 4.0),
        ..REST
    }
}
fn genoux(b: f32) -> Pose {
    Pose {
        y: 0.32 + 0.05 * h(b),
        ax: 0.2 * s(b),
        bx: 0.2 * s(b),
        cp: 0.5,
        lx: lerp(-0.35, 0.15, 0.5 + 0.5 * s(b)),
        rx: lerp(-0.35, 0.15, 0.5 + 0.5 * s(b)),
        ly: -0.75,
        ry: -0.75,
        lz: 0.5,
        rz: 0.5,
        np: -0.4,
        at: 0.25 - 0.4 * s(b),
        bt: 0.25 - 0.4 * s(b),
        ..REST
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
fn sirtaki(b: f32) -> Pose {
    Pose {
        lx: 0.95,
        ly: 0.08,
        lz: 0.0,
        rx: 0.95,
        ry: 0.08,
        rz: 0.0,
        gx: 0.25 * s(b / 8.0),
        az: keys(b, &[0.0, 0.35, 0.0, 0.0], 2.2),
        ay: keys(b, &[0.0, 0.32, 0.0, 0.0], 2.2),
        ax: keys(b, &[0.0, -0.3, 0.0, 0.0], 2.2),
        bz: keys(b, &[0.0, 0.0, 0.0, 0.35], 2.2),
        by: keys(b, &[0.0, 0.0, 0.0, 0.32], 2.2),
        bx: keys(b, &[0.0, 0.0, 0.0, -0.3], 2.2),
        y: keys(b, &[0.2, 0.06, 0.2, 0.06], 2.2),
        cr: 0.06 * s(b / 2.0),
        ..REST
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
        lx: 0.5,
        ly: 0.68 + 0.2 * s(b),
        lz: 0.12,
        rx: 0.5,
        ry: 0.68 + 0.2 * s(b),
        rz: 0.12,
        cr: 0.14 * s(b),
        ay: 0.42 * up(s(b)),
        az: 0.18 * up(s(b)),
        by: 0.42 * up(-s(b)),
        bz: 0.18 * up(-s(b)),
        nr: 0.14 * s(b),
        ..REST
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
        lx: -0.42,
        ly: -0.08,
        lz: 0.45,
        rx: -0.42,
        ry: -0.08,
        rz: 0.45,
        cp: -0.08,
        ..REST
    }
}
fn irlandaise(b: f32) -> Pose {
    Pose {
        lx: 0.04,
        ly: -0.95,
        lz: 0.0,
        rx: 0.04,
        ry: -0.95,
        rz: 0.0,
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
        ..REST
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
        lx: 0.42,
        ly: -0.4 + 0.1 * h(b),
        lz: 0.4,
        rx: 0.42,
        ry: -0.4 + 0.1 * h(b),
        rz: 0.4,
        nr: 0.12 * s(b / 4.0),
        ..REST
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
        lx: 0.2,
        ly: -0.3 + 0.3 * s(b / 2.0),
        lz: 0.45 + 0.2 * c(b / 2.0),
        rx: 0.2,
        ry: -0.3 + 0.3 * s(b / 2.0),
        rz: 0.45 + 0.2 * c(b / 2.0),
        ay: 0.12 * up(s(b)),
        by: 0.12 * up(-s(b)),
        y: 0.06 + 0.05 * h(b),
        lh: 0.0,
        rh: 0.0,
        ..REST
    }
}
fn gigue(b: f32) -> Pose {
    Pose {
        lx: 0.18,
        ly: -0.45,
        lz: 0.05,
        rx: 0.18,
        ry: -0.45,
        rz: 0.05,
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
        ..REST
    }
}
fn hora(b: f32) -> Pose {
    Pose {
        lx: 0.85,
        ly: 0.2,
        lz: 0.05,
        rx: 0.85,
        ry: 0.2,
        rz: 0.05,
        gx: 0.3 * tri(b / 8.0),
        az: keys(b, &[0.0, 0.25, 0.0, 0.35], 2.2),
        ay: keys(b, &[0.0, 0.05, 0.0, 0.3], 2.2),
        bz: keys(b, &[0.2, 0.0, 0.35, 0.0], 2.2),
        by: keys(b, &[0.05, 0.0, 0.3, 0.0], 2.2),
        j: 0.05 * (1.0 - h(b)),
        y: 0.06 + 0.06 * h(b),
        ..REST
    }
}
fn dabke(b: f32) -> Pose {
    Pose {
        lx: 0.75,
        ly: -0.1,
        lz: 0.1,
        rx: 0.75,
        ry: -0.1,
        rz: 0.1,
        gx: 0.22 * tri(b / 8.0),
        az: keys(b, &[0.0, 0.25, 0.0, 0.0, 0.0, 0.4], 2.2),
        ay: keys(b, &[0.0, 0.1, 0.0, 0.0, 0.0, 0.35], 2.2),
        bz: keys(b, &[0.25, 0.0, 0.25, 0.0, 0.0, 0.0], 2.2),
        by: 0.1 * up(-s(b)),
        y: keys(b, &[0.08, 0.08, 0.08, 0.08, 0.08, 0.2], 2.2),
        j: 0.05 * (1.0 - h(b)),
        lh: 0.0,
        rh: 0.0,
        ..REST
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
        lx: 0.22,
        ly: -0.5,
        lz: 0.22,
        rx: 0.22,
        ry: -0.5,
        rz: 0.22,
        y: 0.08 + 0.05 * h(b),
        gy: PI / 2.0 * (b / 16.0).floor() + PI / 2.0 * ease(wrap(b, 16.0) - 15.0),
        np: 0.12 * h(b),
        ..REST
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
fn reverence(b: f32) -> Pose {
    let k = ease(wrap(b, 12.0) / 3.0) * (1.0 - ease((wrap(b, 12.0) - 7.0) / 4.0));
    Pose {
        y: 0.04 + 0.34 * k,
        bz: -0.5 * k,
        bp: 0.6 * k,
        cp: 0.45 * k,
        np: 0.35 * k,
        lx: lerp(0.3, 0.85, k),
        ly: lerp(-0.6, -0.1, k),
        lz: 0.1,
        rx: lerp(0.3, -0.1, k),
        ry: lerp(-0.6, -0.05, k),
        rz: lerp(0.2, 0.6, k),
        lh: 0.9,
        rh: 0.9,
        ..REST
    }
}
fn menuet(b: f32) -> Pose {
    Pose {
        y: 0.06 + 0.05 * s(b * 2.0 / 3.0),
        ay: 0.08 * up(s(b / 1.5)),
        by: 0.08 * up(-s(b / 1.5)),
        az: 0.18 * up(s(b / 3.0)),
        ap: 0.4 * up(s(b / 3.0)),
        bz: 0.18 * up(-s(b / 3.0)),
        bp: 0.4 * up(-s(b / 3.0)),
        lx: 0.5,
        ly: -0.15,
        lz: 0.35,
        rx: 0.45,
        ry: 0.4 + 0.1 * s(b / 3.0),
        rz: 0.4,
        nr: 0.1 * s(b / 3.0),
        gy: 0.6 * s(b / 12.0),
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}
fn valse(b: f32) -> Pose {
    Pose {
        gy: b * PI / 3.0,
        gx: 0.28 * s(b / 6.0),
        gz: 0.2 * c(b / 6.0),
        y: 0.06 - 0.05 * s(b * 2.0 / 3.0),
        j: 0.03 + 0.03 * s(b * 2.0 / 3.0),
        ap: 0.35 + 0.3 * s(b * 2.0 / 3.0),
        bp: 0.35 + 0.3 * s(b * 2.0 / 3.0),
        ay: 0.1 * up(s(b * 2.0 / 3.0)),
        by: 0.1 * up(-s(b * 2.0 / 3.0)),
        lx: 0.82,
        ly: 0.1,
        lz: 0.25,
        rx: 0.1,
        ry: -0.05,
        rz: 0.62,
        cr: 0.1 * s(b / 3.0),
        nr: -0.1 * s(b / 3.0),
        ..REST
    }
}
fn ballet(b: f32) -> Pose {
    let t = s(b / 6.0);
    let u = 0.5 + 0.5 * t;
    Pose {
        lx: lerp(0.12, 0.2, u) + 0.45 * s(u),
        ly: lerp(-0.8, 0.9, u),
        lz: 0.3,
        rx: lerp(0.12, 0.2, u) + 0.45 * s(u),
        ry: lerp(-0.8, 0.9, u),
        rz: 0.3,
        ap: 0.8 * u,
        bp: 0.8 * u,
        j: 0.06 * u,
        y: 0.14 * (1.0 - u),
        at: 0.9,
        bt: 0.9,
        ax: -0.05,
        bx: -0.05,
        np: -0.2 * u,
        cr: 0.08 * s(b / 3.0),
        ..REST
    }
}
fn battement(b: f32) -> Pose {
    let k = up((2.0 * PI * b / 6.0).sin());
    let g = up(-(2.0 * PI * b / 6.0).sin());
    Pose {
        az: 0.8 * k,
        ay: 0.95 * k,
        ap: 0.7 * k,
        bz: 0.8 * g,
        by: 0.95 * g,
        bp: 0.7 * g,
        lx: 0.82,
        ly: 0.15,
        lz: 0.15,
        rx: 0.82,
        ry: 0.15,
        rz: 0.15,
        y: 0.02,
        np: -0.06,
        at: 0.6,
        bt: 0.6,
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}
fn pirouette(b: f32) -> Pose {
    let m = wrap(b, 12.0);
    let k = ease((m - 3.0) / 1.2) * (1.0 - ease((m - 10.0) / 1.4));
    Pose {
        gy: 4.0 * PI * ((b / 12.0).floor() + ease((m - 3.6) / 6.0)),
        y: lerp(0.2, 0.0, k),
        j: 0.05 * k,
        ap: 0.8 * k,
        ay: 0.0,
        bx: -0.02 * k,
        by: 0.42 * k,
        bz: 0.12 * k,
        bt: 0.25 + 1.0 * k,
        at: 0.7,
        lx: lerp(0.8, -0.05, k),
        ly: lerp(0.1, -0.05, k),
        lz: lerp(0.2, 0.68, k),
        rx: lerp(0.5, -0.05, k),
        ry: lerp(0.2, -0.05, k),
        rz: lerp(0.5, 0.68, k),
        ..REST
    }
}
fn jete(b: f32) -> Pose {
    let m = wrap(b, 6.0);
    let k = ease((m - 2.0) * 1.4) * (1.0 - ease((m - 3.4) * 1.6));
    let w = if (b / 6.0).floor() % 2.0 != 0.0 { -1.0 } else { 1.0 };
    Pose {
        gy: 1.25 * w,
        gx: w * lerp(-0.34, 0.34, ease((m - 1.2) / 3.0)),
        j: 0.42 * k,
        y: lerp(0.2 * h(m / 1.5), 0.0, k),
        az: 0.85 * k,
        ay: 0.55 * k,
        ap: 0.7 * k,
        bz: -0.85 * k,
        by: 0.5 * k,
        bp: 0.9 * k,
        lx: lerp(0.35, 0.2, k),
        ly: lerp(-0.4, 0.75, k),
        lz: 0.4,
        rx: 0.8,
        ry: lerp(-0.3, 0.2, k),
        rz: -0.1,
        np: -0.15 * k,
        lh: 0.8,
        rh: 0.8,
        ..REST
    }
}
fn tournejete(b: f32) -> Pose {
    Pose {
        gy: b * PI * 2.0 / 3.0,
        gx: 0.36 * s(b / 6.0),
        ap: 0.8,
        bp: 0.8,
        y: 0.02,
        j: 0.02,
        lx: lerp(0.75, 0.05, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
        ly: 0.02,
        lz: lerp(0.2, 0.62, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
        rx: lerp(0.75, 0.05, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
        ry: 0.02,
        rz: lerp(0.2, 0.62, 0.5 + 0.5 * s(b * 2.0 / 3.0)),
        lh: 0.7,
        rh: 0.7,
        ..REST
    }
}
fn arabesque(b: f32) -> Pose {
    let k = ease(0.5 + 0.75 * s(b / 6.0));
    Pose {
        gy: 1.05,
        cp: 0.42 * k,
        hp: 0.35 * k,
        bz: -1.02 * k,
        by: 0.78 * k,
        bp: 1.1 * k,
        ap: 0.35 * k,
        y: 0.03,
        lx: 0.35 + 0.2 * k,
        ly: lerp(-0.5, 0.45, k),
        lz: lerp(0.3, 0.75, k),
        rx: lerp(0.3, 0.75, k),
        ry: lerp(-0.5, 0.15, k),
        rz: lerp(0.3, -0.2, k),
        np: -0.4 * k,
        ..REST
    }
}
fn respire(b: f32) -> Pose {
    Pose {
        lx: lerp(0.2, 0.45, 0.5 - 0.5 * c(b / 4.0)),
        ly: lerp(-0.75, 0.8, 0.5 - 0.5 * c(b / 4.0)),
        lz: 0.25,
        rx: lerp(0.2, 0.45, 0.5 - 0.5 * c(b / 4.0)),
        ry: lerp(-0.75, 0.8, 0.5 - 0.5 * c(b / 4.0)),
        rz: 0.25,
        y: 0.1 * (0.5 + 0.5 * c(b / 4.0)),
        cp: -0.1 * (0.5 - 0.5 * c(b / 4.0)),
        np: -0.2 * (0.5 - 0.5 * c(b / 4.0)),
        ap: 0.4 * (0.5 - 0.5 * c(b / 4.0)),
        bp: 0.4 * (0.5 - 0.5 * c(b / 4.0)),
        lh: 0.9,
        rh: 0.9,
        ..REST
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
        lx: -0.1,
        ly: -0.1,
        lz: 0.55,
        rx: -0.1,
        ry: -0.1,
        rz: 0.55,
        ay: 0.05 * up(s(b / 2.0)),
        by: 0.05 * up(-s(b / 2.0)),
        gy: 0.3 * s(b / 8.0),
        ..REST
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
