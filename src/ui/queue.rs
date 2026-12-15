//! File d'attente : panneau à droite des pages et dans « En lecture », ou
//! page entière dans une petite fenêtre. Les titres à suivre d'abord, puis
//! ceux déjà écoutés ; on les réordonne en les glissant.

use super::kit::{self, Btn};
use super::theme::{self, icon, size, weight};
use super::{PlayerView, rounded_cover};
use crate::api::{Track, format_duration};
use crate::app::{Action, App};
use crate::player::Command;
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// Hauteur d'une ligne.
const ROW: f32 = 52.0;
/// Place de la poignée ⋮⋮, à gauche des lignes.
const HANDLE: f32 = 18.0;

pub fn draw(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let queue = &app.queue_cache.1;
    let current = pv.current_index.filter(|&c| c < queue.len());
    let left = queue.len() - current.map_or(0, |c| c + 1);
    ui.spacing_mut().item_spacing.y = 0.0;
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    let label = if left > 0 { format!("À suivre · {left}") } else { "À suivre".to_owned() };
    let g = kit::line(ui.painter(), &label, size::LABEL + 1.0, weight::BOLD, theme::TEXT, 200.0);
    ui.painter().galley(pos2(head.left() + 8.0, head.center().y - g.size().y / 2.0), g, theme::TEXT);
    if !queue.is_empty() {
        let r = Rect::from_center_size(head.right_center() - vec2(20.0, 0.0), Vec2::splat(34.0));
        let b = ui.interact(r, ui.scope_id().with("clear"), Sense::click());
        let o = Btn { d: 34.0, ..Btn::default() };
        if kit::icon_btn_at(ui, r, b, icon::TRASH, "Vider la file", o).clicked() {
            actions.push(Action::Player(Command::ClearQueue));
        }
    }
    ui.add_space(4.0);
    if left == 0 {
        let msg = match (queue.is_empty(), pv.radio_loading, pv.config.radio) {
            (true, ..) => "Lance un titre, un album ou une playlist : la suite apparaîtra ici.",
            (_, true, _) => "La radio cherche des titres semblables…",
            (_, _, true) => "La radio ajoutera des titres semblables.",
            _ => "Rien après ce titre.",
        };
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let text = theme::text(msg, size::BODY, weight::REGULAR).color(theme::MUTED);
            ui.add(egui::Label::new(text).wrap());
        });
    }
    let entries = entries(queue.len(), current);
    egui::ScrollArea::vertical().id_salt("queue").auto_shrink([false, false]).show(ui, |ui| {
        let size = vec2(ui.available_width(), ROW * entries.len() as f32);
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        let clip = ui.clip_rect();
        for n in kit::visible(clip.top() - all.top(), clip.bottom() - all.top(), ROW, entries.len()) {
            let min = all.min + vec2(0.0, n as f32 * ROW);
            let line = Rect::from_min_size(min, vec2(all.width(), ROW));
            match entries[n] {
                Entry::Played => {
                    let pos = line.left_bottom() + vec2(8.0, -10.0);
                    let font = FontId::proportional(size::SMALL);
                    ui.painter().text(pos, Align2::LEFT_BOTTOM, "Déjà écoutés", font, theme::MUTED);
                }
                Entry::Track(i) => {
                    row(app, ui, line.with_max_y(line.bottom() - 2.0), i, queue, actions);
                    queue_drop_target(ui, line, i, queue, actions);
                }
            }
        }
        drag_autoscroll(ui);
    });
}

fn row(app: &App, ui: &mut Ui, rect: Rect, i: usize, queue: &[Track], actions: &mut Vec<Action>) {
    let t = &queue[i];
    let id = ui.scope_id().with(("q", i));
    let r = ui.interact(rect, id, Sense::click_and_drag());
    kit::named(&r, &format!("{}, {}", t.title, t.artist));
    if r.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), QueueDrag { index: i, video_id: t.video_id.clone() });
    }
    let drag = egui::DragAndDrop::payload::<QueueDrag>(ui.ctx());
    let dragging_me = drag.as_ref().is_some_and(|d| d.index == i);
    if dragging_me {
        ghost(ui, &t.title);
    }
    let hot = dragging_me || (drag.is_none() && (ui.rect_contains_pointer(rect) || r.has_focus()));
    let a = ui.ctx().animate_bool_with_time(id.with("h"), hot, 0.12);
    let fill = kit::mix(Color32::TRANSPARENT, Color32::from_white_alpha(16), a);
    ui.painter().rect_filled(rect, theme::RADIUS_S, fill);
    kit::focus_ring(ui, &r, rect.shrink(2.0), theme::RADIUS_S);
    if hot {
        let c = pos2(rect.left() + HANDLE / 2.0, rect.center().y);
        kit::glyph(ui.painter(), c, icon::DOTS_SIX_VERTICAL, 15.0, theme::MUTED, false);
    }
    let c = Rect::from_min_size(pos2(rect.left() + HANDLE, rect.center().y - 19.0), Vec2::splat(38.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(c));
    rounded_cover(&mut child, t.thumbnail.as_deref(), 38.0, 6.0);
    let x = c.right() + 10.0;
    let w = rect.right() - x - 44.0;
    let p = ui.painter();
    let g = kit::line(p, &t.title, size::BODY, weight::MEDIUM, theme::TEXT, w);
    let s = kit::line(p, &t.artist, size::CAPTION, weight::REGULAR, theme::MUTED, w);
    let y = rect.center().y - (g.size().y + s.size().y) / 2.0;
    let h = g.size().y;
    p.galley(pos2(x, y), g, theme::TEXT);
    p.galley(pos2(x, y + h), s, theme::MUTED);
    if hot && !dragging_me {
        let c = Rect::from_center_size(rect.right_center() - vec2(20.0, 0.0), Vec2::splat(30.0));
        let b = ui.interact(c, id.with("x"), Sense::click());
        let o = Btn { d: 30.0, ..Btn::default() };
        if kit::icon_btn_at(ui, c, b, icon::X, "Retirer de la file", o).clicked() {
            actions.push(Action::Player(Command::Remove(i)));
            return;
        }
    } else {
        let d = t.duration.map(format_duration).unwrap_or_default();
        let font = FontId::proportional(size::CAPTION);
        p.text(pos2(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, d, font, theme::MUTED);
    }
    r.context_menu(|ui| {
        kit::track_menu(ui, &app.library, app.liked.ids.contains(&t.video_id), t, actions);
        ui.separator();
        let mut item = |on: bool, ic: &str, label: &str, cmd: Command| {
            if ui.add_enabled(on, egui::Button::new((theme::ic(ic, 17.0), label))).clicked() {
                actions.push(Action::Player(cmd));
                ui.close();
            }
        };
        item(i > 0, icon::ARROW_UP, "Monter", Command::Move { from: i, to: i.saturating_sub(1) });
        item(i + 1 < queue.len(), icon::ARROW_DOWN, "Descendre", Command::Move { from: i, to: i + 1 });
        item(true, icon::X, "Retirer de la file", Command::Remove(i));
    });
    if r.clicked() {
        actions.push(Action::Player(Command::Jump(i)));
    }
}

/// Titre qui suit le pointeur pendant le glisser.
fn ghost(ui: &Ui, title: &str) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let Some(pos) = ui.ctx().pointer_latest_pos() else { return };
    let layer = egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("queue_drag"));
    let p = ui.ctx().layer_painter(layer);
    let g = kit::line(&p, title, size::BODY, weight::MEDIUM, theme::TEXT, 260.0);
    let rect = Rect::from_min_size(pos + vec2(14.0, 6.0), g.size() + vec2(20.0, 12.0));
    let line = Stroke::new(1.0, theme::ACCENT);
    p.rect(rect, theme::RADIUS_M, theme::SELECTED, line, egui::StrokeKind::Inside);
    p.galley(rect.min + vec2(10.0, 6.0), g, theme::TEXT);
}

/// Titre de la file en cours de glisser-déposer : son index au départ et son
/// identifiant, pour ignorer le dépôt si la file a changé entre-temps.
struct QueueDrag {
    index: usize,
    video_id: String,
}

/// Ligne de la file survolée pendant un glisser : trait violet là où le titre
/// arrivera, et déplacement au relâchement.
fn queue_drop_target(ui: &mut Ui, line: egui::Rect, i: usize, tracks: &[Track], actions: &mut Vec<Action>) {
    let Some(drag) = egui::DragAndDrop::payload::<QueueDrag>(ui.ctx()) else { return };
    let zone = line.expand2(vec2(0.0, ui.spacing().item_spacing.y / 2.0));
    if !ui.rect_contains_pointer(zone) {
        return;
    }
    let from = drag.index;
    if from != i {
        // Vers le bas, le titre se pose après la ligne visée ; vers le haut, avant.
        let y = if i > from { zone.bottom() } else { zone.top() };
        ui.painter().hline(line.x_range(), y, egui::Stroke::new(2.0, theme::ACCENT));
    }
    if ui.input(|inp| inp.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        let same = tracks.get(from).is_some_and(|t| t.video_id == drag.video_id);
        if from != i && same {
            actions.push(Action::Player(Command::Move { from, to: i }));
        }
    }
}

/// Fait défiler la file quand on glisse un titre près de son bord haut ou bas.
fn drag_autoscroll(ui: &mut Ui) {
    if !egui::DragAndDrop::has_payload_of_type::<QueueDrag>(ui.ctx()) {
        return;
    }
    let Some(pos) = ui.ctx().pointer_latest_pos() else { return };
    let clip = ui.clip_rect();
    const EDGE: f32 = 48.0;
    let delta = if !clip.x_range().contains(pos.x) {
        return;
    } else if pos.y < clip.top() + EDGE {
        8.0
    } else if pos.y > clip.bottom() - EDGE {
        -8.0
    } else {
        return;
    };
    ui.scroll_with_delta(vec2(0.0, delta));
    ui.ctx().request_repaint();
}

/// Une ligne de la file : titre (indice dans la file) ou intertitre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Track(usize),
    Played,
}

/// Titres à suivre, puis ceux déjà écoutés. Celui en cours n'y est pas : le
/// lecteur le montre déjà.
fn entries(len: usize, current: Option<usize>) -> Vec<Entry> {
    let next = current.map_or(0, |c| c + 1);
    let mut out: Vec<_> = (next..len).map(Entry::Track).collect();
    if let Some(c) = current.filter(|&c| c > 0) {
        out.push(Entry::Played);
        out.extend((0..c).map(Entry::Track));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Entry as E, entries};

    #[test]
    fn queue_shows_next_then_played() {
        assert_eq!(entries(4, Some(1)), [E::Track(2), E::Track(3), E::Played, E::Track(0)]);
        // Rien en cours (file restaurée) : tout est à suivre.
        assert_eq!(entries(2, None), [E::Track(0), E::Track(1)]);
        // Dernier titre : il ne reste que les précédents.
        assert_eq!(entries(2, Some(1)), [E::Played, E::Track(0)]);
        assert!(entries(1, Some(0)).is_empty());
    }
}
