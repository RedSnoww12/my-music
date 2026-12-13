//! Dessin de l'interface. Chaque vue reçoit l'application en lecture et
//! pousse des [`Action`] que `App` applique ensuite.

pub mod login;
pub mod player_bar;
pub mod sidebar;
pub mod theme;
pub mod views;

use crate::api::{PlaylistInfo, Track, format_duration};
use crate::app::{Action, App, View};
use crate::config::Config;
use crate::player::Command;
use egui::{Align2, RichText, Sense, Ui, Vec2, vec2};
use std::collections::HashSet;
use std::time::Duration;

/// Copie légère de l'état du lecteur pour une image de l'interface.
pub struct PlayerView {
    pub current: Option<Track>,
    pub current_index: Option<usize>,
    pub playing: bool,
    pub loading: bool,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub config: Config,
    pub radio_loading: bool,
    pub error: Option<String>,
}

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    if app.view == View::Login {
        egui::CentralPanel::default().show(ui, |ui| login::draw(app, ui, actions));
        return;
    }

    let pv = {
        let s = app.player.state.lock().unwrap_or_else(|p| p.into_inner());
        if app.queue_cache.0 != s.queue_version {
            app.queue_cache = (s.queue_version, s.queue.clone());
        }
        PlayerView {
            current: s.current_track().cloned(),
            current_index: s.current,
            playing: s.playing,
            loading: s.loading,
            position: s.position,
            duration: s.duration,
            config: s.config.clone(),
            radio_loading: s.radio_loading,
            error: s.error.clone(),
        }
    };
    if pv.playing {
        // Avance de la barre de progression, sans redessiner en continu.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
    handle_shortcuts(ui, &pv, actions);

    egui::Panel::bottom("player_bar")
        .exact_size(88.0)
        .frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin::symmetric(14, 10)))
        .show(ui, |ui| player_bar::draw(app, ui, &pv, actions));

    egui::Panel::left("sidebar")
        .exact_size(230.0)
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::same(12)))
        .show(ui, |ui| sidebar::draw(app, ui, actions));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(20, 14)))
        .show(ui, |ui| views::draw(app, ui, &pv, actions));

    draw_toasts(app, ui);
}

fn handle_shortcuts(ui: &Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    ui.input(|i| {
        if i.modifiers.command && i.key_pressed(egui::Key::F) {
            actions.push(Action::FocusSearch);
        }
    });

    // Pas de raccourci pendant la saisie de texte.
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    ui.input(|i| {
        if i.key_pressed(egui::Key::Space) {
            actions.push(Action::Player(Command::Toggle));
        }
        if i.modifiers.command && i.key_pressed(egui::Key::ArrowRight) {
            actions.push(Action::Player(Command::Next));
        } else if i.key_pressed(egui::Key::ArrowRight) && pv.current.is_some() {
            actions.push(Action::Player(Command::SeekBy(10.0)));
        }
        if i.modifiers.command && i.key_pressed(egui::Key::ArrowLeft) {
            actions.push(Action::Player(Command::Prev));
        } else if i.key_pressed(egui::Key::ArrowLeft) && pv.current.is_some() {
            actions.push(Action::Player(Command::SeekBy(-10.0)));
        }
    });
}

fn draw_toasts(app: &App, ui: &Ui) {
    if app.toasts.is_empty() {
        return;
    }
    egui::Area::new(egui::Id::unique("toasts"))
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -100.0))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            for (msg, _) in app.toasts.iter().rev().take(4) {
                egui::Frame::new()
                    .fill(theme::SELECTED)
                    .stroke(egui::Stroke::new(1.0, theme::BORDER))
                    .corner_radius(theme::RADIUS_L)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(theme::TEXT));
                    });
            }
        });
}

// ---------------------------------------------------------------------------
// Éléments partagés

/// Pochette (ou carré gris si absente).
pub fn cover(ui: &mut Ui, url: Option<&str>, size: f32) -> egui::Response {
    rounded_cover(ui, url, size, 4.0)
}

/// Pochette aux coins arrondis (`radius = size / 2` : ronde, pour les artistes).
pub fn rounded_cover(ui: &mut Ui, url: Option<&str>, size: f32, radius: f32) -> egui::Response {
    match url {
        Some(url) => ui.add(
            egui::Image::new(url.to_string())
                .fit_to_exact_size(Vec2::splat(size))
                .corner_radius(radius)
                .show_loading_spinner(false),
        ),
        None => {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            ui.painter().rect_filled(rect, radius, theme::PLACEHOLDER);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                theme::icon::MUSIC_NOTE,
                egui::FontId::new(size * 0.4, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::MUTED,
            );
            resp
        }
    }
}

/// Contexte partagé par les lignes de titres.
pub struct RowCtx<'a> {
    pub library: &'a [PlaylistInfo],
    pub liked_ids: &'a HashSet<String>,
    pub current_id: Option<&'a str>,
}

pub const ROW_HEIGHT: f32 = 54.0;

/// Une ligne de titre cliquable : renvoie `true` si on a cliqué dessus.
/// Le clic droit ouvre un menu (lire ensuite, file, j'aime, playlist).
pub fn track_row(
    ui: &mut Ui,
    ctx: &RowCtx,
    track: &Track,
    number: Option<usize>,
    actions: &mut Vec<Action>,
    extra_menu: impl FnOnce(&mut Ui, &mut Vec<Action>),
) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    let is_current = ctx.current_id == Some(track.video_id.as_str());
    if resp.hovered() || is_current {
        ui.painter().rect_filled(
            rect,
            6.0,
            if is_current { theme::HOVER.gamma_multiply(1.3) } else { theme::HOVER },
        );
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 5.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if let Some(n) = number {
        let txt = if is_current {
            theme::filled(theme::icon::PLAY, theme::size::BODY).color(theme::ACCENT)
        } else {
            RichText::new(n.to_string()).color(theme::MUTED)
        };
        child.add_sized(vec2(28.0, 20.0), egui::Label::new(txt));
    }
    cover(&mut child, track.thumbnail.as_deref(), 42.0);
    let right_width = 150.0;
    let text_width = (child.available_width() - right_width).max(80.0);
    child.allocate_ui_with_layout(vec2(text_width, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(text_width);
        ui.spacing_mut().item_spacing.y = 2.0;
        let title = theme::text(&track.title, theme::size::BODY_L, theme::weight::SEMIBOLD)
            .color(if is_current { theme::ACCENT } else { theme::TEXT });
        ui.add(egui::Label::new(title).truncate());
        let sub = match &track.album {
            Some(a) if !a.is_empty() => format!("{} • {}", track.artist, a),
            _ => track.artist.clone(),
        };
        ui.add(egui::Label::new(RichText::new(sub).color(theme::MUTED)).truncate());
    });
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if let Some(d) = track.duration {
            ui.label(RichText::new(format_duration(d)).color(theme::MUTED));
        }
        if ctx.liked_ids.contains(&track.video_id) {
            ui.label(theme::filled(theme::icon::HEART, theme::size::BODY).color(theme::ACCENT));
        }
    });

    resp.context_menu(|ui| {
        track_menu(ui, ctx, track, actions);
        extra_menu(ui, actions);
    });
    resp.clicked()
}

pub fn track_menu(ui: &mut Ui, ctx: &RowCtx, track: &Track, actions: &mut Vec<Action>) {
    if ui.button("Lire ensuite").clicked() {
        actions.push(Action::PlayNext(track.clone()));
        ui.close();
    }
    if ui.button("Ajouter à la file d'attente").clicked() {
        actions.push(Action::Enqueue(vec![track.clone()]));
        ui.close();
    }
    let liked = ctx.liked_ids.contains(&track.video_id);
    if ui
        .button(if liked {
            (theme::ic(theme::icon::HEART_BREAK, theme::size::BODY), "Retirer des titres aimés")
        } else {
            (theme::ic(theme::icon::HEART, theme::size::BODY), "J'aime")
        })
        .clicked()
    {
        actions.push(Action::SetLiked(track.clone(), !liked));
        ui.close();
    }
    add_to_playlist_menu(ui, ctx.library, track, actions);
}

pub fn add_to_playlist_menu(ui: &mut Ui, library: &[PlaylistInfo], track: &Track, actions: &mut Vec<Action>) {
    ui.menu_button("Ajouter à une playlist", |ui| {
        let editable = library.iter().filter(|p| p.id != crate::api::LIKED_PLAYLIST_ID && p.id != "SE");
        let mut any = false;
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for p in editable {
                any = true;
                if ui.button(&p.title).clicked() {
                    actions.push(Action::AddToPlaylist { playlist: p.clone(), track: track.clone() });
                    ui.close();
                }
            }
        });
        if !any {
            ui.label(RichText::new("Aucune playlist").color(theme::MUTED));
        }
    });
}

pub fn section_title(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.label(theme::text(text, theme::size::TITLE, theme::weight::BOLD));
    ui.add_space(4.0);
}
