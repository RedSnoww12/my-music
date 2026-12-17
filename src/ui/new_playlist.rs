//! Petite fenêtre « Nouvelle playlist », au-dessus de la page ou de « En lecture ».

use super::theme::{self, size, weight};
use super::widgets::{self, Kind};
use crate::app::{Action, App};
use egui::{Ui, vec2};

/// Longueur maximale d'un nom de playlist sur YouTube.
const MAX_NAME: usize = 150;

/// À dessiner avant les pages : Échap ferme alors la fenêtre, pas ce qu'il y a dessous.
pub fn draw(app: &mut App, ui: &Ui, actions: &mut Vec<Action>) {
    let Some(form) = &mut app.new_playlist else { return };
    let frame = egui::Frame::new()
        .fill(theme::FLOATING)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .corner_radius(theme::RADIUS_XL)
        .inner_margin(egui::Margin::same(22));
    let modal = egui::Modal::new(egui::Id::unique("new_playlist")).frame(frame);
    let response = modal.show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(theme::text("Nouvelle playlist", size::TITLE, weight::BOLD).color(theme::TEXT));
        ui.add_space(4.0);
        let about = match &form.track {
            Some(t) => format!("Privée, avec « {} » dedans.", t.title),
            None => "Elle sera privée : toi seul la verras.".to_owned(),
        };
        let about = theme::text(about, size::BODY, weight::REGULAR).color(theme::MUTED);
        ui.add(egui::Label::new(about).truncate());
        ui.add_space(16.0);
        let mut submit = false;
        egui::Frame::new()
            .fill(theme::FIELD)
            .stroke(egui::Stroke::new(1.0, theme::BORDER))
            .corner_radius(theme::RADIUS_M)
            .inner_margin(egui::Margin::symmetric(14, 10))
            .show(ui, |ui| {
                let edit = ui.add_enabled(
                    !form.sending,
                    egui::TextEdit::singleline(&mut form.name)
                        .id(egui::Id::unique("new_playlist_name"))
                        .frame(egui::Frame::NONE)
                        .hint_text("Nom de la playlist")
                        .char_limit(MAX_NAME)
                        .desired_width(f32::INFINITY),
                );
                if std::mem::take(&mut form.focus) {
                    edit.request_focus();
                }
                submit = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
        if let Some(error) = form.error {
            ui.add_space(8.0);
            ui.label(theme::text(error, size::SMALL, weight::REGULAR).color(theme::DANGER));
        }
        ui.add_space(18.0);
        let ready = !form.sending && !form.name.trim().is_empty();
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), layout, |ui| {
            let label = if form.sending { "Création…" } else { "Créer" };
            submit |= widgets::button(ui, Kind::Primary, None, label, ready).clicked();
            ui.add_space(8.0);
            if widgets::button(ui, Kind::Ghost, None, "Annuler", true).clicked() {
                ui.close();
            }
        });
        if submit && ready {
            actions.push(Action::CreatePlaylist);
        } else if submit {
            // Entrée sans nom : le curseur reste dans le champ.
            form.focus = true;
        }
    });
    if response.should_close() {
        app.new_playlist = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{Action, App, View, tests::app};
    use egui::{Event, Key, Modifiers};

    /// Dessine une image avec ces événements et renvoie les actions demandées.
    fn frame(app: &mut App, events: Vec<Event>) -> Vec<Action> {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1120.0, 740.0));
        let input = egui::RawInput { screen_rect: Some(rect), events, ..Default::default() };
        let mut actions = Vec::new();
        let ctx = app.ctx.clone();
        ctx.run_ui(input, |ui| crate::ui::draw(app, ui, &mut actions)).textures_delta.clear();
        actions
    }

    fn key(key: Key) -> Vec<Event> {
        let press = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        vec![press(true), press(false)]
    }

    #[test]
    fn keyboard_names_creates_and_closes() {
        let (mut app, _rt) = app();
        crate::ui::theme::apply(&app.ctx);
        // La page Recherche vide réclame le curseur : il doit rester dans la fenêtre.
        for view in [View::Search, View::NowPlaying] {
            app.view = view;
            app.apply(Action::NewPlaylist(None));
            for _ in 0..3 {
                frame(&mut app, Vec::new());
            }
            frame(&mut app, vec![Event::Text("Maman".into())]);
            assert_eq!(app.new_playlist.as_ref().map(|f| f.name.as_str()), Some("Maman"));
            let actions = frame(&mut app, key(Key::Enter));
            assert!(matches!(actions.as_slice(), [Action::CreatePlaylist]), "{:?}", app.view);
            // Échap ferme la fenêtre, pas la page en dessous.
            assert!(frame(&mut app, key(Key::Escape)).is_empty());
            assert!(app.new_playlist.is_none());
        }
    }
}
