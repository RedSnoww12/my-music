//! Dessin de l'interface. Chaque vue reçoit l'application en lecture et
//! pousse des [`Action`] que `App` applique ensuite.

pub mod home;
pub mod login;
pub mod player_bar;
pub mod sidebar;
pub mod theme;
pub mod views;
pub mod widgets;

use crate::api::{PlaylistInfo, Track, format_duration};
use crate::app::{Action, App, View};
use crate::config::Config;
use crate::player::Command;
use egui::{Align2, Color32, RichText, Sense, Ui, Vec2, vec2};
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

    let gap = theme::GAP as i8;
    egui::Panel::left("sidebar")
        .exact_size(SIDEBAR_W)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin {
            left: gap,
            right: 0,
            top: gap,
            bottom: gap,
        }))
        .show(ui, |ui| sidebar::draw(app, ui, actions));

    // Zone centrale : panneau arrondi au haut teinté violet. Le lecteur
    // flotte par-dessus, en bas ; les listes gardent une marge pour lui.
    let content = egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::same(gap)))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            paint_content_background(ui.painter(), rect);
            let inner = egui::Rect::from_min_max(
                rect.min + vec2(28.0, 22.0),
                egui::pos2(rect.right() - 20.0, rect.bottom()),
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)),
            );
            views::draw(app, &mut child, &pv, actions);
            rect
        })
        .inner;

    player_bar::draw(app, ui.ctx(), content, &pv, actions);
    draw_toasts(app, ui);
}

/// Largeur de la barre latérale, marge comprise.
const SIDEBAR_W: f32 = 264.0;

/// Place laissée sous les listes pour que le lecteur flottant ne cache
/// pas la dernière ligne.
pub const PLAYER_SPACE: i8 = 110;

/// Marge à donner aux `ScrollArea` de la zone centrale.
pub fn scroll_margin() -> egui::Margin {
    egui::Margin { bottom: PLAYER_SPACE, right: 8, ..Default::default() }
}

/// Fond de la zone centrale : panneau arrondi, violet en haut qui s'efface
/// sur 260 px.
fn paint_content_background(painter: &egui::Painter, rect: egui::Rect) {
    let r = theme::RADIUS_XL;
    painter.rect_filled(rect, r, theme::CONTENT);
    let top = egui::Rect::from_min_size(rect.min, vec2(rect.width(), f32::from(r)));
    painter.rect_filled(top, egui::CornerRadius { nw: r, ne: r, sw: 0, se: 0 }, theme::TINT);
    let fade = egui::Rect::from_min_max(
        egui::pos2(rect.left(), top.bottom()),
        egui::pos2(rect.right(), (rect.top() + 260.0).min(rect.bottom())),
    );
    if fade.height() > 0.0 {
        painter.add(egui::Shape::gradient_rect(
            fade,
            egui::epaint::Direction::TopDown,
            [theme::TINT, theme::CONTENT],
        ));
    }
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
        .anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -116.0))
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
    rounded_cover(ui, url, size, 6.0)
}

/// Zone (coordonnées de texture, de 0 à 1) qui recadre une image au centre
/// pour la remplir en carré, comme `object-fit: cover`.
pub fn square_crop(size: Vec2) -> egui::Rect {
    if size.x <= 0.0 || size.y <= 0.0 {
        return egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    }
    let side = size.x.min(size.y);
    let (w, h) = (side / size.x, side / size.y);
    egui::Rect::from_center_size(egui::pos2(0.5, 0.5), vec2(w, h))
}

/// Pochette carrée aux coins arrondis (`radius = size / 2` : ronde, pour les
/// artistes). Les images qui ne sont pas carrées sont recadrées au centre.
pub fn rounded_cover(
    ui: &mut Ui,
    url: Option<&str>,
    size: f32,
    radius: impl Into<egui::CornerRadius>,
) -> egui::Response {
    let radius = radius.into();
    match url {
        Some(url) => {
            let image = egui::Image::new(url.to_string());
            let uv = match image.load_for_size(ui.ctx(), Vec2::splat(size)) {
                Ok(egui::load::TexturePoll::Ready { texture }) => square_crop(texture.size),
                _ => square_crop(Vec2::splat(1.0)),
            };
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            ui.painter().rect_filled(rect, radius, theme::PLACEHOLDER);
            image
                .uv(uv)
                .maintain_aspect_ratio(false)
                .corner_radius(radius)
                .show_loading_spinner(false)
                .paint_at(ui, rect);
            resp
        }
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
/// Au survol apparaissent ▶ (à la place du numéro), ♥ et ⋯ ; le clic droit
/// et ⋯ ouvrent le même menu (lire ensuite, file, j'aime, playlist).
pub fn track_row(
    ui: &mut Ui,
    ctx: &RowCtx,
    track: &Track,
    number: Option<usize>,
    actions: &mut Vec<Action>,
    extra_menu: impl Fn(&mut Ui, &mut Vec<Action>),
) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let is_current = ctx.current_id == Some(track.video_id.as_str());
    let liked = ctx.liked_ids.contains(&track.video_id);
    // Survol de la ligne entière, boutons compris (ils sont dessinés par-dessus).
    let hovered = ui.rect_contains_pointer(rect);
    let t = ui.ctx().animate_bool_with_time(resp.id.with("hover"), hovered, 0.12);
    let base = if is_current { theme::SELECTED } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, theme::RADIUS_M, widgets::mix(base, theme::SELECTED, t));

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 5.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let mut play = false;
    if let Some(n) = number {
        let (cell, _) = child.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
        let painter = child.painter();
        let icon_font = |family: &str| egui::FontId::new(16.0, egui::FontFamily::Name(family.into()));
        if hovered {
            let b = child.interact(cell, resp.id.with("play"), Sense::click()).on_hover_text("Lire");
            let color = if b.hovered() || is_current { theme::ACCENT } else { theme::TEXT };
            painter.text(
                cell.center(),
                Align2::CENTER_CENTER,
                theme::icon::PLAY,
                icon_font(theme::ICON_FILL_FAMILY),
                color,
            );
            play = b.clicked();
        } else if is_current {
            painter.text(
                cell.center(),
                Align2::CENTER_CENTER,
                theme::icon::SPEAKER_HIGH,
                icon_font(theme::ICON_FILL_FAMILY),
                theme::ACCENT,
            );
        } else {
            painter.text(
                cell.center(),
                Align2::CENTER_CENTER,
                n.to_string(),
                egui::FontId::proportional(theme::size::BODY),
                theme::MUTED,
            );
        }
    }
    cover(&mut child, track.thumbnail.as_deref(), 42.0);
    let right_width = 170.0;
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
        ui.spacing_mut().item_spacing.x = 2.0;
        // Identifiant fixe : le menu reste ouvert quand la souris quitte la ligne.
        let (more_rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
        let more = ui.interact(more_rect, resp.id.with("more"), Sense::click());
        let menu_open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more));
        if hovered || menu_open {
            let t = widgets::hover_t(ui, &more).max(if menu_open { 1.0 } else { 0.0 });
            ui.painter().circle_filled(
                more_rect.center(),
                18.0,
                widgets::mix(Color32::TRANSPARENT, theme::BORDER, t),
            );
            ui.painter().text(
                more_rect.center(),
                Align2::CENTER_CENTER,
                theme::icon::DOTS_THREE,
                egui::FontId::new(theme::size::ICON, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::TEXT,
            );
        }
        egui::Popup::menu(&more).show(|ui| {
            track_menu(ui, ctx, track, actions);
            extra_menu(ui, actions);
        });
        let label = match track.duration {
            Some(d) => format_duration(d),
            None => String::new(),
        };
        ui.add_sized(vec2(44.0, 20.0), egui::Label::new(RichText::new(label).color(theme::MUTED)));
        if hovered || liked {
            let tip = if liked { "Retirer des titres aimés" } else { "J'aime" };
            if widgets::icon_button_sized(ui, theme::icon::HEART, liked, liked, tip, 36.0).clicked() {
                actions.push(Action::SetLiked(track.clone(), !liked));
            }
        }
    });

    resp.context_menu(|ui| {
        track_menu(ui, ctx, track, actions);
        extra_menu(ui, actions);
    });
    resp.clicked() || play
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

#[cfg(test)]
mod tests {
    use super::square_crop;
    use egui::{Rect, pos2, vec2};

    #[test]
    fn crop_keeps_the_center_square() {
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        assert_eq!(square_crop(vec2(300.0, 300.0)), full);
        // Paysage 2:1 : on garde la moitié centrale en largeur.
        assert_eq!(square_crop(vec2(400.0, 200.0)), Rect::from_min_max(pos2(0.25, 0.0), pos2(0.75, 1.0)));
        // Portrait 1:2 : la moitié centrale en hauteur.
        assert_eq!(square_crop(vec2(100.0, 200.0)), Rect::from_min_max(pos2(0.0, 0.25), pos2(1.0, 0.75)));
        // Taille inconnue : image entière.
        assert_eq!(square_crop(vec2(0.0, 0.0)), full);
    }
}
