//! Accueil : salutation, fonds et tuile partagés avec les cartes (la page
//! elle-même est dans `pages`).

use super::{theme, widgets};
use crate::api::Collection;
use crate::app::Action;
use egui::{Align2, Color32, CornerRadius, FontId, Sense, Ui, Vec2};

/// Salutation selon l'heure locale.
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Bonjour",
        12..=17 => "Bon après-midi",
        _ => "Bonsoir",
    }
}

/// Fond clair et translucide des cartes de l'accueil.
pub fn tile_fill(t: f32) -> Color32 {
    widgets::mix(Color32::from_white_alpha(12), Color32::from_white_alpha(22), t)
}

/// Carré violet avec un cœur : la playlist « Titres aimés ».
pub fn liked_tile(ui: &mut Ui, side: f32, radius: impl Into<CornerRadius>) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, radius, theme::ACCENT);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        theme::icon::HEART,
        FontId::new(side * 0.42, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
        theme::ON_ACCENT,
    );
}

pub fn open_action(c: Collection) -> Action {
    match c {
        Collection::Playlist(p) => Action::OpenPlaylist(p),
        Collection::Album(a) => Action::OpenAlbum(a),
        Collection::Artist(a) => Action::OpenArtist(a),
    }
}

#[cfg(test)]
mod tests {
    use super::greeting;

    #[test]
    fn greeting_follows_the_hour() {
        assert_eq!(greeting(4), "Bonsoir");
        assert_eq!(greeting(5), "Bonjour");
        assert_eq!(greeting(11), "Bonjour");
        assert_eq!(greeting(12), "Bon après-midi");
        assert_eq!(greeting(17), "Bon après-midi");
        assert_eq!(greeting(18), "Bonsoir");
        assert_eq!(greeting(23), "Bonsoir");
    }
}
