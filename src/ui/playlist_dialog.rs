//! Petite fenêtre qui crée, renomme ou supprime une playlist, au-dessus de la
//! page ou de « En lecture ».

use super::theme::{self, size, weight};
use super::widgets::{self, Kind};
use crate::app::{Action, App, Edit};
use egui::{Ui, vec2};

/// Longueur maximale d'un nom de playlist sur YouTube.
const MAX_NAME: usize = 150;

/// À dessiner avant les pages : Échap ferme alors la fenêtre, pas ce qu'il y a dessous.
pub fn draw(app: &mut App, ui: &Ui, actions: &mut Vec<Action>) {
    let Some(form) = &mut app.playlist_dialog else { return };
    let frame = egui::Frame::new()
        .fill(theme::FLOATING)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .corner_radius(theme::RADIUS_XL)
        .inner_margin(egui::Margin::same(22));
    let modal = egui::Modal::new(egui::Id::unique("playlist_dialog")).frame(frame);
    let response = modal.show(ui.ctx(), |ui| {
        ui.set_width(340.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let (title, about, submit_label, sending_label) = match &form.edit {
            Edit::Create(Some(t)) => {
                ("Nouvelle playlist", format!("Privée, avec « {} » dedans.", t.title), "Créer", "Création…")
            }
            Edit::Create(None) => {
                ("Nouvelle playlist", "Elle sera privée : toi seul la verras.".into(), "Créer", "Création…")
            }
            Edit::Rename(p) => {
                ("Renommer la playlist", format!("« {} »", p.title), "Renommer", "Changement…")
            }
            Edit::Delete(p) => {
                let about = format!("« {} » disparaîtra de ton compte YouTube Music, pour de bon.", p.title);
                ("Supprimer la playlist ?", about, "Supprimer", "Suppression…")
            }
        };
        let delete = matches!(form.edit, Edit::Delete(_));
        ui.label(theme::text(title, size::TITLE, weight::BOLD).color(theme::TEXT));
        ui.add_space(4.0);
        let about = theme::text(about, size::BODY, weight::REGULAR).color(theme::MUTED);
        let about = egui::Label::new(about);
        // Ce qui va être supprimé se lit en entier.
        ui.add(if delete { about.wrap() } else { about.truncate() });
        let mut submit = false;
        if !delete {
            ui.add_space(16.0);
            egui::Frame::new()
                .fill(theme::FIELD)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .corner_radius(theme::RADIUS_M)
                .inner_margin(egui::Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    let edit = ui.add_enabled(
                        !form.sending,
                        egui::TextEdit::singleline(&mut form.name)
                            .id(egui::Id::unique("playlist_name"))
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
        }
        if let Some(error) = form.error {
            ui.add_space(8.0);
            ui.label(theme::text(error, size::SMALL, weight::REGULAR).color(theme::DANGER));
        }
        ui.add_space(18.0);
        let ready = form.ready();
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 40.0), layout, |ui| {
            let label = if form.sending { sending_label } else { submit_label };
            let kind = if delete { Kind::Danger } else { Kind::Primary };
            submit |= widgets::button(ui, kind, None, label, ready).clicked();
            ui.add_space(8.0);
            let cancel = widgets::button(ui, Kind::Ghost, None, "Annuler", true);
            // Entrée ne supprime donc rien par réflexe.
            if delete && std::mem::take(&mut form.focus) {
                cancel.request_focus();
            }
            if cancel.clicked() {
                ui.close();
            }
        });
        if submit && ready {
            actions.push(Action::SubmitPlaylist);
        } else if submit {
            // Entrée sans nouveau nom : le curseur reste dans le champ.
            form.focus = true;
        }
    });
    if response.should_close() {
        app.playlist_dialog = None;
    }
}

#[cfg(test)]
mod tests {
    use crate::api::PlaylistInfo;
    use crate::app::{Action, App, Edit, View, tests::app};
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
            app.apply(Action::EditPlaylist(Edit::Create(None)));
            for _ in 0..3 {
                frame(&mut app, Vec::new());
            }
            frame(&mut app, vec![Event::Text("Maman".into())]);
            assert_eq!(app.playlist_dialog.as_ref().map(|f| f.name.as_str()), Some("Maman"));
            let actions = frame(&mut app, key(Key::Enter));
            assert!(matches!(actions.as_slice(), [Action::SubmitPlaylist]), "{:?}", app.view);
            // Échap ferme la fenêtre, pas la page en dessous.
            assert!(frame(&mut app, key(Key::Escape)).is_empty());
            assert!(app.playlist_dialog.is_none());
        }
    }

    #[test]
    fn enter_never_deletes_by_reflex() {
        let (mut app, _rt) = app();
        crate::ui::theme::apply(&app.ctx);
        app.view = View::Library;
        let p =
            PlaylistInfo { id: "p".into(), title: "Mer".into(), subtitle: String::new(), thumbnail: None };
        app.apply(Action::EditPlaylist(Edit::Delete(p)));
        for _ in 0..3 {
            frame(&mut app, Vec::new());
        }
        let mut actions = frame(&mut app, key(Key::Enter));
        actions.extend(frame(&mut app, Vec::new()));
        assert!(actions.is_empty() && app.playlist_dialog.is_none());
    }
}
