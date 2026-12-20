//! Dessin de l'interface. Chaque vue reçoit l'application en lecture et
//! pousse des [`Action`] que `App` applique ensuite.

pub mod artist;
pub mod artists;
pub mod avatar;
pub mod cover_color;
pub mod covers;
pub mod engine;
pub mod hologram;
pub mod home;
pub mod kit;
pub mod login;
pub mod lyrics;
pub mod now_playing;
pub mod pages;
pub mod player_bar;
pub mod playlist_dialog;
pub mod queue;
pub mod scene;
pub mod search;
pub mod settings;
pub mod sidebar;
pub mod theme;
pub mod title_bar;
pub mod track_list;
pub mod views;
pub mod widgets;

use crate::api::Track;
use crate::app::{Action, App, ToastKind, View};
use crate::config::Config;
use crate::player::Command;
use crate::player::sleep::SleepStatus;
use egui::{Align2, Color32, Event, FontId, Key, PointerButton, Rect, Sense, Ui, Vec2, pos2, vec2};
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

/// Hauteur d'une ligne de titre ou d'artiste.
pub const ROW_HEIGHT: f32 = 54.0;
/// En dessous, la barre latérale se réduit aux icônes, sans bouton pour la
/// déplier.
const COMPACT: f32 = 920.0;
/// En dessous, la file d'attente est une page et non un panneau.
pub const SIDE_QUEUE: f32 = 1000.0;
/// Largeur du panneau « File d'attente ».
const QUEUE_W: f32 = 264.0;
/// Bandeau du haut de la zone centrale : retour, suivant, titre ou recherche.
const HEAD_H: f32 = 60.0;

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    // La barre de titre passe avant tout : les vues se placent en dessous.
    title_bar::draw(ui);
    title_bar_focus(ui);
    draw_view(app, ui, actions);
    // Après les vues, pour que le curseur de redimensionnement l'emporte.
    title_bar::resize_edges(ui.ctx());
}

fn draw_view(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    if app.view == View::Login {
        egui::CentralPanel::default().show(ui, |ui| login::draw(app, ui, actions));
        return;
    }
    let pv = player_view(app);
    app.artists.track_seen(pv.current.as_ref(), pv.playing);
    if pv.playing || pv.sleep.is_some() {
        // Avance de la barre de progression, sans redessiner en continu.
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
    let hologram = app.view == View::NowPlaying && pv.config.hologram;
    app.player.scope.listen(hologram || pv.config.avatar);
    if !pv.config.avatar {
        app.avatar.leave();
    }
    if app.playlist_dialog.is_some() {
        playlist_dialog::draw(app, ui, actions);
    } else {
        shortcuts(ui, app, &pv, actions);
    }

    if app.view == View::NowPlaying {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG))
            .show(ui, |ui| now_playing::draw(app, ui, &pv, actions));
        let screen = ui.ctx().content_rect();
        draw_toasts(app, ui, egui::pos2(screen.center().x, screen.bottom() - 24.0));
        return;
    }
    shell(app, ui, &pv, actions);
}

/// Contour de focus des boutons de fenêtre, les premiers atteints par Tab.
fn title_bar_focus(ui: &Ui) {
    let bar = egui::Id::unique("title_bar");
    let ids = ["minimize", "maximize", "restore", "close"].map(|b| bar.with(b));
    for id in ids {
        if let Some(r) = ui.ctx().read_response(id) {
            kit::focus_ring(ui, &r, r.rect.shrink(3.0), theme::RADIUS_S);
        }
    }
}

fn shell(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let gap = theme::GAP;
    let all = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(all.min + vec2(gap, 0.0), all.max - vec2(gap, gap));

    let narrow = all.width() < COMPACT;
    let compact = narrow || pv.config.sidebar_collapsed;
    let side = area.with_max_x(area.left() + if compact { sidebar::COMPACT_W } else { sidebar::W });
    // Dans une fenêtre étroite, la barre reste réduite : pas de bouton.
    let toggle = (!narrow).then_some(pv.config.sidebar_collapsed);
    sidebar::draw(app, ui, side, compact, toggle, actions);

    let mut content = area.with_min_x(side.right() + gap);
    if app.queue_open && all.width() >= SIDE_QUEUE {
        let queue = content.with_min_x(content.right() - QUEUE_W);
        content.set_right(queue.left() - gap);
        ui.painter().rect_filled(queue, theme::RADIUS_XL, theme::PANEL);
        let mut child = child(ui, queue.shrink2(vec2(10.0, 14.0)));
        queue::draw(app, &mut child, pv, actions);
    }

    let target = views::header_tint(app).unwrap_or(theme::TINT);
    let tint = animate_color(ui.ctx(), egui::Id::unique("content_tint"), target);
    paint_content_background(ui.painter(), content, tint, (content.height() * 0.5).min(340.0));

    // La page s'arrête au-dessus du lecteur : rien n'est jamais caché dessous.
    let w = (content.width() - 24.0).min(960.0);
    let y = content.bottom() - 12.0 - player_bar::HEIGHT;
    let bar = Rect::from_min_size(pos2(content.center().x - w / 2.0, y), vec2(w, player_bar::HEIGHT));
    player_bar::draw(app, ui, bar, pv, actions);
    let bottom = y - 4.0;
    let head = Rect::from_min_size(content.min + vec2(16.0, 6.0), vec2(content.width() - 32.0, HEAD_H - 6.0));
    let body = Rect::from_min_max(
        pos2(content.left() + 24.0, content.top() + HEAD_H),
        pos2(content.right() - 12.0, bottom),
    );
    pages::draw(app, ui, head, body, pv, actions);

    // Fondu au bord bas : on voit que la liste continue.
    let fade =
        Rect::from_min_max(pos2(content.left(), body.bottom() - 28.0), pos2(content.right(), body.bottom()));
    ui.painter().add(egui::Shape::gradient_rect(
        fade,
        egui::epaint::Direction::TopDown,
        [egui::Color32::TRANSPARENT, theme::CONTENT],
    ));
    if pv.config.avatar {
        avatar::draw(app, ui, body, pv);
    }
    draw_toasts(app, ui, pos2(content.center().x, body.bottom() - 8.0));
}

/// Marge à donner aux `ScrollArea` des pages.
pub fn scroll_margin() -> egui::Margin {
    egui::Margin { right: 14, bottom: 32, ..Default::default() }
}

/// `Ui` enfant posée dans `rect`, rognée à ce rectangle.
fn child(ui: &mut Ui, rect: Rect) -> Ui {
    let mut c =
        ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
    c.set_clip_rect(rect.expand2(vec2(8.0, 0.0)).intersect(ui.clip_rect()));
    c
}

fn player_view(app: &mut App) -> PlayerView {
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

/// Raccourcis clavier et boutons latéraux de la souris. Ils restent actifs après un Tab : seule la saisie les arrête.
fn shortcuts(ui: &Ui, app: &App, pv: &PlayerView, actions: &mut Vec<Action>) {
    let typing = ui.ctx().text_edit_focused();
    let focused = ui.ctx().egui_wants_keyboard_input();
    // Ces pages ont un champ de filtre, qui prend Ctrl+F (voir `views::filter_keys`).
    let filterable = matches!(app.view, View::Liked | View::Playlist(_) | View::Album(_) | View::Artists);
    ui.input(|i| {
        for e in &i.events {
            if let Event::PointerButton { button, pressed: true, .. } = e {
                match button {
                    PointerButton::Extra1 => actions.push(Action::Back),
                    PointerButton::Extra2 => actions.push(Action::Forward),
                    _ => {}
                }
            }
        }
        if i.modifiers.command && i.key_pressed(Key::F) && !filterable {
            actions.push(Action::FocusSearch);
        }
        if typing {
            return;
        }
        // Sur un bouton qui a le focus, Espace appuie sur ce bouton seulement.
        if i.key_pressed(Key::Space) && !focused {
            actions.push(Action::Player(Command::Toggle));
        }
        let arrow = |k: Key, alt: Action, ctrl: Command, plain: Command| {
            if !i.key_pressed(k) {
                None
            } else if i.modifiers.alt {
                Some(alt)
            } else if i.modifiers.command {
                Some(Action::Player(ctrl))
            } else {
                Some(Action::Player(plain))
            }
        };
        actions.extend(arrow(Key::ArrowLeft, Action::Back, Command::Prev, Command::SeekBy(-10.0)));
        actions.extend(arrow(Key::ArrowRight, Action::Forward, Command::Next, Command::SeekBy(10.0)));
        for (k, d) in [(Key::ArrowUp, VOLUME_STEP), (Key::ArrowDown, -VOLUME_STEP)] {
            if i.key_pressed(k) && !focused {
                let v = step_volume(pv.config.volume, d);
                actions.push(Action::Player(Command::SetVolume(v)));
            }
        }
        if i.key_pressed(Key::M) {
            actions.push(Action::ToggleMute);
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
            let texture = covers::load(ui.ctx(), url, size);
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
            ui.painter().rect_filled(rect, radius, theme::PLACEHOLDER);
            if let Some(texture) = texture {
                egui::Image::new(texture)
                    .uv(square_crop(texture.size))
                    .maintain_aspect_ratio(false)
                    .corner_radius(radius)
                    .paint_at(ui, rect);
            }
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

#[cfg(test)]
mod tests {
    use super::{square_crop, step_volume};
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
