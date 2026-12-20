//! Réglages de l'avatar danseur, enregistrés avec la config : son apparence et
//! sa façon de danser. Le lecteur et la config s'en servent sans rien savoir du
//! dessin ; les noms affichés et les couleurs sont dans `ui::avatar`.

use serde::{Deserialize, Serialize};

/// Un choix parmi plusieurs.
macro_rules! choice {
    ($(#[$doc:meta])* $name:ident { $($item:ident),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($item),* }
    };
}
choice!(Body { Bubble, Cartoon, Slender });
choice!(Size { Slim, Medium, Large });
choice!(Render { Soft, Toon, Hologram, Pixel });
choice!(Hair { Short, Curls, Afro, Long, Bob, Bun, Ponytail, Braids, Locks, Mohawk, Shaved, Bald });
choice!(Top { Tee, Hoodie, Tank, Jacket });
choice!(Bottom { Trousers, Baggy, Shorts, Skirt });
choice!(Shoes { Sneakers, Boots });
choice!(Hat { None, Cap, Beanie });
choice!(
    /// Famille de pas.
    Style { Pop, Electro, HipHop, Rock, Latin, Afro, Swing, World, Classical, Calm }
);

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
