//! Panneau « Paroles » de « En lecture », à la place de la file d'attente.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, kit, views};
use crate::app::{Action, App};
use crate::lyrics::Status;
use egui::{Rect, Sense, Ui, vec2};

/// Hauteur d'une ligne de texte.
const LINE_H: f32 = 25.0;

pub fn draw(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let g = kit::line(ui.painter(), "Paroles", size::LABEL + 1.0, weight::BOLD, theme::TEXT, 200.0);
    ui.painter().galley(egui::pos2(head.left() + 8.0, head.center().y - g.size().y / 2.0), g, theme::TEXT);
    ui.add_space(4.0);
    let Some(track) = &pv.current else {
        let text = "Lance un titre : ses paroles apparaîtront ici.";
        kit::empty_state(ui, icon::MICROPHONE, "Rien en lecture", text, None);
        return;
    };
    let id = &track.video_id;
    if app.lyrics.needed(id) {
        actions.push(Action::LoadLyrics(id.clone()));
    }
    // Un défilement par titre : le suivant repart du haut.
    let area = egui::ScrollArea::vertical().id_salt(("lyrics", id)).auto_shrink([false, false]);
    area.show(ui, |ui| match app.lyrics.status(id) {
        Status::Loading => skeleton(ui),
        Status::Ready(lyrics) => {
            egui::Frame::new().inner_margin(egui::Margin { left: 8, right: 14, top: 4, bottom: 16 }).show(
                ui,
                |ui| {
                    let text = theme::text(&lyrics.text, size::LABEL + 1.0, weight::MEDIUM);
                    let text = text.line_height(Some(LINE_H)).color(theme::TEXT);
                    ui.add(egui::Label::new(text).wrap());
                    if let Some(source) = &lyrics.source {
                        ui.add_space(20.0);
                        let text = theme::text(format!("Source : {source}"), size::SMALL, weight::REGULAR);
                        ui.add(egui::Label::new(text.color(theme::MUTED)).wrap());
                    }
                },
            );
        }
        Status::Missing => {
            let text = "YouTube Music n'a pas de paroles pour ce titre.";
            kit::empty_state(ui, icon::MICROPHONE_SLASH, "Pas de paroles", text, None);
        }
        Status::Failed(e) => {
            let text = views::load_error_text(e);
            let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
            if kit::empty_state(ui, icon::WARNING, "Impossible de charger les paroles", text, retry) {
                actions.push(Action::LoadLyrics(id.clone()));
            }
        }
    });
}

/// Lignes grises fixes pendant le chargement.
fn skeleton(ui: &mut Ui) {
    for w in [0.7, 0.85, 0.6, 0.75, 0.0, 0.8, 0.55, 0.7] {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_H), Sense::hover());
        let bar = Rect::from_min_size(r.left_center() + vec2(8.0, -5.0), vec2((r.width() - 22.0) * w, 10.0));
        ui.painter().rect_filled(bar, 5.0, theme::SKELETON);
    }
}
