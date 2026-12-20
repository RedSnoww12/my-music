//! L'apparence choisie dans « Mon avatar », et ce qu'on y propose.

use super::show::Style;
use serde::{Deserialize, Serialize};

/// Un choix parmi plusieurs, avec le nom affiché de chacun.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($item:ident = $label:literal),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($item),* }
        impl $name {
            pub const ALL: &[(Self, &str)] = &[$((Self::$item, $label)),*];
        }
    };
}
choice!(Body { Bubble = "Bulle", Cartoon = "Cartoon", Slender = "Élancé" });
choice!(Size { Slim = "Fine", Medium = "Moyenne", Large = "Large" });
choice!(Render { Soft = "Doux", Toon = "Dessin animé", Hologram = "Hologramme", Pixel = "Pixel" });
choice!(Hair {
    Short = "Court",
    Curls = "Bouclé",
    Afro = "Afro",
    Long = "Long",
    Bob = "Carré",
    Bun = "Chignon",
    Ponytail = "Queue",
    Braids = "Nattes",
    Locks = "Locks",
    Mohawk = "Crête",
    Shaved = "Rasé",
    Bald = "Sans",
});
choice!(Top { Tee = "Tee-shirt", Hoodie = "Sweat", Tank = "Débardeur", Jacket = "Veste" });
choice!(Bottom { Trousers = "Pantalon", Baggy = "Baggy", Shorts = "Short", Skirt = "Jupe" });
choice!(Shoes { Sneakers = "Baskets", Boots = "Bottes" });
choice!(Hat { None = "Aucun", Cap = "Casquette", Beanie = "Bonnet" });

impl Render {
    pub fn hint(self) -> &'static str {
        match self {
            Self::Soft => "Volumes ronds et lumière douce, comme un jouet.",
            Self::Toon => "Aplats de couleur et contour sombre.",
            Self::Hologram => "Transparent et lumineux, assorti au mode hologramme.",
            Self::Pixel => "La même 3D affichée en gros carrés.",
        }
    }
}

type Palette = [(u32, &'static str)];
pub const SKINS: &Palette = &[
    (0xffe0c7, "Très claire"),
    (0xf3c19c, "Claire"),
    (0xd99a6c, "Dorée"),
    (0xb5734a, "Mate"),
    (0x85502f, "Brune"),
    (0x573420, "Foncée"),
];
pub const HAIRS: &Palette = &[
    (0x1f1a24, "Noir"),
    (0x4a2c1d, "Châtain foncé"),
    (0x8a5230, "Châtain"),
    (0xe0b060, "Blond"),
    (0xc8452f, "Roux"),
    (0xff7ac0, "Rose"),
    (0x7d6bff, "Violet"),
    (0x39c2c9, "Turquoise"),
    (0xe9e6f2, "Blanc"),
];
pub const CLOTHES: &Palette = &[
    (0xf4f2f8, "Blanc"),
    (0x2a2735, "Noir"),
    (0xa58bff, "Violet"),
    (0xff5f6d, "Rouge"),
    (0xff9d3c, "Orange"),
    (0xffd84d, "Jaune"),
    (0x3fc98b, "Vert"),
    (0x3b82f6, "Bleu"),
    (0xf27fc0, "Rose"),
];

pub const fn rgb(c: u32) -> [f32; 3] {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}
/// Couleur numéro `i` ; la première si la config en demande une inconnue.
pub fn color(palette: &Palette, i: u8) -> [f32; 3] {
    rgb(palette.get(usize::from(i)).unwrap_or(&palette[0]).0)
}

/// Apparence d'un danseur. Les couleurs sont des numéros dans les palettes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub body: Body,
    pub size: Size,
    pub render: Render,
    pub skin: u8,
    pub hair: Hair,
    pub hair_color: u8,
    pub top: Top,
    pub top_color: u8,
    pub bottom: Bottom,
    pub bottom_color: u8,
    pub shoes: Shoes,
    pub shoe_color: u8,
    pub hat: Hat,
    pub headphones: bool,
    pub glasses: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            body: Body::Slender,
            size: Size::Slim,
            render: Render::Toon,
            skin: 1,
            hair: Hair::Short,
            hair_color: 1,
            top: Top::Hoodie,
            top_color: 2,
            bottom: Bottom::Baggy,
            bottom_color: 1,
            shoes: Shoes::Sneakers,
            shoe_color: 3,
            hat: Hat::None,
            headphones: true,
            glasses: false,
        }
    }
}

impl Look {
    /// L'équipe : toi au centre, et deux autres dans la même tenue.
    pub fn crew(self) -> [Self; 3] {
        let alone = Self { hat: Hat::None, ..self };
        // Jamais la même coiffure que la tienne.
        let others = if matches!(self.hair, Hair::Ponytail | Hair::Locks) {
            [(2, Hair::Short, 0), (3, Hair::Braids, 1)]
        } else {
            [(4, Hair::Locks, 0), (0, Hair::Ponytail, 4)]
        };
        let [a, b] = others.map(|(skin, hair, hair_color)| Self { skin, hair, hair_color, ..alone });
        [self, a, b]
    }

    /// Une apparence au hasard ; le rendu choisi ne change pas.
    pub fn random(self, mut dice: impl FnMut(usize) -> usize) -> Self {
        macro_rules! any {
            ($all:expr) => {
                $all[dice($all.len())].0
            };
        }
        let mut out = Self {
            body: any!(Body::ALL),
            size: any!(Size::ALL),
            render: self.render,
            skin: dice(SKINS.len()) as u8,
            hair: any!(Hair::ALL),
            hair_color: dice(HAIRS.len()) as u8,
            top: any!(Top::ALL),
            top_color: dice(CLOTHES.len()) as u8,
            bottom: any!(Bottom::ALL),
            bottom_color: dice(CLOTHES.len()) as u8,
            shoes: any!(Shoes::ALL),
            shoe_color: dice(CLOTHES.len()) as u8,
            hat: [Hat::None, Hat::None, Hat::None, Hat::Cap, Hat::Beanie][dice(5)],
            headphones: dice(10) < 3,
            glasses: dice(10) < 3,
        };
        if out.bottom_color == out.top_color {
            out.bottom_color = (out.top_color + 1 + dice(CLOTHES.len() - 1) as u8) % CLOTHES.len() as u8;
        }
        out
    }
}

/// Réglages de la danse.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dance {
    pub trio: bool,
    /// De 0 (gestes nets) à 1 (gestes très souples).
    pub soft: f32,
    /// `None` : deviné au tempo et aux basses.
    pub style: Option<Style>,
}

impl Default for Dance {
    fn default() -> Self {
        Self { trio: true, soft: 0.68, style: None }
    }
}
