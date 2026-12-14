//! Vue « En lecture » : plein écran, fond en dégradé radial teinté par la
//! pochette, grande pochette, grandes commandes et les prochains titres.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, player_bar, widgets};
use crate::api::{Track, format_duration, resize_google_thumb};
use crate::app::{Action, App, View};
use crate::player::Command;
use crate::player::queue::Repeat;
use egui::epaint::Mesh;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2, vec2};
use std::ops::Range;
use std::time::Duration;

/// Nombre de titres de la liste « À suivre ».
const UP_NEXT: usize = 7;
/// Largeur de la colonne « À suivre ».
const SIDE_W: f32 = 360.0;
/// En dessous de cette largeur, « À suivre » est masqué.
const WIDE: f32 = 1000.0;
/// Barre du haut (réduire, source, volume).
const TOP_H: f32 = 64.0;
/// Bouton de lecture.
const PLAY_D: f32 = 72.0;
/// Hauteur de tout ce qui est sous la pochette (titre, curseur, commandes).
const BELOW_COVER: f32 = 22.0 + 56.0 + 18.0 + 16.0 + 22.0 + 14.0 + PLAY_D;

/// Positions dans la file des titres « À suivre » (au plus [`UP_NEXT`]).
pub fn up_next(len: usize, current: Option<usize>) -> Range<usize> {
    let start = current.map_or(0, |i| i + 1).min(len);
    start..(start + UP_NEXT).min(len)
}

/// Pochette en grand (les miniatures de la file font ~120 px).
fn big_cover(track: &Track) -> Option<String> {
    track.thumbnail.as_deref().map(|u| resize_google_thumb(u, 544))
}

/// Couleur du fond : celle de la pochette en cours (assombrie pour le texte).
pub fn tint(app: &App, pv: &PlayerView) -> Option<Color32> {
    let url = pv.current.as_ref()?.thumbnail.as_deref().map(|u| resize_google_thumb(u, 300))?;
    app.cover_colors.get(&app.ctx, &app.rt, &url)
}

pub fn draw(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let rect = ui.max_rect();
    let target = tint(app, pv).unwrap_or(theme::TINT);
    let tint = super::animate_color(ui.ctx(), egui::Id::unique("now_playing_tint"), target);

    let back = || Action::Navigate(app.previous_view.clone());
    if ui.input(|i| i.key_pressed(egui::Key::Escape))
        && !ui.ctx().egui_wants_keyboard_input()
        && !egui::Popup::is_any_open(ui.ctx())
    {
        actions.push(back());
    }

    let wide = rect.width() >= WIDE;
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + TOP_H), rect.max);
    let main = if wide { body.with_max_x(body.right() - SIDE_W - 48.0) } else { body };

    // Pochette : la plus grande possible, en gardant la place des commandes.
    let cover = (main.height() - BELOW_COVER - 48.0).min(main.width() - 96.0).clamp(160.0, 440.0);
    let block_w = cover.max(420.0).min(main.width() - 64.0);
    let top = main.top() + ((main.height() - cover - BELOW_COVER) / 2.0).max(8.0);
    let cover_rect = Rect::from_center_size(pos2(main.center().x, top + cover / 2.0), Vec2::splat(cover));

    paint_background(ui.painter(), rect, cover_rect.center(), tint);

    top_bar(app, ui, pv, rect.with_max_y(rect.top() + TOP_H), actions, back());

    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
    // Ombre douce sous la pochette.
    ui.painter().add(
        egui::Shadow { offset: [0, 18], blur: 48, spread: 0, color: Color32::from_black_alpha(150) }
            .as_shape(cover_rect, CornerRadius::same(theme::RADIUS_XL)),
    );
    let big = pv.current.as_ref().and_then(big_cover);
    super::rounded_cover(&mut child, big.as_deref(), cover, f32::from(theme::RADIUS_XL));

    let block = Rect::from_min_max(
        pos2(main.center().x - block_w / 2.0, cover_rect.bottom() + 22.0),
        pos2(main.center().x + block_w / 2.0, main.bottom()),
    );
    let mut y = title_block(app, ui, pv, block, actions);
    y = progress(ui, pv, block.with_min_y(y), actions);
    controls(ui, pv, pos2(block.center().x, y + PLAY_D / 2.0), actions);

    if wide {
        let side = Rect::from_min_max(
            pos2(body.right() - SIDE_W - 24.0, body.top() + 8.0),
            pos2(body.right() - 24.0, body.bottom() - 24.0),
        );
        up_next_panel(app, ui, pv, side, actions);
    }
}

/// Fond : noir violacé, avec une lueur de la couleur `tint` centrée sur la
/// pochette (maillage en anneaux, sans texture).
fn paint_background(painter: &egui::Painter, rect: Rect, center: egui::Pos2, tint: Color32) {
    painter.rect_filled(rect, 0.0, theme::BG);
    let radius = vec2(rect.width() * 0.7, rect.height() * 0.85);
    painter.add(radial_mesh(center, radius, brighten(tint, 1.3), theme::BG));
}

/// Couleur éclaircie (`factor` > 1), pour le cœur de la lueur.
fn brighten(c: Color32, factor: f32) -> Color32 {
    let ch = |v: u8| (f32::from(v) * factor).min(255.0) as u8;
    Color32::from_rgb(ch(c.r()), ch(c.g()), ch(c.b()))
}

/// Dégradé radial (ellipse de rayons `radius`) de `inner` au centre vers
/// `outer` au bord, adouci (smoothstep) pour éviter un anneau visible.
fn radial_mesh(center: egui::Pos2, radius: Vec2, inner: Color32, outer: Color32) -> Mesh {
    const SEGMENTS: u32 = 72;
    const RINGS: u32 = 8;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, inner);
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        let color = widgets::mix(inner, outer, t * t * (3.0 - 2.0 * t));
        for s in 0..SEGMENTS {
            let a = s as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            mesh.colored_vertex(center + vec2(a.cos() * radius.x, a.sin() * radius.y) * t, color);
        }
    }
    let at = |ring: u32, s: u32| 1 + (ring - 1) * SEGMENTS + s % SEGMENTS;
    for s in 0..SEGMENTS {
        mesh.add_triangle(0, at(1, s), at(1, s + 1));
        for ring in 1..RINGS {
            let (a, b) = (at(ring, s), at(ring, s + 1));
            let (c, d) = (at(ring + 1, s), at(ring + 1, s + 1));
            mesh.add_triangle(a, c, b);
            mesh.add_triangle(b, c, d);
        }
    }
    mesh
}

/// ⌄ pour revenir, d'où vient la lecture, volume et file d'attente.
fn top_bar(app: &App, ui: &mut Ui, pv: &PlayerView, bar: Rect, actions: &mut Vec<Action>, back: Action) {
    let inner = bar.shrink2(vec2(20.0, 10.0));
    let mut left = ui.new_child(
        egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    if widgets::icon_button(&mut left, icon::CARET_DOWN, false, false, "Réduire (Échap)").clicked() {
        actions.push(back);
    }

    let painter = ui.painter();
    let caption = match &pv.source {
        Some(_) => "LECTURE DEPUIS",
        None => "EN LECTURE",
    };
    let c = widgets::line(painter, caption, size::CAPTION, weight::SEMIBOLD, theme::MUTED, 300.0);
    let source = pv.source.as_deref().unwrap_or_default();
    let s = widgets::line(painter, source, size::BODY, weight::SEMIBOLD, theme::TEXT, 360.0);
    let h = c.size().y + if source.is_empty() { 0.0 } else { s.size().y + 2.0 };
    let y = bar.center().y - h / 2.0;
    painter.galley(pos2(bar.center().x - c.size().x / 2.0, y), c.clone(), theme::MUTED);
    if !source.is_empty() {
        painter.galley(pos2(bar.center().x - s.size().x / 2.0, y + c.size().y + 2.0), s, theme::TEXT);
    }

    let mut right = ui.new_child(
        egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right.spacing_mut().item_spacing.x = 6.0;
    let count = app.queue_cache.1.len();
    if widgets::icon_button(&mut right, icon::QUEUE, false, false, &format!("File d'attente ({count})"))
        .clicked()
    {
        actions.push(Action::Navigate(View::Queue));
    }
    right.add_space(10.0);
    let volume = pv.config.volume;
    let slider = widgets::slider(&mut right, volume, 120.0, theme::TEXT, true);
    if let Some(v) = slider.dragging.or(slider.committed) {
        actions.push(Action::Player(Command::SetVolume(v)));
    }
    let speaker = if volume == 0.0 { icon::SPEAKER_X } else { icon::SPEAKER_HIGH };
    right.label(theme::ic(speaker, size::ICON).color(theme::ICON)).on_hover_text("Volume");

    // Minuterie de sommeil armée (réglable depuis le menu « ⋯ » du lecteur).
    if let Some(sleep) = &pv.sleep {
        right.add_space(14.0);
        let tip = player_bar::sleep_tip(sleep);
        right
            .label(
                theme::text(player_bar::sleep_label(sleep), size::SMALL, weight::SEMIBOLD)
                    .color(theme::ACCENT),
            )
            .on_hover_text(&tip);
        right.label(theme::ic(icon::MOON, size::SMALL).color(theme::ACCENT)).on_hover_text(tip);
    }
}

/// Titre, artiste et ♥ ; renvoie le bas du bloc.
fn title_block(app: &App, ui: &mut Ui, pv: &PlayerView, block: Rect, actions: &mut Vec<Action>) -> f32 {
    let row = Rect::from_min_size(block.min, vec2(block.width(), 56.0));
    let text_w = row.width() - 56.0;
    let painter = ui.painter();
    let (title, artist, color) = match (&pv.current, &pv.error) {
        (Some(t), None) => (t.title.as_str(), t.artist.as_str(), theme::MUTED),
        (Some(t), Some(e)) => (t.title.as_str(), e.as_str(), theme::DANGER),
        (None, _) => ("Rien en lecture", "Lance un titre depuis l'accueil ou une playlist.", theme::MUTED),
    };
    let t = widgets::line(painter, title, size::TITLE + 4.0, weight::BOLD, theme::TEXT, text_w);
    painter.galley(row.min, t.clone(), theme::TEXT);
    let a = widgets::line(painter, artist, size::SUBTITLE - 2.0, weight::REGULAR, color, text_w);
    painter.galley(pos2(row.left(), row.top() + t.size().y + 4.0), a, color);

    if let Some(track) = &pv.current {
        let liked = app.liked_ids.contains(&track.video_id);
        let mut child = ui.new_child(
            egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        let tip = if liked { "Retirer des titres aimés" } else { "J'aime" };
        if widgets::icon_button(&mut child, icon::HEART, liked, liked, tip).clicked() {
            actions.push(Action::SetLiked(track.clone(), !liked));
        }
    }
    row.bottom() + 18.0
}

/// Curseur de progression et temps ; renvoie le bas du bloc.
fn progress(ui: &mut Ui, pv: &PlayerView, block: Rect, actions: &mut Vec<Action>) -> f32 {
    let total = pv.duration.unwrap_or_default().as_secs_f32();
    let current = pv.position.as_secs_f32().min(total.max(0.0));
    let fraction = if total > 0.0 { current / total } else { 0.0 };
    // Le rail est 6 px plus court de chaque côté : on élargit pour l'aligner.
    let bar = Rect::from_min_size(pos2(block.left() - 6.0, block.top()), vec2(block.width() + 12.0, 16.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar));
    let enabled = total > 0.0 && pv.current.is_some();
    let out = widgets::slider(&mut child, fraction, bar.width(), Color32::WHITE, enabled);
    if let Some(f) = out.committed {
        actions.push(Action::Player(Command::Seek(Duration::from_secs_f32(f * total))));
    }
    let shown = out.dragging.map_or(current, |f| f * total);

    let painter = ui.painter();
    let y = bar.bottom() + 4.0;
    let (now, end) = if enabled {
        (format_duration(shown as u64), format_duration(total as u64))
    } else {
        ("0:00".to_owned(), "0:00".to_owned())
    };
    let font = FontId::proportional(size::CAPTION);
    painter.text(pos2(block.left(), y), Align2::LEFT_TOP, now, font.clone(), theme::MUTED);
    painter.text(pos2(block.right(), y), Align2::RIGHT_TOP, end, font, theme::MUTED);
    bar.bottom() + 22.0 + 14.0
}

/// Aléatoire, précédent, lecture, suivant, répéter, centrés sur `center`.
fn controls(ui: &mut Ui, pv: &PlayerView, center: egui::Pos2, actions: &mut Vec<Action>) {
    let gap = 18.0;
    let width = 4.0 * 44.0 + PLAY_D + 4.0 * gap;
    let rect = Rect::from_center_size(center, vec2(width, PLAY_D));
    let mut row = ui.new_child(
        egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = gap;
    let cfg = &pv.config;
    let tip = if cfg.shuffle { "Désactiver l'aléatoire" } else { "Aléatoire" };
    if widgets::icon_button(&mut row, icon::SHUFFLE, cfg.shuffle, false, tip).clicked() {
        actions.push(Action::Player(Command::SetShuffle(!cfg.shuffle)));
    }
    if widgets::icon_button(&mut row, icon::SKIP_BACK, false, true, "Précédent (Ctrl+←)").clicked() {
        actions.push(Action::Player(Command::Prev));
    }
    let main = if pv.loading {
        icon::CIRCLE_NOTCH
    } else if pv.playing {
        icon::PAUSE
    } else {
        icon::PLAY
    };
    if widgets::round_button(
        &mut row,
        main,
        Color32::WHITE,
        theme::ON_ACCENT,
        PLAY_D,
        "Lecture / Pause (Espace)",
    )
    .clicked()
    {
        actions.push(Action::Player(Command::Toggle));
    }
    if widgets::icon_button(&mut row, icon::SKIP_FORWARD, false, true, "Suivant (Ctrl+→)").clicked() {
        actions.push(Action::Player(Command::Next));
    }
    let (repeat_icon, tip) = match cfg.repeat {
        Repeat::Off => (icon::REPEAT, "Répéter : non"),
        Repeat::All => (icon::REPEAT, "Répéter : toute la file"),
        Repeat::One => (icon::REPEAT_ONCE, "Répéter : ce titre"),
    };
    if widgets::icon_button(&mut row, repeat_icon, cfg.repeat != Repeat::Off, false, tip).clicked() {
        actions.push(Action::Player(Command::CycleRepeat));
    }
}

/// Panneau « À suivre » : les prochains titres de la file et un lien vers
/// la file complète.
fn up_next_panel(app: &App, ui: &mut Ui, pv: &PlayerView, rect: Rect, actions: &mut Vec<Action>) {
    // Fond posé après coup, à la hauteur du contenu.
    let background = ui.painter().add(egui::Shape::Noop);
    let inner = rect.shrink(16.0);
    let mut child =
        ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.label(theme::text("À suivre", size::SUBTITLE, weight::BOLD));
    ui.add_space(8.0);

    let queue = &app.queue_cache.1;
    let range = up_next(queue.len(), pv.current_index);
    if range.is_empty() {
        let msg = if pv.config.radio {
            "La radio ajoutera des titres semblables."
        } else {
            "Rien après ce titre."
        };
        ui.label(theme::text(msg, size::BODY, weight::REGULAR).color(theme::MUTED));
    }
    for i in range {
        if next_row(ui, &queue[i]).clicked() {
            actions.push(Action::Player(Command::Jump(i)));
        }
    }
    ui.add_space(10.0);
    let label = match queue.len() {
        0 | 1 => "Voir la file d'attente".to_owned(),
        n => format!("Voir la file d'attente ({n} titres)"),
    };
    if widgets::button(ui, widgets::Kind::Ghost, Some(icon::QUEUE), &label, true).clicked() {
        actions.push(Action::Navigate(View::Queue));
    }
    let height = ui.min_rect().height() + 32.0;
    ui.painter().set(
        background,
        egui::Shape::rect_filled(
            rect.with_max_y(rect.top() + height),
            theme::RADIUS_XL,
            Color32::from_black_alpha(70),
        ),
    );
}

/// Ligne compacte de « À suivre » : pochette, titre, artiste, durée.
fn next_row(ui: &mut Ui, track: &Track) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let t = widgets::hover_t(ui, &resp);
    ui.painter().rect_filled(
        rect,
        theme::RADIUS_M,
        widgets::mix(Color32::TRANSPARENT, Color32::from_white_alpha(14), t),
    );
    let cover_rect = Rect::from_min_size(rect.min + vec2(6.0, 6.0), Vec2::splat(44.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
    super::rounded_cover(&mut child, track.thumbnail.as_deref(), 44.0, f32::from(theme::RADIUS_S));

    let painter = ui.painter();
    let duration = track.duration.map(format_duration).unwrap_or_default();
    let d = widgets::line(painter, &duration, size::SMALL, weight::REGULAR, theme::MUTED, 60.0);
    let dw = d.size().x;
    painter.galley(pos2(rect.right() - 10.0 - dw, rect.center().y - d.size().y / 2.0), d, theme::MUTED);
    let x = cover_rect.right() + 12.0;
    let w = (rect.right() - 10.0 - dw - 12.0 - x).max(0.0);
    let title = widgets::line(painter, &track.title, size::BODY, weight::SEMIBOLD, theme::TEXT, w);
    let artist = widgets::line(painter, &track.artist, size::SMALL, weight::REGULAR, theme::MUTED, w);
    let h = title.size().y + 2.0 + artist.size().y;
    let y = rect.center().y - h / 2.0;
    let title_h = title.size().y;
    painter.galley(pos2(x, y), title, theme::TEXT);
    painter.galley(pos2(x, y + title_h + 2.0), artist, theme::MUTED);
    resp.on_hover_text("Lire")
}

#[cfg(test)]
mod tests {
    use super::{UP_NEXT, up_next};

    #[test]
    fn up_next_follows_the_current_track() {
        assert_eq!(up_next(20, Some(3)), 4..4 + UP_NEXT);
        // Fin de file : ce qui reste, puis rien.
        assert_eq!(up_next(10, Some(7)), 8..10);
        assert!(up_next(10, Some(9)).is_empty());
        // Rien en cours (file restaurée, pas encore lancée) : depuis le début.
        assert_eq!(up_next(3, None), 0..3);
        assert!(up_next(0, None).is_empty());
    }
}
