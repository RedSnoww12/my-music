//! Menu de gauche : navigation et playlists de la bibliothèque.

use super::theme::{self, icon, size, weight};
use crate::app::{Action, App, View};
use egui::{RichText, Ui};

pub fn draw(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.label(theme::ic(icon::MUSIC_NOTES, size::SUBTITLE).color(theme::ACCENT));
        ui.label(theme::text("My Music", size::SUBTITLE, weight::EXTRABOLD));
    });
    ui.add_space(12.0);

    let entries = [
        (View::Search, icon::MAGNIFYING_GLASS, "Rechercher"),
        (View::Library, icon::BOOKS, "Bibliothèque"),
        (View::Liked, icon::HEART, "Titres aimés"),
        (View::Queue, icon::QUEUE, "File d'attente"),
        (View::Settings, icon::GEAR_SIX, "Réglages"),
    ];
    for (view, ic, label) in entries {
        let selected = app.view == view;
        let text = (theme::ic(ic, size::ICON), theme::text(label, size::LABEL, weight::MEDIUM));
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
        ui.label(theme::text("PLAYLISTS", size::CAPTION, weight::SEMIBOLD).color(theme::MUTED));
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
        .corner_radius(theme::RADIUS_S)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(theme::ic(icon::ARROW_CIRCLE_UP, size::ICON).color(theme::ACCENT));
                ui.label(theme::text(
                    format!("Version {} disponible", update.version),
                    size::BODY,
                    weight::SEMIBOLD,
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(theme::ic(icon::X, size::BODY))
                        .on_hover_text("Masquer jusqu'au prochain lancement")
                        .clicked()
                    {
                        actions.push(Action::DismissUpdate);
                    }
                });
            });
            if ui.button("Voir la nouvelle version").on_hover_text(&update.url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&update.url));
            }
        });
}
