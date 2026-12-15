//! Pages de la zone centrale. `head` est le bandeau du haut (retour, puis ce
//! que la page y met), `body` ce qui défile.

use super::kit::{self, Btn, Rows};
use super::theme::{self, icon, size, weight};
use super::views::{self, Placeholder};
use super::{PlayerView, home, widgets};
use crate::api::{AlbumInfo, ArtistInfo, Collection, PlaylistInfo, Track};
use crate::app::{Action, App, SearchFilter, View, liked_playlist};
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
        View::Home => home_page(app, &mut h, &mut b, pv, actions),
        View::Search => search(app, &mut h, &mut b, pv, actions),
        View::Library => library(app, &mut h, &mut b, actions),
        View::Artists => {
            page_title(&mut h, "Artistes");
            super::artists::draw(app, &mut h, &mut b, actions);
        }
        View::Liked | View::Playlist(_) | View::Album(_) => list(app, &mut h, &mut b, pv, actions),
        View::Artist(_) => artist(app, &mut h, &mut b, pv, actions),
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

fn page_title(ui: &mut Ui, text: &str) {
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

fn galley(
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

fn failed(ui: &mut Ui, title: &str, text: &str, actions: &mut Vec<Action>) {
    let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
    if kit::empty_state(ui, icon::WARNING, title, text, retry) {
        actions.push(Action::Reload);
    }
}

// ---------------------------------------------------------------------------
// Accueil

fn home_page(app: &App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    page_title(head, home::greeting(chrono::Timelike::hour(&chrono::Local::now())));
    scroll(ui, app.visit, |ui| {
        ui.add_space(8.0);
        // En pause seulement : pendant la lecture, le lecteur dit déjà tout.
        if let Some(track) = pv.current.as_ref().filter(|_| !pv.playing) {
            resume(ui, pv, track, actions);
            ui.add_space(12.0);
        }
        tiles(app, ui, pv, actions);
        let recent = app.history.items();
        if recent.is_empty() {
            let text = "Les albums, artistes et playlists que tu ouvres apparaîtront ici.";
            let go = Some((icon::MAGNIFYING_GLASS, "Rechercher"));
            if kit::empty_state(ui, icon::MUSIC_NOTES, "Rien d'écouté pour l'instant", text, go) {
                actions.push(Action::Navigate(View::Search));
            }
        } else {
            kit::section(ui, "Écoutés récemment", None);
            kit::cards(ui, recent, usize::MAX, actions);
        }
    });
}

/// « Reprendre » : une ligne au lieu d'une grande carte.
fn resume(ui: &mut Ui, pv: &PlayerView, track: &Track, actions: &mut Vec<Action>) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    kit::named(&r, "Reprendre la lecture");
    let t = kit::hover_t(ui, &r);
    ui.painter().rect_filled(rect, theme::RADIUS_L, home::tile_fill(t));
    let c = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(56.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(c));
    super::rounded_cover(&mut child, track.thumbnail.as_deref(), 56.0, f32::from(theme::RADIUS_S));
    let x = c.right() + 14.0;
    let w = rect.right() - x - 72.0;
    let left = pv.duration.unwrap_or_default().saturating_sub(pv.position).as_secs();
    let from = pv.source.as_deref().map(|s| format!(" · {s}")).unwrap_or_default();
    let p = ui.painter();
    let title = format!("Reprendre « {} »", track.title);
    let g = kit::line(p, &title, size::LABEL, weight::SEMIBOLD, theme::TEXT, w);
    let detail = format!("Encore {}{from}", crate::api::format_duration(left));
    let s = kit::line(p, &detail, size::SMALL, weight::REGULAR, theme::MUTED, w);
    let y = rect.center().y - (g.size().y + s.size().y + 2.0) / 2.0;
    let gh = g.size().y;
    p.galley(pos2(x, y), g, theme::TEXT);
    p.galley(pos2(x, y + gh + 2.0), s, theme::MUTED);
    let c = rect.right_center() - vec2(38.0, 0.0);
    p.circle_filled(c, 22.0, kit::mix(theme::ACCENT, Color32::WHITE, 0.15 * t));
    kit::glyph(p, c + vec2(1.0, 0.0), icon::PLAY, 19.0, theme::ON_ACCENT, true);
    kit::focus_ring(ui, &r, rect.shrink(1.0), theme::RADIUS_L);
    if r.clicked() {
        actions.push(Action::Player(Command::Toggle));
    }
}

/// Raccourcis : titres aimés puis playlists, les récentes d'abord. Un clic
/// ouvre, ▶ lance tout de suite.
fn tiles(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let mut items = vec![Collection::Playlist(liked_playlist())];
    let recent = app.history.items().iter().filter(|c| matches!(c, Collection::Playlist(_))).cloned();
    for c in recent.chain(app.library.iter().cloned().map(Collection::Playlist)) {
        if !items.iter().any(|x| x.same_as(&c)) {
            items.push(c);
        }
    }
    let width = ui.available_width();
    let cols = if width >= 560.0 { 3 } else { 2 };
    items.truncate(cols * 2);
    let gap = 10.0;
    let w = ((width - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let rows = items.len().div_ceil(cols) as f32;
    let (all, _) = ui.allocate_exact_size(vec2(width, rows * 56.0 + (rows - 1.0) * gap), Sense::hover());
    for (i, c) in items.iter().enumerate() {
        let min = all.min + vec2((i % cols) as f32 * (w + gap), (i / cols) as f32 * (56.0 + gap));
        let rect = Rect::from_min_size(min, vec2(w, 56.0));
        let id = ui.scope_id().with(("tile", i));
        let r = ui.interact(rect, id, Sense::click());
        kit::named(&r, c.title());
        let hot = ui.rect_contains_pointer(rect) || r.has_focus();
        let t = ui.ctx().animate_bool_with_time(id.with("h"), hot, 0.12);
        ui.painter().rect_filled(rect, theme::RADIUS_M, home::tile_fill(t));
        let m = theme::RADIUS_M;
        let left = egui::CornerRadius { nw: m, sw: m, ne: 0, se: 0 };
        kit::cover_of(ui, Rect::from_min_size(rect.min, Vec2::splat(56.0)), c, left);
        let on = pv.source.as_deref() == Some(c.title());
        let color = if on { theme::ACCENT } else { theme::TEXT };
        let tw = w - 56.0 - 24.0 - 44.0 * t;
        let g = galley(ui, c.title(), size::BODY, weight::SEMIBOLD, tw, 2, color);
        let cut = g.elided;
        ui.painter().galley(pos2(rect.left() + 68.0, rect.center().y - g.size().y / 2.0), g, color);
        kit::focus_ring(ui, &r, rect.shrink(1.0), theme::RADIUS_M);
        if t > 0.0 {
            let play = Rect::from_center_size(rect.right_center() - vec2(30.0, 0.0), Vec2::splat(36.0));
            if kit::play_over(ui, id.with("play"), play, t, &format!("Lire {}", c.title())) {
                actions.push(Action::PlayCollection(c.clone()));
                continue;
            }
        }
        let r = if cut { r.on_hover_text(c.title()) } else { r };
        if r.clicked() {
            actions.push(home::open_action(c.clone()));
        }
    }
}

// ---------------------------------------------------------------------------
// Recherche

fn search(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    search_field(app, head, actions);
    let visit = app.visit;
    if let Some(err) = app.search.error.clone() {
        let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
        if kit::empty_state(ui, icon::WARNING, "Recherche impossible", &err, retry) {
            actions.push(Action::Reload);
        }
        return;
    }
    if app.search.loading {
        ui.add_space(12.0);
        widgets::skeleton_rows(ui, 8);
        return;
    }
    let Some(results) = &app.search.results else {
        recent_searches(app, ui, actions);
        return;
    };
    let tabs = views::search_tabs(results);
    if tabs.len() == 1 {
        let text = format!(
            "Rien pour « {} ». Vérifie l'orthographe ou essaie d'autres mots.",
            app.search.last_query
        );
        kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Aucun résultat", &text, None);
        return;
    }
    let mut filter = app.search.filter;
    if !tabs.iter().any(|(f, _)| *f == filter) {
        filter = SearchFilter::All;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (f, label) in &tabs {
            if kit::chip(ui, label, *f == filter).clicked() {
                filter = *f;
            }
        }
    });
    ui.add_space(4.0);
    let all = filter == SearchFilter::All;
    let rows = Rows { number: false, ..Rows::new(app, pv) };
    let albums: Vec<_> = results.albums.iter().cloned().map(Collection::Album).collect();
    let artists: Vec<_> = results.artists.iter().cloned().map(Collection::Artist).collect();
    let playlists: Vec<_> = results.playlists.iter().cloned().map(Collection::Playlist).collect();
    let mut open = None;
    scroll(ui, visit, |ui| {
        // Les titres d'abord : c'est ce qu'on cherche le plus souvent.
        let mut songs = |ui: &mut Ui, f, title: &str, tracks: &[Track], n: usize| {
            if tracks.is_empty() || !(all || filter == f) {
                return;
            }
            let more = (all && tracks.len() > n).then_some("Tout afficher");
            if kit::section(ui, title, more) {
                open = Some(f);
            }
            let order: Vec<_> = (0..tracks.len().min(if all { n } else { usize::MAX })).collect();
            if let Some(i) = rows.show(ui, title, tracks, &order, actions) {
                actions.push(Action::PlayList(vec![tracks[i].clone()], 0));
            }
        };
        songs(ui, SearchFilter::Songs, "Titres", &results.songs, 4);
        for (f, title, items) in [
            (SearchFilter::Artists, "Artistes", &artists),
            (SearchFilter::Albums, "Albums", &albums),
            (SearchFilter::Playlists, "Playlists", &playlists),
        ] {
            if items.is_empty() || !(all || filter == f) {
                continue;
            }
            let fits = kit::columns(ui.available_width()).0;
            let more = (all && items.len() > fits).then_some("Tout afficher");
            if kit::section(ui, title, more) {
                open = Some(f);
            }
            kit::cards(ui, items, if all { 1 } else { usize::MAX }, actions);
        }
        let mut videos = |ui: &mut Ui| {
            let tracks = &results.videos;
            if tracks.is_empty() || !(all || filter == SearchFilter::Videos) {
                return;
            }
            kit::section(ui, "Vidéos", None);
            let order: Vec<_> = (0..tracks.len()).collect();
            if let Some(i) = rows.show(ui, "videos", tracks, &order, actions) {
                actions.push(Action::PlayList(vec![tracks[i].clone()], 0));
            }
        };
        videos(ui);
    });
    app.search.filter = open.unwrap_or(filter);
}

/// Champ sombre, du ton des panneaux, dans le bandeau du haut.
fn search_field(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let id = egui::Id::unique("search");
    let width = ui.available_width().min(560.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 42.0), Sense::hover());
    let focused = ui.memory(|m| m.has_focus(id));
    let line = if focused { theme::ACCENT } else { theme::BORDER };
    ui.painter().rect(rect, 21, theme::FIELD, egui::Stroke::new(1.5, line), egui::StrokeKind::Inside);
    kit::glyph(
        ui.painter(),
        rect.left_center() + vec2(22.0, 0.0),
        icon::MAGNIFYING_GLASS,
        18.0,
        theme::MUTED,
        false,
    );

    let popup = app.search.suggest_open && !app.search.suggestions.is_empty();
    if focused && popup {
        let (up, down) = ui.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            (i.consume_key(none, egui::Key::ArrowUp), i.consume_key(none, egui::Key::ArrowDown))
        });
        if up || down {
            let s = &mut app.search;
            s.selected = views::step_selection(s.selected, s.suggestions.len(), down);
        }
    }
    let hint = theme::text("Titres, artistes, albums…", size::LABEL, weight::REGULAR);
    let edit = egui::TextEdit::singleline(&mut app.search.query)
        .id(id)
        .frame(egui::Frame::NONE)
        .hint_text(hint.color(theme::MUTED))
        .text_color(theme::TEXT)
        .font(egui::FontId::proportional(size::LABEL))
        .align(egui::Align2::LEFT_CENTER);
    let inner = Rect::from_min_max(rect.min + vec2(42.0, 2.0), rect.max - vec2(44.0, 2.0));
    let edit = ui.put(inner, edit);
    let s = &mut app.search;
    if std::mem::take(&mut s.focus_search) || (s.results.is_none() && s.query.is_empty() && !focused) {
        edit.request_focus();
    }
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    if edit.changed() {
        s.typed_at = Some(std::time::Instant::now());
        s.suggest_open = true;
        s.selected = None;
    }
    if edit.lost_focus() && enter {
        if let Some(text) = s.selected.filter(|_| popup).and_then(|i| s.suggestions.get(i)) {
            s.query = text.clone();
        }
        actions.push(Action::Search(s.query.clone()));
    }
    let mut clear = edit.lost_focus() && escape && !popup;
    if edit.lost_focus() && escape && popup {
        s.suggest_open = false;
        edit.request_focus();
    }
    if !s.query.is_empty() {
        let c = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), Vec2::splat(32.0));
        let r = ui.interact(c, id.with("clear"), Sense::click());
        clear |= kit::icon_btn_at(ui, c, r, icon::X, "Effacer", Btn { d: 32.0, ..Btn::default() }).clicked();
    }
    if clear {
        s.query.clear();
        s.last_query.clear();
        s.results = None;
        s.error = None;
        s.loading = false;
        s.suggestions.clear();
        s.suggest_open = false;
        edit.request_focus();
    }
    if let Some(at) = s.typed_at {
        let wait = views::SUGGEST_DELAY.saturating_sub(at.elapsed());
        if wait.is_zero() {
            s.typed_at = None;
            if !s.query.trim().is_empty() {
                actions.push(Action::Suggest(s.query.trim().to_owned()));
            }
        } else {
            ui.ctx().request_repaint_after(wait);
        }
    }
    if !(s.suggest_open && !s.query.trim().is_empty() && !s.suggestions.is_empty()) {
        return;
    }
    let mut picked = None;
    let list = egui::Area::new(id.with("list"))
        .order(egui::Order::Foreground)
        .fixed_pos(rect.left_bottom() + vec2(0.0, 6.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(theme::FLOATING)
                .corner_radius(theme::RADIUS_L)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(6)
                .show(ui, |ui| {
                    ui.set_width(rect.width() - 12.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (i, text) in s.suggestions.iter().enumerate() {
                        if views::suggestion_row(ui, text, s.selected == Some(i)).clicked() {
                            picked = Some(text.clone());
                        }
                    }
                });
        });
    if let Some(text) = picked {
        s.query = text.clone();
        actions.push(Action::Search(text));
    } else if let Some(pos) =
        ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten())
        && !list.response.rect.contains(pos)
        && !rect.contains(pos)
    {
        s.suggest_open = false;
    }
}

fn recent_searches(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    if app.searches.items().is_empty() {
        let text = "Cherche un titre, un artiste, un album ou une playlist.";
        kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Que veux-tu écouter ?", text, None);
        return;
    }
    ui.set_max_width(620.0_f32.min(ui.available_width() - 14.0));
    if kit::section(ui, "Recherches récentes", Some("Tout effacer")) {
        actions.push(Action::ClearSearches);
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for q in app.searches.items().to_vec() {
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
        kit::named(&r, &q);
        let t = kit::hover_t(ui, &r);
        ui.painter().rect_filled(rect, theme::RADIUS_S, kit::mix(Color32::TRANSPARENT, theme::HOVER, t));
        let c = rect.left_center() + vec2(18.0, 0.0);
        kit::glyph(ui.painter(), c, icon::CLOCK_COUNTER_CLOCKWISE, 18.0, theme::MUTED, false);
        let g = kit::line(ui.painter(), &q, size::BODY_L, weight::REGULAR, theme::TEXT, rect.width() - 90.0);
        ui.painter().galley(pos2(rect.left() + 40.0, rect.center().y - g.size().y / 2.0), g, theme::TEXT);
        kit::focus_ring(ui, &r, rect.shrink(2.0), theme::RADIUS_S);
        let x = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), Vec2::splat(32.0));
        let xr = ui.interact(x, r.id.with("x"), Sense::click());
        let o = Btn { d: 32.0, ..Btn::default() };
        if kit::icon_btn_at(ui, x, xr, icon::X, "Retirer de l'historique", o).clicked() {
            actions.push(Action::ForgetSearch(q));
        } else if r.clicked() {
            app.search.query = q.clone();
            actions.push(Action::Search(q));
        }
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
    count_and_refresh(head, count.as_deref(), actions);
    let items: Vec<_> = app.library.iter().cloned().map(Collection::Playlist).collect();
    let (loading, visit) = (app.library_loading, app.visit);
    scroll(ui, visit, |ui| {
        ui.add_space(12.0);
        if !items.is_empty() {
            kit::cards(ui, &items, usize::MAX, actions);
        } else if loading {
            skeleton_cards(ui, false);
        } else {
            let text = "Les playlists de ton compte YouTube Music apparaîtront ici.";
            let go = Some((icon::MAGNIFYING_GLASS, "Rechercher"));
            if kit::empty_state(ui, icon::PLAYLIST, "Aucune playlist", text, go) {
                actions.push(Action::Navigate(View::Search));
            }
        }
    });
}

/// Suite du bandeau des pages Bibliothèque et Artistes : pastille de compte,
/// et « Actualiser » à droite.
pub fn count_and_refresh(head: &mut Ui, count: Option<&str>, actions: &mut Vec<Action>) {
    if let Some(count) = count {
        head.add_space(12.0);
        widgets::pill(head, count);
    }
    head.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if kit::icon_btn(ui, icon::ARROW_CLOCKWISE, "Actualiser (F5)", Btn::default()).clicked() {
            actions.push(Action::Reload);
        }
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
// Playlist, album, titres aimés

/// En-tête d'une page de titres.
struct Header<'a> {
    item: Collection,
    kind: &'a str,
    meta: String,
    tracks: &'a [Track],
    /// Page d'artiste : `Some(abonné)`.
    follow: Option<bool>,
}

fn list(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let liked = app.view == View::Liked;
    let album = matches!(app.view, View::Album(_));
    let (tracks, loading, error): (&[Track], _, _) = if liked {
        (&app.liked.tracks, app.liked.loading, app.liked.error.as_ref())
    } else {
        (&app.list.list.tracks, app.list.loading, app.list.error.as_ref())
    };
    let l = &app.list.list;
    let item = match &app.view {
        View::Album(id) => Collection::Album(AlbumInfo {
            id: id.clone(),
            title: l.title.clone(),
            subtitle: l.subtitle.clone(),
            thumbnail: l.thumbnail.clone(),
        }),
        View::Playlist(id) => Collection::Playlist(PlaylistInfo {
            id: id.clone(),
            title: l.title.clone(),
            subtitle: l.subtitle.clone(),
            thumbnail: l.thumbnail.clone(),
        }),
        _ => Collection::Playlist(liked_playlist()),
    };
    let meta = views::meta_line(if liked { "" } else { item.subtitle() }, tracks);
    let header = Header { item, kind: if album { "Album" } else { "Playlist" }, meta, tracks, follow: None };
    let mut filter = app.list_filter.clone();
    let stuck = sticky(head, app.visit, &header, actions);
    head.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.allocate_ui_with_layout(
            vec2(250.0, 36.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                views::filter_field(ui, &mut filter);
            },
        );
    });

    let shown = views::filtered(tracks, &filter);
    let single = tracks.first().map(|t| t.artist.as_str());
    let same = album && tracks.iter().all(|t| Some(t.artist.as_str()) == single);
    let rows =
        Rows { cover: !album, album: !album, hide_artist: single.filter(|_| same), ..Rows::new(app, pv) };
    let offset = scroll(ui, app.visit, |ui| {
        let searching = !filter.trim().is_empty();
        if !searching {
            page_header(ui, &header, actions);
            ui.add_space(14.0);
        }
        let failure = error.map(views::load_error_text);
        match views::list_placeholder(tracks.len(), shown.len(), loading, failure) {
            None => {
                rows.header(ui);
                if let Some(i) = rows.show(ui, "list", tracks, &shown, actions) {
                    actions.push(Action::PlayList(tracks.to_vec(), i));
                }
            }
            Some(Placeholder::Loading) => widgets::skeleton_rows(ui, 8),
            Some(Placeholder::Failed(text)) => failed(ui, "Impossible de charger les titres", text, actions),
            Some(Placeholder::Empty) => {
                let text = "Ajoute des titres depuis leur menu « … ».";
                let text = if liked { "Clique sur le cœur d'un titre pour le retrouver ici." } else { text };
                let go = Some((icon::MAGNIFYING_GLASS, "Rechercher"));
                if kit::empty_state(ui, icon::MUSIC_NOTES, "Cette liste est vide", text, go) {
                    actions.push(Action::Navigate(View::Search));
                }
            }
            Some(Placeholder::NoMatch) => {
                let text = format!("Aucun titre ne correspond à « {} ».", filter.trim());
                kit::empty_state(ui, icon::MAGNIFYING_GLASS, "Aucun titre trouvé", &text, None);
            }
        }
    });
    remember_offset(ui, app.visit, offset, stuck);
    app.list_filter = filter;
}

/// Une fois l'en-tête sorti de l'écran, son titre et ▶ passent dans le
/// bandeau du haut. Renvoie `true` si c'est le cas.
fn sticky(head: &mut Ui, visit: u64, h: &Header, actions: &mut Vec<Action>) -> bool {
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

fn remember_offset(ui: &Ui, visit: u64, offset: f32, stuck: bool) {
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(("page_offset", visit)), offset));
    if (offset > 110.0) != stuck {
        ui.ctx().request_repaint();
    }
}

/// Pochette, titre, infos et boutons sur un seul bloc, plus bas dans une
/// petite fenêtre : les titres arrivent sans défiler.
fn page_header(ui: &mut Ui, h: &Header, actions: &mut Vec<Action>) {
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
    if kit::icon_btn(ui, icon::LIST_PLUS, "Ajouter à la file", o).clicked() {
        actions.push(Action::Enqueue(h.tracks.to_vec()));
    }
    if let Some(on) = h.follow {
        let (ic, label) = if on { (icon::CHECK, "Abonné") } else { (icon::USER_PLUS, "Suivre") };
        if kit::button(ui, Kind::Outline, Some(ic), label, true).clicked() {
            actions.push(Action::SetSubscribed(!on));
        }
    } else if kit::icon_btn(ui, icon::ARROW_CLOCKWISE, "Rafraîchir (F5)", Btn { d: 40.0, ..Btn::default() })
        .clicked()
    {
        actions.push(Action::Reload);
    }
}

// ---------------------------------------------------------------------------
// Artiste

/// Titres montrés avant « Tout afficher ».
const POPULAR: usize = 5;

fn artist(app: &mut App, head: &mut Ui, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let Some(state) = &app.artist else { return };
    let info: &ArtistInfo = &state.info;
    let tracks = &state.page.tracks;
    let header = Header {
        item: Collection::Artist(info.clone()),
        kind: "Artiste",
        meta: super::artists::subscribers_label(&info.subtitle),
        tracks,
        follow: (!state.page.channel_id.is_empty()).then_some(state.page.subscribed),
    };
    let stuck = sticky(head, app.visit, &header, actions);
    let rows = Rows { hide_artist: Some(&info.name), ..Rows::new(app, pv) };
    let mut toggle = false;
    let offset = scroll(ui, app.visit, |ui| {
        page_header(ui, &header, actions);
        if state.loading {
            ui.add_space(20.0);
            widgets::skeleton_rows(ui, 5);
            return;
        }
        if let Some(err) = &state.error {
            failed(ui, "Impossible de charger cet artiste", err, actions);
            return;
        }
        if tracks.is_empty() && state.page.albums.is_empty() && state.page.singles.is_empty() {
            let text = "YouTube Music ne propose ni titre ni album pour cet artiste.";
            kit::empty_state(ui, icon::MICROPHONE_STAGE, "Rien à afficher", text, None);
            return;
        }
        if !tracks.is_empty() {
            let n = if state.show_all { tracks.len() } else { tracks.len().min(POPULAR) };
            let label = if state.show_all { "Réduire" } else { "Tout afficher" };
            toggle = kit::section(ui, "Populaires", (tracks.len() > POPULAR).then_some(label));
            let order: Vec<_> = (0..n).collect();
            if let Some(i) = rows.show(ui, "top", tracks, &order, actions) {
                actions.push(Action::PlayList(tracks.clone(), i));
            }
        }
        for (title, list) in [("Albums", &state.page.albums), ("Singles et EP", &state.page.singles)] {
            if !list.is_empty() {
                kit::section(ui, title, None);
                let list: Vec<_> = list.iter().cloned().map(Collection::Album).collect();
                kit::cards(ui, &list, usize::MAX, actions);
            }
        }
    });
    remember_offset(ui, app.visit, offset, stuck);
    if toggle && let Some(s) = &mut app.artist {
        s.show_all = !s.show_all;
    }
}
