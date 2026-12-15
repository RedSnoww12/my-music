//! Dessin de l'interface. Chaque vue reçoit l'application en lecture et
//! pousse des [`Action`] que `App` applique ensuite.

pub mod cover_color;
pub mod home;
pub mod login;
pub mod now_playing;
pub mod player_bar;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod title_bar;
pub mod views;
pub mod widgets;

use crate::api::{PlaylistInfo, Track, format_duration};
use crate::app::{Action, App, ToastKind, View};
use crate::config::Config;
use crate::player::Command;
use crate::player::sleep::SleepStatus;
use egui::{Align2, Color32, FontId, RichText, Sense, Ui, Vec2, vec2};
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
    /// Playlist, album ou artiste d'où vient la lecture.
    pub source: Option<String>,
    /// Minuterie de sommeil armée.
    pub sleep: Option<SleepStatus>,
}

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    // La barre de titre passe avant tout : les vues se placent en dessous.
    title_bar::draw(ui);
    draw_view(app, ui, actions);
    // Après les vues, pour que le curseur de redimensionnement l'emporte.
    title_bar::resize_edges(ui.ctx());
}

fn draw_view(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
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
            source: s.source.as_ref().map(|c| c.title().to_owned()),
            sleep: s.sleep,
        }
    };
    app.track_seen(pv.current.as_ref(), pv.playing);
    if pv.playing || pv.sleep.is_some() {
        // Avance de la barre de progression, sans redessiner en continu.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
    // Sur une liste de titres et dans l'onglet Artistes, Ctrl+F place le curseur
    // dans le champ de filtre (voir `views::filter_field` et `views::search_pill`).
    let has_filter = matches!(app.view, View::Liked | View::Playlist(_) | View::Album(_) | View::Artists);
    handle_shortcuts(ui, &pv, has_filter, actions);

    if app.view == View::NowPlaying {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ui, |ui| now_playing::draw(app, ui, &pv, actions));
        let screen = ui.ctx().content_rect();
        draw_toasts(app, ui, egui::pos2(screen.center().x, screen.bottom() - 24.0));
        return;
    }

    // Haut de la zone centrale teinté par la pochette de la page ouverte,
    // avec un fondu quand la couleur arrive ou change.
    let target = views::header_tint(app).unwrap_or(theme::TINT);
    let tint = animate_color(ui.ctx(), egui::Id::unique("content_tint"), target);
    let collection = matches!(app.view, View::Liked | View::Playlist(_) | View::Album(_) | View::Artist(_));
    let fade = if collection { 420.0 } else { 260.0 };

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
            paint_content_background(ui.painter(), rect, tint, fade);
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
    draw_toasts(app, ui, egui::pos2(content.center().x, player_bar::top(content) - 12.0));
}

/// Largeur de la barre latérale, marge comprise.
pub(super) const SIDEBAR_W: f32 = 264.0;

/// Place laissée sous les listes pour que le lecteur flottant ne cache
/// pas la dernière ligne.
pub const PLAYER_SPACE: i8 = 110;

/// Marge à donner aux `ScrollArea` de la zone centrale.
pub fn scroll_margin() -> egui::Margin {
    egui::Margin { bottom: PLAYER_SPACE, right: 8, ..Default::default() }
}

/// Fond de la zone centrale : panneau arrondi, teinté (`tint`) en haut et
/// qui s'efface sur `height` px.
fn paint_content_background(painter: &egui::Painter, rect: egui::Rect, tint: Color32, height: f32) {
    let r = theme::RADIUS_XL;
    painter.rect_filled(rect, r, theme::CONTENT);
    let top = egui::Rect::from_min_size(rect.min, vec2(rect.width(), f32::from(r)));
    painter.rect_filled(top, egui::CornerRadius { nw: r, ne: r, sw: 0, se: 0 }, tint);
    let fade = egui::Rect::from_min_max(
        egui::pos2(rect.left(), top.bottom()),
        egui::pos2(rect.right(), (rect.top() + height).min(rect.bottom())),
    );
    if fade.height() > 0.0 {
        painter.add(egui::Shape::gradient_rect(
            fade,
            egui::epaint::Direction::TopDown,
            [tint, theme::CONTENT],
        ));
    }
}

/// Couleur qui glisse vers `target` en 0,4 s (un canal animé par composante).
fn animate_color(ctx: &egui::Context, id: egui::Id, target: Color32) -> Color32 {
    let ch = |i: usize, v: u8| ctx.animate_value_with_time(id.with(i), f32::from(v), 0.4).round() as u8;
    Color32::from_rgb(ch(0, target.r()), ch(1, target.g()), ch(2, target.b()))
}

fn handle_shortcuts(ui: &Ui, pv: &PlayerView, has_filter: bool, actions: &mut Vec<Action>) {
    ui.input(|i| {
        if !has_filter && i.modifiers.command && i.key_pressed(egui::Key::F) {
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
        let step = match (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)) {
            (true, false) => VOLUME_STEP,
            (false, true) => -VOLUME_STEP,
            _ => 0.0,
        };
        if step != 0.0 {
            actions.push(Action::Player(Command::SetVolume(step_volume(pv.config.volume, step))));
        }
    });
}

/// Pas des raccourcis ↑ / ↓ : 5 % du volume.
const VOLUME_STEP: f32 = 0.05;

/// Volume après un pas de `delta`, arrondi au pourcent (pas de dérive après
/// plusieurs appuis) et borné entre 0 et 100 %.
fn step_volume(volume: f32, delta: f32) -> f32 {
    ((volume + delta) * 100.0).round().clamp(0.0, 100.0) / 100.0
}

/// Fond des notifications, un cran plus clair que la pilule.
const TOAST_FILL: Color32 = Color32::from_rgb(46, 40, 64);
/// Bord des notifications.
const TOAST_LINE: Color32 = Color32::from_rgb(74, 68, 98);
/// Hauteur d'une notification (une ligne).
const TOAST_H: f32 = 46.0;

/// Notifications empilées au-dessus du lecteur : `bottom` est le milieu de
/// leur bord bas. La plus récente est la plus basse, près du lecteur.
fn draw_toasts(app: &App, ui: &Ui, bottom: egui::Pos2) {
    if app.toasts.is_empty() {
        return;
    }
    // Une zone par notification, centrée sur `bottom` : leur hauteur est
    // fixe (une ligne), on les empile donc sans mesurer.
    let step = TOAST_H + 8.0;
    for (i, toast) in app.toasts.iter().rev().take(4).enumerate() {
        let (icon, color) = match toast.kind {
            ToastKind::Success => (theme::icon::CHECK, theme::SUCCESS),
            ToastKind::Info => (theme::icon::INFO, theme::ACCENT),
            ToastKind::Error => (theme::icon::WARNING, theme::DANGER),
        };
        egui::Area::new(egui::Id::unique("toast").with(i))
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(bottom - vec2(0.0, step * i as f32))
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::new()
                    .fill(TOAST_FILL)
                    .stroke(egui::Stroke::new(1.0, TOAST_LINE))
                    .corner_radius(14)
                    .inner_margin(egui::Margin { left: 10, right: 16, top: 8, bottom: 8 })
                    .shadow(egui::Shadow {
                        offset: [0, 10],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(120),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            ui.painter().circle_filled(rect.center(), 14.0, color.gamma_multiply(0.2));
                            ui.painter().text(
                                rect.center(),
                                Align2::CENTER_CENTER,
                                icon,
                                FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                                color,
                            );
                            ui.add(
                                egui::Label::new(
                                    theme::text(&toast.text, theme::size::BODY, theme::weight::MEDIUM)
                                        .color(theme::TEXT),
                                )
                                .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    });
            });
    }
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
    /// Album dans sa propre colonne (pages de listes) plutôt que sous le titre.
    pub album_column: bool,
}

pub const ROW_HEIGHT: f32 = 54.0;

/// Marge intérieure gauche et droite d'une ligne de titre.
const ROW_PAD: f32 = 8.0;
/// Case du numéro.
const NUM_W: f32 = 28.0;
/// Bloc de droite (♥, durée, ⋯).
const RIGHT_W: f32 = 170.0;
/// Distance entre le bord droit intérieur et le centre de la durée.
const DURATION_CENTER: f32 = 36.0 + 2.0 + 22.0;

/// Largeur de la colonne « Album » pour une ligne de `width` px, ou `None`
/// si la place manque (fenêtre étroite) : l'album repasse sous le titre.
pub fn album_column(width: f32) -> Option<f32> {
    (width >= 700.0).then(|| (width * 0.28).clamp(140.0, 320.0))
}

/// En-têtes des colonnes (#, Titre, Album, durée), alignés sur [`track_row`].
pub fn column_header(ui: &mut Ui, with_album: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let painter = ui.painter();
    let font = FontId::proportional(theme::size::SMALL);
    let y = rect.center().y - 2.0;
    let left = rect.left() + ROW_PAD;
    let label = |x: f32, text: &str, align: Align2| {
        painter.text(egui::pos2(x, y), align, text, font.clone(), theme::MUTED);
    };
    label(left + NUM_W / 2.0, "#", Align2::CENTER_CENTER);
    label(left + NUM_W + 8.0, "Titre", Align2::LEFT_CENTER);
    if with_album && let Some(w) = album_column(rect.width()) {
        label(rect.right() - ROW_PAD - RIGHT_W - w, "Album", Align2::LEFT_CENTER);
    }
    painter.text(
        egui::pos2(rect.right() - ROW_PAD - DURATION_CENTER, y),
        Align2::CENTER_CENTER,
        theme::icon::CLOCK,
        FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        theme::MUTED,
    );
    let line_y = rect.bottom() - 4.0;
    painter.hline(rect.x_range(), line_y, egui::Stroke::new(1.0, theme::BORDER));
}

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

    let album_w = if ctx.album_column { album_column(width) } else { None };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(ROW_PAD, 5.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    // Espacement du thème, pas celui de l'appelant : la file le met à 0 pour
    // coller sa poignée, ce qui collait la pochette au titre.
    child.spacing_mut().item_spacing.x = ui.ctx().global_style().spacing.item_spacing.x;
    let mut play = false;
    if let Some(n) = number {
        let (cell, _) = child.allocate_exact_size(vec2(NUM_W, 28.0), Sense::hover());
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
    let text_width = (child.available_width() - RIGHT_W - album_w.unwrap_or(0.0)).max(80.0);
    child.allocate_ui_with_layout(vec2(text_width, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(text_width);
        ui.spacing_mut().item_spacing.y = 2.0;
        let title = theme::text(&track.title, theme::size::BODY_L, theme::weight::SEMIBOLD)
            .color(if is_current { theme::ACCENT } else { theme::TEXT });
        ui.add(egui::Label::new(title).truncate());
        let sub = match &track.album {
            Some(a) if !a.is_empty() && album_w.is_none() => format!("{} • {}", track.artist, a),
            _ => track.artist.clone(),
        };
        ui.add(egui::Label::new(RichText::new(sub).color(theme::MUTED)).truncate());
    });
    if let Some(w) = album_w
        && let Some(album) = track.album.as_deref()
    {
        let painter = ui.painter();
        let x = rect.right() - ROW_PAD - RIGHT_W - w;
        let galley =
            widgets::line(painter, album, theme::size::BODY, theme::weight::REGULAR, theme::MUTED, w - 16.0);
        painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, theme::MUTED);
    }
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
    if ui.button("Copier le lien").clicked() {
        actions.push(Action::CopyLink(track.clone()));
        ui.close();
    }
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
    use super::{album_column, square_crop, step_volume};
    use egui::{Rect, pos2, vec2};

    #[test]
    fn album_column_only_when_wide() {
        assert_eq!(album_column(600.0), None);
        assert_eq!(album_column(700.0), Some(196.0));
        assert_eq!(album_column(2000.0), Some(320.0));
    }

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

    #[test]
    fn volume_steps_are_bounded() {
        assert!((step_volume(0.5, 0.05) - 0.55).abs() < 1e-6);
        assert!((step_volume(0.5, -0.05) - 0.45).abs() < 1e-6);
        assert!((step_volume(0.98, 0.05) - 1.0).abs() < 1e-6);
        assert!(step_volume(0.02, -0.05).abs() < 1e-6);
        // Pas de dérive : vingt appuis depuis 0 mènent exactement à 100 %.
        let v = (0..20).fold(0.0, |v, _| step_volume(v, 0.05));
        assert!((v - 1.0).abs() < 1e-6);
    }
}
