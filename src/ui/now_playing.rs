//! « En lecture » : pochette au centre et file à droite dans une grande
//! fenêtre ; pochette à gauche et commandes à droite dans une petite. Ou bien,
//! au choix, l'hologramme ou la scène des danseurs (`Scene`). Les paroles
//! prennent la place de la file, et « Mon avatar » celle des deux (`Side`).

use super::kit::{self, Btn, Link};
use super::player_bar;
use super::theme::{self, icon, size, weight};
use super::{PlayerView, animate_color, rounded_cover, widgets};
use crate::api::{Track, resize_google_thumb};
use crate::app::{Action, App};
use crate::player::Command;
use egui::epaint::Mesh;
use egui::{Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};

pub const TOP_H: f32 = 56.0;
const SIDE_W: f32 = 340.0;
/// Titre, artiste, curseur et commandes.
const BLOCK_H: f32 = 190.0;

/// Ce qui occupe le milieu de l'écran.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Cover,
    Hologram,
    Avatar,
}

impl Scene {
    fn of(pv: &PlayerView) -> Self {
        match (pv.config.avatar, pv.config.hologram) {
            (true, _) => Self::Avatar,
            (false, true) => Self::Hologram,
            _ => Self::Cover,
        }
    }
}

/// Le panneau ouvert à droite, s'il y en a un. Un seul à la fois : le dernier ouvert.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Queue,
    Lyrics,
    Dressing,
}

impl Side {
    fn of(app: &App, scene: Scene) -> Option<Self> {
        if app.lyrics.open {
            Some(Self::Lyrics)
        } else if app.queue_open {
            Some(Self::Queue)
        } else if scene == Scene::Avatar && app.avatar.panel.open {
            Some(Self::Dressing)
        } else {
            None
        }
    }
}

pub fn draw(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let rect = ui.max_rect();
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ui.ctx()) {
        actions.push(Action::Back);
    }
    let shown = Scene::of(pv);
    let open = Side::of(app, shown);
    if open != Some(Side::Dressing) {
        app.avatar.panel.close();
    }
    if shown != Scene::Cover {
        // Le panneau réduit la scène au lieu de la cacher.
        let mut scene = rect;
        if let Some(open) = open {
            let wide = if open == Side::Dressing { SIDE_W + 90.0 } else { SIDE_W };
            let side = Rect::from_min_max(
                pos2(rect.right() - wide.min(rect.width() * 0.45), rect.top() + TOP_H),
                rect.max - Vec2::splat(24.0),
            );
            scene.set_right(side.left() - 24.0);
            ui.painter().rect_filled(rect, 0.0, theme::BG);
            if open == Side::Dressing {
                super::avatar::panel::draw(app, ui, side, actions);
            } else {
                panel(app, ui, side, pv, actions);
            }
        }
        if shown == Scene::Avatar {
            super::avatar::draw_stage(app, ui, scene, pv, actions);
        } else {
            super::hologram::draw(app, ui, scene, pv, actions);
        }
        top_bar(app, ui, rect.with_max_y(rect.top() + TOP_H), pv, false, actions);
        return;
    }
    let target = tint(app, pv).unwrap_or(theme::TINT);
    let tint = animate_color(ui.ctx(), egui::Id::unique("now_playing_tint"), target);
    let wide = rect.width() >= super::SIDE_QUEUE && rect.height() >= 560.0;
    let body = Rect::from_min_max(pos2(rect.left(), rect.top() + TOP_H), rect.max).shrink2(vec2(32.0, 0.0));

    if wide {
        let main = body.with_max_x(body.right() - SIDE_W - 24.0);
        let side = (main.height() - BLOCK_H - 48.0).min(main.width()).clamp(200.0, 460.0);
        let w = side.max(360.0);
        let top = main.top() + (main.height() - side - BLOCK_H - 22.0) / 2.0 - 8.0;
        let cover = Rect::from_min_size(pos2(main.center().x - side / 2.0, top), Vec2::splat(side));
        paint_background(ui.painter(), rect, cover.center(), tint);
        paint_cover(ui, cover, pv);
        let block =
            Rect::from_min_size(pos2(main.center().x - w / 2.0, cover.bottom() + 22.0), vec2(w, BLOCK_H));
        info(app, ui, block, pv, 1, actions);
        let side = Rect::from_min_max(pos2(body.right() - SIDE_W, body.top()), body.max - vec2(0.0, 24.0));
        panel(app, ui, side, pv, actions);
    } else {
        // Côte à côte : la pochette garde toute la hauteur.
        let side = (body.height() - 40.0).min(body.width() * 0.44).min(460.0);
        let y = body.top() + (body.height() - 24.0 - side) / 2.0;
        let cover = Rect::from_min_size(pos2(body.left(), y), Vec2::splat(side));
        paint_background(ui.painter(), rect, cover.center(), tint);
        if open.is_some() {
            panel(app, ui, cover, pv, actions);
        } else {
            paint_cover(ui, cover, pv);
        }
        let h = BLOCK_H + 30.0;
        let block = Rect::from_min_max(
            pos2(cover.right() + 32.0, cover.center().y - h / 2.0),
            pos2(body.right(), cover.center().y + h / 2.0),
        );
        info(app, ui, block, pv, 2, actions);
    }
    top_bar(app, ui, rect.with_max_y(rect.top() + TOP_H), pv, wide, actions);
}

/// Les paroles si elles sont ouvertes, sinon la file.
fn panel(app: &mut App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    ui.painter().rect_filled(rect, theme::RADIUS_XL, Color32::from_black_alpha(80));
    let mut child = super::child(ui, rect.shrink2(vec2(10.0, 10.0)));
    if app.lyrics.open {
        super::lyrics::draw(app, &mut child, pv, actions);
    } else {
        super::queue::draw(app, &mut child, pv, actions);
    }
}

fn paint_cover(ui: &mut Ui, rect: Rect, pv: &PlayerView) {
    let shadow = egui::Shadow { offset: [0, 14], blur: 40, spread: 0, color: Color32::from_black_alpha(130) };
    ui.painter().add(shadow.as_shape(rect, CornerRadius::same(theme::RADIUS_XL)));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let thumb = pv.current.as_ref().and_then(big_cover);
    rounded_cover(&mut child, thumb.as_deref(), rect.width(), f32::from(theme::RADIUS_XL));
}

/// Titre (sur `lines` lignes au plus), artiste, ♥, curseur et commandes.
fn info(app: &App, ui: &mut Ui, rect: Rect, pv: &PlayerView, lines: usize, actions: &mut Vec<Action>) {
    let w = rect.width() - 52.0;
    let title = pv.current.as_ref().map_or("Rien en lecture", |t| t.title.as_str());
    let g = super::pages::title_galley(ui, title, size::TITLE + 2.0, w, lines);
    let (mut y, h, cut) = (rect.top(), g.size().y, g.elided);
    let title_rect = Rect::from_min_size(rect.min, g.size());
    ui.painter().galley(rect.min, g, theme::TEXT);
    if cut {
        ui.interact(title_rect, ui.scope_id().with("np_title"), Sense::hover()).on_hover_text(title);
    }
    y += h + 2.0;
    match (&pv.current, &pv.error) {
        (Some(_), Some(err)) => {
            let text = super::pages::title_galley_colored(ui, err, size::BODY, w, 2, theme::DANGER);
            ui.painter().galley(pos2(rect.left(), y), text, theme::DANGER);
        }
        (Some(t), None) => {
            let o =
                Link { size: size::LABEL + 1.0, color: theme::MUTED, max_w: w, on: t.artist_id.is_some() };
            if kit::link_at(ui, ui.scope_id().with("np_artist"), pos2(rect.left(), y), &t.artist, o).clicked()
            {
                actions.push(Action::OpenArtistOf(t.clone()));
            }
        }
        (None, _) => {
            let msg = "Lance un titre depuis l'accueil ou une playlist.";
            let g = kit::line(ui.painter(), msg, size::BODY, weight::REGULAR, theme::MUTED, w);
            ui.painter().galley(pos2(rect.left(), y), g, theme::MUTED);
        }
    }
    if let Some(t) = &pv.current {
        let c = Rect::from_center_size(pos2(rect.right() - 20.0, rect.top() + 24.0), Vec2::splat(42.0));
        let r = ui.interact(c, ui.scope_id().with("np_like"), Sense::click());
        player_bar::like(app, ui, c, r, t, actions);
    }
    y += if pv.error.is_some() { 44.0 } else { 34.0 };
    let bar = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 18.0));
    player_bar::progress(ui, bar, pv, Color32::WHITE, actions);
    let row = Rect::from_min_size(pos2(rect.left(), bar.bottom() + 14.0), vec2(rect.width(), 64.0));
    player_bar::controls(ui, row, pv, 60.0, 42.0, actions);
}

/// ⌄, d'où vient la lecture, volume, paroles, file (petite fenêtre) et « ⋯ ».
fn top_bar(app: &mut App, ui: &mut Ui, bar: Rect, pv: &PlayerView, wide: bool, actions: &mut Vec<Action>) {
    let inner = bar.shrink2(vec2(20.0, 8.0));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut left = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(layout));
    let o = Btn { d: 40.0, ..Btn::default() };
    if kit::icon_btn(&mut left, icon::CARET_DOWN, "Réduire (Échap)", o).clicked() {
        actions.push(Action::Back);
    }
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let mut right = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(layout));
    right.spacing_mut().item_spacing.x = 4.0;
    player_bar::more(app, &mut right, pv, actions);
    if !wide {
        let on = app.queue_open && !app.lyrics.open;
        let o = Btn { active: on, ..Btn::default() };
        if kit::icon_btn(&mut right, icon::QUEUE, "À suivre", o).clicked() {
            app.queue_open = !on;
            app.lyrics.open = false;
        }
    }
    let on = app.lyrics.open;
    let o = Btn { active: on, ..Btn::default() };
    if kit::icon_btn(&mut right, icon::MICROPHONE, "Paroles", o).clicked() {
        app.lyrics.open = !on;
    }
    let on = pv.config.avatar;
    let tip = if on { "Ranger l'avatar danseur" } else { "Avatar danseur" };
    let o = Btn { active: on, ..Btn::default() };
    if kit::icon_btn(&mut right, icon::PERSON_SIMPLE_TAI_CHI, tip, o).clicked() {
        actions.push(Action::Player(Command::SetAvatar(!on)));
    }
    if on {
        let o = Btn { active: app.avatar.panel.open, ..Btn::default() };
        if kit::icon_btn(&mut right, icon::PENCIL_SIMPLE, "Personnaliser l'avatar", o).clicked() {
            if app.avatar.panel.open {
                app.avatar.panel.close();
            } else {
                app.avatar.panel.open = true;
                app.queue_open = false;
                app.lyrics.open = false;
            }
        }
    }
    let on = Scene::of(pv) == Scene::Hologram;
    let tip = if on { "Revenir à la vue simple" } else { "Mode hologramme" };
    if kit::icon_btn(&mut right, icon::SPEAKER_HIFI, tip, Btn { active: on, ..Btn::default() }).clicked() {
        actions.push(Action::Player(Command::SetHologram(!on)));
    }
    player_bar::volume(&mut right, pv, true, actions);
    // L'hologramme monte jusqu'en haut : pas de texte au milieu.
    if let Some(source) = pv.source.as_ref().filter(|_| Scene::of(pv) == Scene::Cover) {
        let text = format!("Lecture depuis {source}");
        // Au milieu, sauf si les boutons de droite n'en laissent pas la place.
        let (from, to) = (left.min_rect().right() + 16.0, right.min_rect().left() - 16.0);
        let w = (to - from).clamp(0.0, 420.0);
        let g = kit::line(ui.painter(), &text, size::SMALL, weight::MEDIUM, theme::MUTED, w);
        let mut pos = bar.center() - g.size() / 2.0;
        pos.x = pos.x.min(to - g.size().x).max(from);
        ui.painter().galley(pos, g, theme::MUTED);
    }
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
