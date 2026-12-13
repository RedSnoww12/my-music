//! Barre de lecture en bas de la fenêtre.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, RowCtx};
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
                let buttons_w = 5.0 * 40.0;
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
                let play = ui.add(
                    egui::Button::new(theme::filled(main, size::SUBTITLE).color(theme::ON_ACCENT))
                        .fill(egui::Color32::WHITE)
                        .corner_radius(theme::RADIUS_PILL)
                        .min_size(vec2(40.0, 40.0)),
                );
                if play.on_hover_text("Lecture / Pause (Espace)").clicked() {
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
                let mut volume = pv.config.volume;
                let slider =
                    ui.add_sized([110.0, 20.0], egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false));
                if slider.changed() {
                    actions.push(Action::Player(Command::SetVolume(volume)));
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
    let color = if active { theme::ACCENT } else { theme::ICON };
    ui.add(
        egui::Button::new(theme::ic(icon, size::ICON).color(color)).frame(false).min_size(vec2(32.0, 32.0)),
    )
    .on_hover_text(tip)
}

/// Bouton d'icône pleine (précédent, suivant).
fn fill_button(ui: &mut Ui, icon: &str, tip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(theme::filled(icon, size::ICON).color(theme::ICON))
            .frame(false)
            .min_size(vec2(32.0, 32.0)),
    )
    .on_hover_text(tip)
}

fn seek_bar(ui: &mut Ui, pv: &PlayerView, width: f32, actions: &mut Vec<Action>) {
    let total = pv.duration.unwrap_or_default().as_secs_f32();
    // Pendant qu'on fait glisser le curseur, on garde sa valeur en mémoire
    // au lieu de la position réelle (sinon il « saute » à chaque image).
    let drag_id = egui::Id::unique("seek_drag");
    let dragging: Option<f32> = ui.data(|d| d.get_temp(drag_id));
    let mut pos = dragging.unwrap_or(pv.position.as_secs_f32()).min(total.max(0.0));
    ui.horizontal(|ui| {
        let label_w = 44.0;
        ui.add_space(((width - (width * 0.8)) / 2.0).max(0.0));
        ui.add_sized(
            [label_w, 16.0],
            egui::Label::new(RichText::new(format_duration(pos as u64)).small().color(theme::MUTED)),
        );
        let slider_w = (width * 0.8 - 2.0 * label_w - 16.0).max(60.0);
        ui.spacing_mut().slider_width = slider_w;
        let enabled = total > 0.0 && pv.current.is_some();
        let resp =
            ui.add_enabled(enabled, egui::Slider::new(&mut pos, 0.0..=total.max(1.0)).show_value(false));
        if resp.dragged() {
            ui.data_mut(|d| d.insert_temp(drag_id, pos));
        }
        if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
            ui.data_mut(|d| d.remove::<f32>(drag_id));
            actions.push(Action::Player(Command::Seek(Duration::from_secs_f32(pos))));
        }
        ui.add_sized(
            [label_w, 16.0],
            egui::Label::new(RichText::new(format_duration(total as u64)).small().color(theme::MUTED)),
        );
    });
}
