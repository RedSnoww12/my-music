//! Pages de la zone centrale : aiguillage, éléments partagés et Bibliothèque.
//! `head` est le bandeau du haut (retour, puis ce que la page y met), `body`
//! ce qui défile.

use super::kit::{self, Btn};
use super::theme::{self, icon, size, weight};
use super::{PlayerView, widgets};
use crate::api::{Collection, Track};
use crate::app::{Action, App, Edit, View};
use crate::player::Command;
use egui::{Color32, Rect, Sense, Ui, Vec2, pos2, vec2};
use widgets::Kind;

pub fn draw(app: &mut App, ui: &mut Ui, head: Rect, body: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut h = ui.new_child(egui::UiBuilder::new().max_rect(head).layout(layout));
    h.spacing_mut().item_spacing.x = 2.0;
    let back = Btn { enabled: !app.back.is_empty(), ..Btn::default() };
    if kit::icon_btn(&mut h, icon::CARET_LEFT, "Retour (Alt+←)", back).clicked() {
        actions.push(Action::Back);
    }
    let next = Btn { enabled: !app.forward.is_empty(), ..Btn::default() };
    if kit::icon_btn(&mut h, icon::CARET_RIGHT, "Suivant (Alt+→)", next).clicked() {
        actions.push(Action::Forward);
    }
    h.add_space(10.0);
    let mut b = super::child(ui, body);
    if ui.input(|i| i.key_pressed(egui::Key::F5)) {
        actions.push(Action::Reload);
    }
    match app.view.clone() {
        View::Home => super::home::draw(app, &mut h, &mut b, pv, actions),
        View::Search => super::search::draw(app, &mut h, &mut b, pv, actions),
        View::Library => library(app, &mut h, &mut b, actions),
        View::Artists => {
            page_title(&mut h, "Artistes");
            super::artists::draw(app, &mut h, &mut b, actions);
        }
        View::Liked | View::Playlist(_) | View::Album(_) => {
            super::track_list::draw(app, &mut h, &mut b, pv, actions)
        }
        View::Artist(_) => super::artist::draw(app, &mut h, &mut b, pv, actions),
        View::Queue => {
            page_title(&mut h, "File d'attente");
            super::queue::draw(app, &mut b, pv, actions);
        }
        View::Settings => {
            page_title(&mut h, "Réglages");
            super::settings::draw(app, &mut b, pv, actions);
        }
        View::Login | View::NowPlaying => {}
    }
}

/// Zone qui défile ; renvoie sa position. `visit` change à chaque ouverture :
/// « Retour » retrouve donc le défilement de la page quittée.
pub fn scroll(ui: &mut Ui, visit: u64, add: impl FnOnce(&mut Ui)) -> f32 {
    let area = egui::ScrollArea::vertical().id_salt(("page", visit)).auto_shrink([false, false]);
    area.content_margin(super::scroll_margin()).show(ui, add).state.clamped_offset().y
}

pub fn page_title(ui: &mut Ui, text: &str) {
    let g = kit::line(ui.painter(), text, size::TITLE, weight::BOLD, theme::TEXT, ui.available_width());
    let (rect, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(rect.min, g, theme::TEXT);
}

/// Titre coupé avec « … » après `lines` lignes.
pub fn title_galley(ui: &Ui, text: &str, size: f32, w: f32, lines: usize) -> std::sync::Arc<egui::Galley> {
    galley(ui, text, size, weight::BOLD, w, lines, theme::TEXT)
}

pub fn title_galley_colored(
    ui: &Ui,
    text: &str,
    size: f32,
    w: f32,
    lines: usize,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    galley(ui, text, size, weight::REGULAR, w, lines, color)
}

pub fn galley(
    ui: &Ui,
    text: &str,
    size: f32,
    wght: f32,
    w: f32,
    lines: usize,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let font = egui::FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, w);
    job.wrap.max_rows = lines;
    for s in &mut job.sections {
        s.format.coords = egui::epaint::text::VariationCoords::new([("wght", wght)]);
    }
    ui.painter().layout_job(job)
}

pub fn failed(ui: &mut Ui, title: &str, text: &str, actions: &mut Vec<Action>) {
    let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
    if kit::empty_state(ui, icon::WARNING, title, text, retry) {
        actions.push(Action::Reload);
    }
}

// ---------------------------------------------------------------------------
// Bibliothèque

fn library(app: &mut App, head: &mut Ui, ui: &mut Ui, actions: &mut Vec<Action>) {
    page_title(head, "Bibliothèque");
    let count = match app.library.len() {
        0 => None,
        1 => Some("1 playlist".to_owned()),
        n => Some(format!("{n} playlists")),
    };
    // Bibliothèque vide : le bouton est au milieu de la page.
    let empty = app.library.is_empty() && !app.library_loading;
    count_and_refresh(head, count.as_deref(), actions, |ui, actions| {
        if empty {
            return;
        }
        ui.add_space(6.0);
        if widgets::button(ui, Kind::Outline, Some(icon::PLUS), "Nouvelle playlist", true).clicked() {
            actions.push(Action::EditPlaylist(Edit::Create(None)));
        }
    });
    let items: Vec<_> = app.library.iter().cloned().map(Collection::Playlist).collect();
    let (loading, visit) = (app.library_loading, app.visit);
    scroll(ui, visit, |ui| {
        ui.add_space(12.0);
        if !items.is_empty() {
            kit::cards(ui, &items, usize::MAX, actions);
        } else if loading {
            skeleton_cards(ui, false);
        } else {
            let text = "Crée ta première playlist : elle sera aussi dans ton compte YouTube Music.";
            let go = Some((icon::PLUS, "Nouvelle playlist"));
            if kit::empty_state(ui, icon::PLAYLIST, "Aucune playlist", text, go) {
                actions.push(Action::EditPlaylist(Edit::Create(None)));
            }
        }
    });
}

/// Suite du bandeau des pages Bibliothèque et Artistes : pastille de compte,
/// et « Actualiser » à droite, précédé de ce que dessine `extra`.
pub fn count_and_refresh(
    head: &mut Ui,
    count: Option<&str>,
    actions: &mut Vec<Action>,
    extra: impl FnOnce(&mut Ui, &mut Vec<Action>),
) {
    if let Some(count) = count {
        head.add_space(12.0);
        widgets::pill(head, count);
    }
    head.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if kit::icon_btn(ui, icon::ARROW_CLOCKWISE, "Actualiser (F5)", Btn::default()).clicked() {
            actions.push(Action::Reload);
        }
        extra(ui, actions);
    });
}

/// Formes fixes, à la place exacte des cartes : rien ne bouge à l'arrivée.
pub fn skeleton_cards(ui: &mut Ui, round: bool) {
    let (n, w) = kit::columns(ui.available_width());
    for _ in 0..2 {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), w + 58.0), Sense::hover());
        for c in 0..n {
            let r = Rect::from_min_size(row.min + vec2(c as f32 * (w + 16.0), 0.0), Vec2::splat(w));
            let radius = if round { w / 2.0 } else { f32::from(theme::RADIUS_M) };
            ui.painter().rect_filled(r, radius, theme::HOVER);
            let bar = Rect::from_min_size(r.left_bottom() + vec2(0.0, 12.0), vec2(w * 0.6, 10.0));
            ui.painter().rect_filled(bar, 5, theme::SKELETON);
        }
    }
}

// ---------------------------------------------------------------------------
// En-tête des listes de titres et de la page d'un artiste

/// En-tête d'une page de titres.
pub struct Header<'a> {
    pub item: Collection,
    pub kind: &'a str,
    pub meta: String,
    pub tracks: &'a [Track],
    /// D'autres titres arrivent encore.
    pub partial: bool,
    /// Playlist du compte : menu pour la renommer ou la supprimer.
    pub owned: bool,
    /// Page d'artiste : `Some(abonné)`.
    pub follow: Option<bool>,
}

/// Une fois l'en-tête sorti de l'écran, son titre et ▶ passent dans le
/// bandeau du haut. Renvoie `true` si c'est le cas.
pub fn sticky(head: &mut Ui, visit: u64, h: &Header, actions: &mut Vec<Action>) -> bool {
    let id = egui::Id::unique(("page_offset", visit));
    let stuck = head.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0) > 110.0;
    if stuck {
        let on = !h.tracks.is_empty();
        if kit::play_btn(head, icon::PLAY, theme::ACCENT, 36.0, on, "Tout lire").clicked() {
            actions.push(Action::PlayList(h.tracks.to_vec(), 0));
        }
        head.add_space(10.0);
        let w = (head.available_width() - 270.0).max(60.0);
        let g = kit::line(head.painter(), h.item.title(), size::SUBTITLE, weight::BOLD, theme::TEXT, w);
        let (rect, _) = head.allocate_exact_size(g.size(), Sense::hover());
        head.painter().galley(rect.min, g, theme::TEXT);
    }
    stuck
}

pub fn remember_offset(ui: &Ui, visit: u64, offset: f32, stuck: bool) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(("page_offset", visit)), offset));
    if (offset > 110.0) != stuck {
        ui.ctx().request_repaint();
    }
}

/// Pochette, titre, infos et boutons sur un seul bloc, plus bas dans une
/// petite fenêtre : les titres arrivent sans défiler.
pub fn page_header(ui: &mut Ui, h: &Header, actions: &mut Vec<Action>) {
    let tall = ui.ctx().content_rect().height() >= 620.0;
    let side = if tall { 168.0 } else { 116.0 };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
    let round = matches!(h.item, Collection::Artist(_));
    let cover = Rect::from_min_size(rect.min, Vec2::splat(side));
    kit::cover_of(ui, cover, &h.item, if round { side / 2.0 } else { f32::from(theme::RADIUS_L) });

    let x = cover.right() + 20.0;
    let w = rect.right() - x;
    let play = if tall { 48.0 } else { 40.0 };
    // Grand titre s'il tient sur une ligne, sinon plus petit sur deux.
    let big = if tall { 34.0 } else { 26.0 };
    let one = kit::line(ui.painter(), h.item.title(), big, weight::EXTRABOLD, theme::TEXT, w);
    let title = if one.elided {
        galley(ui, h.item.title(), if tall { 24.0 } else { 18.0 }, weight::BOLD, w, 2, theme::TEXT)
    } else {
        one
    };
    let meta = if h.meta.is_empty() { h.kind.to_owned() } else { format!("{} · {}", h.kind, h.meta) };
    let meta = kit::line(ui.painter(), &meta, size::SMALL, weight::MEDIUM, theme::MUTED, w);
    let (th, mh) = (title.size().y, meta.size().y);
    let mut y = rect.center().y - (th + 4.0 + mh + 12.0 + play) / 2.0;
    let cut = title.elided.then(|| Rect::from_min_size(pos2(x, y), title.size()));
    ui.painter().galley(pos2(x, y), title, theme::TEXT);
    if let Some(r) = cut {
        ui.interact(r, ui.scope_id().with("cut"), Sense::hover()).on_hover_text(h.item.title());
    }
    y += th + 4.0;
    ui.painter().galley(pos2(x, y), meta, theme::MUTED);
    y += mh + 12.0;

    let row = Rect::from_min_size(pos2(x, y), vec2(w, play));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(layout));
    let ui = &mut ui;
    ui.spacing_mut().item_spacing.x = 6.0;
    let on = !h.tracks.is_empty();
    let o = Btn { enabled: on, d: 40.0, ..Btn::default() };
    if kit::play_btn(ui, icon::PLAY, theme::ACCENT, play, on, "Tout lire").clicked() {
        actions.push(Action::Player(Command::SetShuffle(false)));
        actions.push(Action::PlayList(h.tracks.to_vec(), 0));
    }
    ui.add_space(4.0);
    if kit::icon_btn(ui, icon::SHUFFLE, "Lecture aléatoire", o).clicked() {
        actions.push(Action::PlayShuffled(h.tracks.to_vec()));
    }
    // Ajouterait seulement le début d'une liste qui charge encore.
    let o = Btn { enabled: on && !h.partial, ..o };
    if kit::icon_btn(ui, icon::LIST_PLUS, "Ajouter à la file", o).clicked() {
        actions.push(Action::Enqueue(h.tracks.to_vec()));
    }
    if let Some(on) = h.follow {
        let (ic, label) = if on { (icon::CHECK, "Abonné") } else { (icon::USER_PLUS, "Suivre") };
        if widgets::button(ui, Kind::Outline, Some(ic), label, true).clicked() {
            actions.push(Action::SetSubscribed(!on));
        }
    } else if kit::icon_btn(ui, icon::ARROW_CLOCKWISE, "Rafraîchir (F5)", Btn { d: 40.0, ..Btn::default() })
        .clicked()
    {
        actions.push(Action::Reload);
    }
    if let Collection::Playlist(p) = &h.item
        && h.owned
    {
        let o = Btn { d: 40.0, ..Btn::default() };
        let more = kit::icon_btn(ui, icon::DOTS_THREE, "Modifier la playlist", o);
        egui::Popup::menu(&more).show(|ui| {
            ui.set_min_width(180.0);
            let edits = [
                (icon::PENCIL_SIMPLE, "Renommer…", Edit::Rename(p.clone())),
                (icon::TRASH, "Supprimer…", Edit::Delete(p.clone())),
            ];
            for (ic, label, edit) in edits {
                if ui.button((theme::ic(ic, 17.0), label)).clicked() {
                    actions.push(Action::EditPlaylist(edit));
                    ui.close();
                }
            }
        });
    }
}
