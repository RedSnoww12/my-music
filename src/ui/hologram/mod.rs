//! « En lecture » en hologramme : la pochette est projetée en lumière par un
//! petit haut-parleur dont la membrane suit les basses du titre. Les titres voisins de la file
//! attendent de chaque côté ; on glisse pour passer de l'un à l'autre.

pub mod scene;
mod sound;

use super::kit::{self, Btn, Link};
use super::theme::{self, icon, size, weight};
use super::{PlayerView, player_bar};
use crate::app::{Action, App};
use crate::player::Command;
use crate::player::scope::Scope;
use egui::{Color32, Pos2, Rect, Sense, Ui, Vec2, pos2, vec2};
use sound::Sound;
use std::time::{Duration, Instant};

/// Délai entre deux images pendant que la musique joue : environ 35 par
/// seconde, assez pour suivre le rythme sans charger le processeur.
const FRAME: Duration = Duration::from_millis(33);
/// Titre, artiste, curseur et commandes sous la scène.
const BLOCK_H: f32 = 146.0;
/// Rappel « Glisse pour changer de morceau », s'il y a la place.
const HINT_H: f32 = 26.0;
/// Hauteur de la scène, dans ses unités.
const SCENE_H: f32 = 640.0;

/// Ce qui bouge d'une image à l'autre.
#[derive(Default)]
pub struct Hologram {
    /// Titre au milieu, en index de file : fractionnaire pendant un glissement.
    at: f32,
    /// Titre vu la dernière fois : s'il change de place dans la file, rien ne bouge.
    track: Option<String>,
    /// Position au début du glissement en cours.
    drag: Option<f32>,
    /// Titre demandé, en attendant que le lecteur y passe.
    goal: Option<(usize, Instant)>,
    sound: Sound,
    /// Temps de musique écoulé à l'écran, pour les mouvements lents.
    clock: f32,
    last: Option<Instant>,
}

impl Hologram {
    /// Halo de la vue épurée, derrière la pochette `cover`.
    pub fn halo(&self, p: &egui::Painter, cover: Rect, color: Color32) {
        scene::halo(p, cover, color, &self.sound);
    }

    /// Suit le son depuis l'image précédente, et demande la suivante tant que
    /// quelque chose bouge. Renvoie le temps écoulé, en secondes.
    pub fn listen(&mut self, ui: &Ui, scope: &Scope, pv: &PlayerView) -> f32 {
        let now = Instant::now();
        // Après une longue pause, on repart sans saut.
        let dt = self.last.map_or(0.016, |t| (now - t).as_secs_f32()).min(0.1);
        self.last = Some(now);
        let playing = pv.playing && !pv.loading;
        self.sound.update(scope, playing, dt);
        if playing {
            self.clock += dt;
        }
        let hidden =
            ui.input(|i| i.viewport().minimized == Some(true) || i.viewport().occluded == Some(true));
        if !hidden && (playing || !self.sound.at_rest()) {
            ui.ctx().request_repaint_after(FRAME);
        }
        dt
    }
}

pub fn draw(app: &mut App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let dt = app.hologram.listen(ui, &app.player.scope, pv);
    let hint = if rect.height() > 600.0 && app.queue_cache.1.len() > 1 { HINT_H } else { 0.0 };
    let stage = rect.with_max_y(rect.bottom() - BLOCK_H - hint - 8.0);
    let scale = (stage.height() / SCENE_H).min(rect.width() / 900.0);
    let layout = scene::Layout {
        rect,
        origin: pos2(rect.center().x, stage.bottom() - SCENE_H * scale),
        scale,
        spread: (rect.width() / scale / 2.0 - 185.0).clamp(430.0, 600.0),
    };

    let len = app.queue_cache.1.len();
    let current = pv.current_index.filter(|i| *i < len);
    follow(&mut app.hologram, pv, current);
    let area = stage.with_min_y(rect.top() + super::now_playing::TOP_H);
    swipe(app, ui, area, layout, current, actions);

    let holo = &mut app.hologram;
    let target = holo.goal.map(|g| g.0).or(current).unwrap_or(0) as f32;
    if holo.drag.is_none() {
        holo.at += (target - holo.at) * (1.0 - (-dt * 9.0).exp());
        if (target - holo.at).abs() < 0.001 {
            holo.at = target;
        }
    }
    if holo.drag.is_some() || holo.at != target {
        ui.ctx().request_repaint();
    }

    scene::paint(app, ui, layout, app.hologram.at, &app.hologram.sound, app.hologram.clock);
    // Pas de flèches sur les pochettes qui défilent.
    if let Some(i) = current.filter(|i| (app.hologram.at - *i as f32).abs() < 0.05) {
        let center = layout.origin + vec2(0.0, 278.0) * scale;
        arrows(ui, center, (layout.spread - 150.0).min(345.0) * scale, i, len, actions);
    }
    let w = (rect.width() - 48.0).min(460.0);
    let block = Rect::from_min_size(pos2(rect.center().x - w / 2.0, stage.bottom()), vec2(w, BLOCK_H));
    info(app, ui, block, pv, actions);
    if hint > 0.0 {
        let text = "←   Glisse pour changer de morceau   →";
        let y = block.bottom() + 2.0;
        centered(ui, rect, y, text, size::SMALL, weight::REGULAR, theme::MUTED);
    }
}

/// Recale la scène sur le titre en cours quand la file change.
fn follow(holo: &mut Hologram, pv: &PlayerView, current: Option<usize>) {
    if let Some((i, since)) = holo.goal
        && (current == Some(i) || since.elapsed() > Duration::from_millis(600))
    {
        holo.goal = None;
    }
    let Some(i) = current else { return };
    let id = pv.current.as_ref().map(|t| &t.video_id);
    if holo.drag.is_none() && holo.goal.is_none() {
        let away = i as f32 - holo.at;
        if holo.track.is_none() || (holo.track.as_ref() == id && away.abs() >= 1.0) {
            holo.at = i as f32;
        } else if away.abs() > 2.0 {
            // Saut lointain : on arrive du titre voisin.
            holo.at = i as f32 - away.signum();
        }
    }
    if holo.track.as_ref() != id {
        holo.track = id.cloned();
    }
}

/// Glissement à la souris ou au doigt, et clic sur une pochette de côté.
fn swipe(
    app: &mut App,
    ui: &Ui,
    area: Rect,
    l: scene::Layout,
    current: Option<usize>,
    actions: &mut Vec<Action>,
) {
    let len = app.queue_cache.1.len();
    let holo = &mut app.hologram;
    let Some(current) = current else {
        holo.drag = None;
        return;
    };
    let step = l.spread * l.scale;
    let r = ui.interact(area, ui.scope_id().with("hologram"), Sense::click_and_drag());
    if r.drag_started() {
        holo.drag = Some(holo.at);
    }
    let mut to = None;
    if let Some(from) = holo.drag {
        if r.dragged() {
            // Au bout de la file, la scène s'arrête vite.
            holo.at = (holo.at - r.drag_delta().x / step).clamp(-0.3, len as f32 - 0.7);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else {
            let speed = -ui.input(|i| i.pointer.velocity().x) / step;
            to = Some(release(from.round() as usize, holo.at - from, speed, len));
            holo.drag = None;
        }
    } else if let Some(i) = r.hover_pos().and_then(|p| side_at(p, l, current, len)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        to = r.clicked().then_some(i);
    }
    if let Some(i) = to.filter(|i| *i != current) {
        holo.goal = Some((i, Instant::now()));
        actions.push(Action::Player(Command::Jump(i)));
    }
}

/// Titre dont la pochette, sur un côté, est sous `p`.
fn side_at(p: Pos2, l: scene::Layout, current: usize, len: usize) -> Option<usize> {
    let d = (p - l.origin) / l.scale;
    let over = (d.x.abs() - l.spread).abs() < 135.0 && (130.0..560.0).contains(&d.y);
    let i = current.checked_add_signed(if d.x > 0.0 { 1 } else { -1 })?;
    (over && i < len).then_some(i)
}

/// Titre visé en lâchant la pochette : `moved` en titres (positif vers la fin
/// de la file), `speed` en titres par seconde.
fn release(from: usize, moved: f32, speed: f32, len: usize) -> usize {
    let quick = speed.abs() > 0.8 && speed.signum() == moved.signum() && moved.abs() > 0.03;
    let step = if moved.abs() > 0.3 || quick { moved.abs().round().max(1.0) } else { 0.0 };
    let to = from as f32 + step * moved.signum();
    (to.max(0.0) as usize).min(len.saturating_sub(1))
}

fn arrows(ui: &Ui, center: Pos2, dx: f32, current: usize, len: usize, actions: &mut Vec<Action>) {
    let sides = [
        (-dx, icon::CARET_LEFT, "Titre précédent", current.checked_sub(1)),
        (dx, icon::CARET_RIGHT, "Titre suivant", Some(current + 1).filter(|i| *i < len)),
    ];
    for (x, ic, tip, to) in sides {
        let Some(to) = to else { continue };
        let b = Rect::from_center_size(center + vec2(x, 0.0), Vec2::splat(46.0));
        let r = ui.interact(b, ui.scope_id().with(tip), Sense::click());
        if kit::icon_btn_at(ui, b, r, ic, tip, Btn { d: 46.0, ..Btn::default() }).clicked() {
            actions.push(Action::Player(Command::Jump(to)));
        }
    }
}

/// Titre, artiste, ♥, curseur et commandes, centrés sous la scène.
fn info(app: &App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let w = rect.width() - 100.0;
    let title = pv.current.as_ref().map_or("Rien en lecture", |t| t.title.as_str());
    let h = centered(ui, rect, rect.top(), title, size::TITLE, weight::SEMIBOLD, theme::TEXT);
    let y = rect.top() + h + 1.0;
    match (&pv.current, &pv.error) {
        (Some(_), Some(err)) => {
            centered(ui, rect, y, err, size::BODY, weight::REGULAR, theme::DANGER);
        }
        (Some(t), None) => {
            let o = Link { size: size::LABEL, color: theme::MUTED, max_w: w, on: t.artist_id.is_some() };
            let g = kit::line(ui.painter(), &t.artist, o.size, weight::REGULAR, o.color, w);
            let at = pos2(rect.center().x - g.size().x / 2.0, y);
            if kit::link_at(ui, ui.scope_id().with("holo_artist"), at, &t.artist, o).clicked() {
                actions.push(Action::OpenArtistOf(t.clone()));
            }
        }
        (None, _) => {
            let text = "Lance un titre depuis l'accueil ou une playlist.";
            centered(ui, rect, y, text, size::BODY, weight::REGULAR, theme::MUTED);
        }
    }
    if let Some(t) = &pv.current {
        let c = Rect::from_center_size(pos2(rect.right() - 22.0, rect.top() + 22.0), Vec2::splat(42.0));
        let r = ui.interact(c, ui.scope_id().with("holo_like"), Sense::click());
        player_bar::like(app, ui, c, r, t, actions);
    }
    let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 54.0), vec2(rect.width(), 18.0));
    player_bar::progress(ui, bar, pv, Color32::WHITE, actions);
    let row = Rect::from_min_size(pos2(rect.left(), bar.bottom() + 4.0), vec2(rect.width(), 58.0));
    player_bar::controls(ui, row, pv, 54.0, 40.0, actions);
}

/// Ligne centrée, coupée avant le ♥ ; entière au survol. Renvoie sa hauteur.
fn centered(ui: &Ui, rect: Rect, y: f32, text: &str, s: f32, wght: f32, color: Color32) -> f32 {
    let g = kit::line(ui.painter(), text, s, wght, color, rect.width() - 100.0);
    let r = Rect::from_min_size(pos2(rect.center().x - g.size().x / 2.0, y), g.size());
    let cut = g.elided;
    ui.painter().galley(r.min, g, color);
    if cut {
        ui.interact(r, ui.scope_id().with(("holo", y as i32)), Sense::hover()).on_hover_text(text);
    }
    r.height()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_picks_the_neighbour_track() {
        assert_eq!(release(4, 0.1, 0.0, 10), 4, "petit geste : on revient");
        assert_eq!(release(4, 0.4, 0.0, 10), 5);
        assert_eq!(release(4, -0.4, 0.0, 10), 3);
        assert_eq!(release(4, 0.1, 2.0, 10), 5, "geste rapide");
        assert_eq!(release(4, 1.8, 0.0, 10), 6);
        assert_eq!(release(9, 0.5, 0.0, 10), 9, "fin de la file");
        assert_eq!(release(0, -0.5, 0.0, 10), 0, "début de la file");
    }
}
