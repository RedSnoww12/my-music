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
        if ui.add_sized([ui.available_width(), 32.0], egui::Button::selectable(selected, text)).clicked() {
            actions.push(Action::Navigate(view));
        }
    }

    if let Some(update) = &app.update {
        ui.add_space(10.0);
        update_banner(ui, update, actions);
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

/// Bandeau « nouvelle version » : lien vers la page de la release, ou masquer.
fn update_banner(ui: &mut Ui, update: &crate::update::Update, actions: &mut Vec<Action>) {
    egui::Frame::new()
        .fill(theme::PANEL)
        .stroke(egui::Stroke::new(1.0, theme::ACCENT))
        .corner_radius(8)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("⬆ Version {} disponible", update.version)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text("Masquer jusqu'au prochain lancement").clicked() {
                        actions.push(Action::DismissUpdate);
                    }
                });
            });
            if ui.button("Voir la nouvelle version").on_hover_text(&update.url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&update.url));
            }
        });
}
