//! Barre de lecture en bas de la fenêtre.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, RowCtx, widgets};
use crate::api::format_duration;
use crate::app::{Action, App};
use crate::player::Command;
use crate::player::queue::Repeat;
use egui::{Align, Layout, RichText, Ui, vec2};
use std::time::Duration;

pub fn draw(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let full = ui.available_rect_before_wrap();
    let left_w = (full.width() * 0.28).clamp(200.0, 360.0);
    let right_w = 260.0;
    let center_w = (full.width() - left_w - right_w).max(200.0);

    ui.horizontal(|ui| {
        // --- Titre en cours
        ui.allocate_ui_with_layout(vec2(left_w, full.height()), Layout::left_to_right(Align::Center), |ui| {
            ui.set_width(left_w);
            super::cover(ui, pv.current.as_ref().and_then(|t| t.thumbnail.as_deref()), 60.0);
            ui.vertical(|ui| {
                ui.add_space(8.0);
                match &pv.current {
                    Some(t) => {
                        ui.add(
                            egui::Label::new(theme::text(&t.title, size::BODY_L, weight::SEMIBOLD))
                                .truncate(),
                        );
                        ui.add(egui::Label::new(RichText::new(&t.artist).color(theme::MUTED)).truncate());
                    }
                    None => {
                        ui.label(RichText::new("Rien en lecture").color(theme::MUTED));
                    }
                }
                if let Some(err) = &pv.error {
                    ui.add(egui::Label::new(RichText::new(err).color(theme::DANGER).small()).truncate())
                        .on_hover_text(err);
                }
            });
        });

        // --- Commandes et progression
        ui.allocate_ui_with_layout(vec2(center_w, full.height()), Layout::top_down(Align::Center), |ui| {
            ui.set_width(center_w);
            ui.horizontal(|ui| {
                let buttons_w = 5.0 * 44.0 + 4.0 * ui.spacing().item_spacing.x;
                ui.add_space(((center_w - buttons_w) / 2.0).max(0.0));
                let shuffle = pv.config.shuffle;
                if icon_button(ui, icon::SHUFFLE, shuffle, "Aléatoire").clicked() {
                    actions.push(Action::Player(Command::SetShuffle(!shuffle)));
                }
                if fill_button(ui, icon::SKIP_BACK, "Précédent").clicked() {
                    actions.push(Action::Player(Command::Prev));
                }
                let main = if pv.loading {
                    icon::CIRCLE_NOTCH
                } else if pv.playing {
                    icon::PAUSE
                } else {
                    icon::PLAY
                };
                let play = widgets::round_button(
                    ui,
                    main,
                    egui::Color32::WHITE,
                    theme::ON_ACCENT,
                    44.0,
                    "Lecture / Pause (Espace)",
                );
                if play.clicked() {
                    actions.push(Action::Player(Command::Toggle));
                }
                if fill_button(ui, icon::SKIP_FORWARD, "Suivant").clicked() {
                    actions.push(Action::Player(Command::Next));
                }
                let (repeat_icon, repeat_on, repeat_tip) = match pv.config.repeat {
                    Repeat::Off => (icon::REPEAT, false, "Répéter : non"),
                    Repeat::All => (icon::REPEAT, true, "Répéter : toute la file"),
                    Repeat::One => (icon::REPEAT_ONCE, true, "Répéter : ce titre"),
                };
                if icon_button(ui, repeat_icon, repeat_on, repeat_tip).clicked() {
                    actions.push(Action::Player(Command::CycleRepeat));
                }
            });
            seek_bar(ui, pv, center_w, actions);
        });

        // --- J'aime, playlist, radio, volume
        ui.allocate_ui_with_layout(
            vec2(right_w, full.height()),
            Layout::right_to_left(Align::Center),
            |ui| {
                let volume = pv.config.volume;
                let slider = widgets::slider(ui, volume, 110.0, theme::TEXT, true);
                if let Some(v) = slider.dragging.or(slider.committed) {
                    actions.push(Action::Player(Command::SetVolume(v)));
                }
                let speaker = if volume == 0.0 { icon::SPEAKER_X } else { icon::SPEAKER_HIGH };
                ui.label(theme::ic(speaker, size::ICON).color(theme::ICON));

                let radio = pv.config.radio;
                let tip = if pv.radio_loading {
                    "Radio : recherche de titres similaires…"
                } else {
                    "Radio : continuer avec des titres similaires"
                };
                if icon_button(ui, icon::RADIO, radio, tip).clicked() {
                    actions.push(Action::Player(Command::SetRadio(!radio)));
                }

                if let Some(track) = &pv.current {
                    let ctx = RowCtx { library: &app.library, liked_ids: &app.liked_ids, current_id: None };
                    ui.menu_button(theme::ic(icon::PLUS, size::ICON).color(theme::ICON), |ui| {
                        super::add_to_playlist_menu(ui, ctx.library, track, actions);
                        if ui.button("Lire ensuite").clicked() {
                            actions.push(Action::PlayNext(track.clone()));
                            ui.close();
                        }
                    });
                    let liked = app.liked_ids.contains(&track.video_id);
                    let heart = if liked {
                        theme::filled(icon::HEART, size::ICON).color(theme::ACCENT)
                    } else {
                        theme::ic(icon::HEART, size::ICON).color(theme::ICON)
                    };
                    if ui.add(egui::Button::new(heart).frame(false)).on_hover_text("J'aime").clicked() {
                        actions.push(Action::SetLiked(track.clone(), !liked));
                    }
                }
            },
        );
    });
}

fn icon_button(ui: &mut Ui, icon: &str, active: bool, tip: &str) -> egui::Response {
    widgets::icon_button(ui, icon, active, false, tip)
}

/// Bouton d'icône pleine (précédent, suivant).
fn fill_button(ui: &mut Ui, icon: &str, tip: &str) -> egui::Response {
    widgets::icon_button(ui, icon, false, true, tip)
}

fn seek_bar(ui: &mut Ui, pv: &PlayerView, width: f32, actions: &mut Vec<Action>) {
    let total = pv.duration.unwrap_or_default().as_secs_f32();
    let current = pv.position.as_secs_f32().min(total.max(0.0));
    let fraction = if total > 0.0 { current / total } else { 0.0 };
    ui.horizontal(|ui| {
        let label_w = 44.0;
        ui.add_space(((width - (width * 0.8)) / 2.0).max(0.0));
        // Pendant le glisser, le temps affiché suit le curseur, pas la lecture.
        let (time_rect, _) = ui.allocate_exact_size(vec2(label_w, 16.0), egui::Sense::hover());
        let slider_w = (width * 0.8 - 2.0 * label_w - 16.0).max(60.0);
        let enabled = total > 0.0 && pv.current.is_some();
        let out = widgets::slider(ui, fraction, slider_w, theme::TEXT, enabled);
        let shown = out.dragging.map_or(current, |f| f * total);
        ui.painter().text(
            time_rect.center(),
            egui::Align2::CENTER_CENTER,
            format_duration(shown as u64),
            egui::FontId::proportional(size::CAPTION),
            theme::MUTED,
        );
        if let Some(f) = out.committed {
            actions.push(Action::Player(Command::Seek(Duration::from_secs_f32(f * total))));
        }
        ui.add_sized(
            [label_w, 16.0],
            egui::Label::new(RichText::new(format_duration(total as u64)).small().color(theme::MUTED)),
        );
    });
}
