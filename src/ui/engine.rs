//! Installation du moteur audio (yt-dlp et Deno) : bandeau du menu de gauche et
//! bouton des réglages.

use super::theme::{self, icon, size, weight};
use super::widgets::{self, Kind};
use crate::app::Action;
use crate::engine::{Engine, Status};
use egui::{Align, Layout, Ui};

/// Bandeau du menu de gauche, affiché tant que la musique ne peut pas être lue.
pub fn banner(ui: &mut Ui, engine: &Engine, actions: &mut Vec<Action>) {
    egui::Frame::new()
        .fill(theme::SELECTED)
        .stroke(egui::Stroke::new(1.0, theme::ACCENT))
        .corner_radius(theme::RADIUS_L)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(theme::ic(icon::WAVEFORM, size::ICON).color(theme::ACCENT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = ui
                        .small_button(theme::ic(icon::X, size::BODY))
                        .on_hover_text("Masquer jusqu'au prochain lancement");
                    super::kit::named(&close, "Masquer");
                    if close.clicked() {
                        actions.push(Action::DismissEngine);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        let title = theme::text("Moteur audio", size::BODY, weight::SEMIBOLD);
                        ui.add(egui::Label::new(title).truncate());
                    });
                });
            });
            if !matches!(engine.status, Status::Downloading(_)) {
                note(ui, "À installer pour écouter de la musique.");
            }
            let width = ui.available_width();
            install(ui, engine, width, actions);
        });
}

/// Bouton d'installation, ou sa progression.
pub fn install(ui: &mut Ui, engine: &Engine, width: f32, actions: &mut Vec<Action>) {
    if let Status::Downloading(progress) = &engine.status {
        let fraction = progress.fraction();
        let label = match fraction {
            // Tout est là : les programmes sont décompressés puis essayés.
            Some(f) if f >= 1.0 => "Installation…".into(),
            Some(f) => format!("Téléchargement… {} %", (f * 100.0) as u32),
            None => "Téléchargement…".into(),
        };
        note(ui, &label);
        ui.scope(|ui| {
            ui.set_max_width(width);
            widgets::progress_bar(ui, fraction.unwrap_or(0.0));
        });
        if widgets::button_sized(ui, Kind::Outline, None, "Annuler", true, Some(width)).clicked() {
            actions.push(Action::CancelEngine);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        return;
    }
    let mut label = "Installer";
    if let Status::Failed(error) = &engine.status {
        ui.label(
            theme::text(format!("Installation impossible : {error}"), size::CAPTION, weight::REGULAR)
                .color(theme::DANGER),
        );
        label = "Réessayer";
    }
    let label = format!("{label} ({} Mo)", engine.megabytes());
    let button =
        widgets::button_sized(ui, Kind::Primary, Some(icon::DOWNLOAD_SIMPLE), &label, true, Some(width));
    let tip = format!("Télécharge {} depuis leurs pages officielles sur GitHub", engine.names());
    if button.on_hover_text(tip).clicked() {
        actions.push(Action::InstallEngine);
    }
}

fn note(ui: &mut Ui, text: &str) {
    ui.label(theme::text(text, size::CAPTION, weight::REGULAR).color(theme::MUTED));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::sidebar;

    /// Le bandeau tient dans la barre latérale, quel que soit son état.
    #[test]
    fn banner_fits_the_sidebar() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        for status in [
            Status::Idle,
            Status::Downloading(Default::default()),
            Status::Failed("GitHub ne répond pas, ou le fichier téléchargé est corrompu".into()),
        ] {
            let engine = Engine::nothing_found(status);
            let mut width = 0.0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                ui.scope(|ui| {
                    ui.set_max_width(sidebar::W);
                    banner(ui, &engine, &mut Vec::new());
                    width = ui.min_rect().width();
                });
            });
            out.textures_delta.clear();
            assert!(width <= sidebar::W + 0.5, "{width}");
        }
    }
}
