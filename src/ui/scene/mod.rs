//! Ce que partagent les deux scènes d'« En lecture », l'hologramme et
//! l'avatar : le son qu'on suit, le temps d'une image à l'autre, et le bloc
//! titre et commandes en dessous.

pub mod sound;

use super::kit::{self, Link};
use super::theme::{self, size, weight};
use super::{PlayerView, player_bar};
use crate::app::{Action, App};
use crate::player::scope::Scope;
use egui::{Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use sound::Sound;
use std::time::{Duration, Instant};

/// Titre, artiste, curseur et commandes sous la scène.
pub const BLOCK_H: f32 = 146.0;

/// Le son et le temps, d'une image à l'autre.
#[derive(Default)]
pub struct Listener {
    pub sound: Sound,
    last: Option<Instant>,
}

impl Listener {
    /// Suit le son depuis l'image précédente. Renvoie le temps écoulé, en
    /// secondes ; après une longue pause, on repart sans saut.
    pub fn hear(&mut self, scope: &Scope, playing: bool) -> f32 {
        let now = Instant::now();
        let dt = self.last.map_or(0.016, |t| (now - t).as_secs_f32()).min(0.1);
        self.last = Some(now);
        self.sound.update(scope, playing, dt);
        dt
    }
}

/// Demande l'image suivante dans `every`, sauf si la fenêtre est cachée.
pub fn again(ui: &Ui, every: Duration) {
    let hidden = ui.input(|i| i.viewport().minimized == Some(true) || i.viewport().occluded == Some(true));
    if !hidden {
        ui.ctx().request_repaint_after(every);
    }
}

/// Titre, artiste, ♥, curseur et commandes, centrés sous la scène.
pub fn info(app: &App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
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
            if kit::link_at(ui, ui.scope_id().with("scene_artist"), at, &t.artist, o).clicked() {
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
        let r = ui.interact(c, ui.scope_id().with("scene_like"), Sense::click());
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
        ui.interact(r, ui.scope_id().with(("scene_line", y as i32)), Sense::hover()).on_hover_text(text);
    }
    r.height()
}
