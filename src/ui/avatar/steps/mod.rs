//! Les pas de danse, rangés par style : chacun donne une pose pour un instant
//! `b`, compté en battements, et ne dit que ce qui change de la pose de repos.

pub mod afro;
pub mod calm;
pub mod classical;
pub mod electro;
pub mod hiphop;
pub mod holds;
pub mod latin;
pub mod pop;
pub mod rock;
pub mod swing;
pub mod world;
use super::pose::Pose;
use crate::avatar::Style;

/// Un pas, son nom affiché, et comment le placer dans une chorégraphie.
pub struct Step {
    pub name: &'static str,
    /// Durée d'une phrase, en temps.
    pub beats: u32,
    /// De 0 (posé) à 3 (à fond).
    pub energy: i32,
    /// Dansé au sol : seulement en solo, jamais mélangé.
    pub floor: bool,
    /// Temps pour y entrer depuis le pas précédent.
    pub blend: f32,
    pose: fn(f32) -> Pose,
}

impl Step {
    const fn new(name: &'static str, beats: u32, energy: i32, pose: fn(f32) -> Pose) -> Self {
        Self { name, beats, energy, floor: false, blend: 0.9, pose }
    }
    const fn floor(self, blend: f32) -> Self {
        Self { floor: true, blend, ..self }
    }
    pub fn at(&self, b: f32) -> Pose {
        (self.pose)(b)
    }
}

/// Les pas d'un style.
pub fn of(style: Style) -> &'static [Step] {
    match style {
        Style::Pop => pop::STEPS,
        Style::Electro => electro::STEPS,
        Style::HipHop => hiphop::STEPS,
        Style::Rock => rock::STEPS,
        Style::Latin => latin::STEPS,
        Style::Afro => afro::STEPS,
        Style::Swing => swing::STEPS,
        Style::World => world::STEPS,
        Style::Classical => classical::STEPS,
        Style::Calm => calm::STEPS,
    }
}
