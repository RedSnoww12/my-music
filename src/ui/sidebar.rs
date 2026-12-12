//! Menu de gauche : navigation et playlists de la bibliothèque.

use super::theme;
use crate::app::{Action, App, View};
use egui::{RichText, Ui};

pub fn draw(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.label(RichText::new("▶ My Music").size(20.0).strong().color(theme::ACCENT));
    ui.add_space(12.0);

    let entries = [
        (View::Search, "🔍  Rechercher"),
        (View::Library, "📚  Bibliothèque"),
        (View::Liked, "♥  Titres aimés"),
        (View::Queue, "☰  File d'attente"),
        (View::Settings, "⚙  Réglages"),
    ];
    for (view, label) in entries {
        let selected = app.view == view;
        let text = RichText::new(label).size(15.0);
        if ui
            .add_sized([ui.available_width(), 32.0], egui::Button::selectable(selected, text))
            .clicked()
        {
            actions.push(Action::Navigate(view));
        }
    }

    ui.add_space(10.0);
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(RichText::new("Playlists").color(theme::MUTED));
        if app.library_loading {
            ui.spinner();
        }
    });

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for p in &app.library {
            let selected = app.view == View::Playlist(p.id.clone());
            let resp = ui.add_sized(
                [ui.available_width(), 26.0],
                egui::Button::selectable(selected, RichText::new(&p.title)).truncate(),
            );
            if resp.clicked() {
                actions.push(Action::OpenPlaylist(p.clone()));
            }
        }
    });
}
