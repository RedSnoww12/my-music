//! Composants des pages et du lecteur : icônes centrées sur leur dessin,
//! contour de focus, nom pour les lecteurs d'écran, cartes de largeur souple,
//! lignes de titres. Couleurs, tailles et rayons viennent de `theme.rs`.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, rounded_cover, widgets};
use crate::api::{Collection, LIKED_PLAYLIST_ID, PlaylistInfo, Track, format_duration, resize_google_thumb};
use crate::app::{Action, App, Edit};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};
use std::collections::HashSet;

pub use widgets::{brighten, hover_t, line, mix};

/// Icône centrée sur son dessin, pas sur sa case de police : plus de
/// décalage entre l'icône et le texte voisin (#114).
pub fn glyph(p: &egui::Painter, center: egui::Pos2, ic: &str, size: f32, color: Color32, filled: bool) {
    let family = if filled { theme::ICON_FILL_FAMILY } else { theme::ICON_FAMILY };
    let g = p.layout_no_wrap(ic.to_owned(), FontId::new(size, FontFamily::Name(family.into())), color);
    p.galley(center - g.mesh_bounds.center().to_vec2(), g, color);
}

/// Contour violet de l'élément qui a le focus clavier (#113).
pub fn focus_ring(ui: &Ui, r: &Response, rect: Rect, radius: impl Into<CornerRadius>) {
    if r.has_focus() {
        ui.painter().rect_stroke(rect, radius, Stroke::new(2.0, theme::ACCENT), StrokeKind::Outside);
    }
}

/// Nom et rôle pour les lecteurs d'écran.
pub fn named(r: &Response, name: &str) {
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.enabled(), name));
}

/// [`named`] pour ce qui est choisi ou non : interrupteur, puce, ligne de menu.
pub fn named_choice(r: &Response, role: egui::Role, name: &str, on: bool) {
    r.widget_info(|| egui::WidgetInfo::selected(role, r.enabled(), on, name));
}

#[derive(Clone, Copy)]
pub struct Btn {
    pub active: bool,
    pub filled: bool,
    pub enabled: bool,
    pub d: f32,
}

impl Default for Btn {
    fn default() -> Self {
        Self { active: false, filled: false, enabled: true, d: 36.0 }
    }
}

/// Bouton rond à icône. Un réglage actif a aussi un point sous l'icône :
/// la couleur seule ne suffit pas à tout le monde.
pub fn icon_btn(ui: &mut Ui, ic: &str, tip: &str, o: Btn) -> Response {
    let sense = if o.enabled { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(o.d), sense);
    icon_btn_at(ui, rect, r, ic, tip, o)
}

pub fn icon_btn_at(ui: &Ui, rect: Rect, r: Response, ic: &str, tip: &str, o: Btn) -> Response {
    named(&r, tip);
    if ui.is_rect_visible(rect) {
        let t = if o.enabled { hover_t(ui, &r) } else { 0.0 };
        let p = ui.painter();
        p.circle_filled(
            rect.center(),
            o.d / 2.0,
            mix(Color32::TRANSPARENT, Color32::from_white_alpha(22), t),
        );
        let color = match (o.enabled, o.active) {
            (false, _) => mix(theme::TRACK, theme::MUTED, 0.45),
            (true, true) => theme::ACCENT,
            _ => mix(theme::ICON, Color32::WHITE, t),
        };
        glyph(p, rect.center(), ic, size::ICON, color, o.filled);
        if o.active && !o.filled {
            p.circle_filled(pos2(rect.center().x, rect.bottom() - 3.0), 1.75, theme::ACCENT);
        }
        focus_ring(ui, &r, rect.shrink(1.0), (o.d / 2.0) as u8);
    }
    r.on_hover_text(tip)
}

/// Bouton rond plein (lecture).
pub fn play_btn(ui: &mut Ui, ic: &str, fill: Color32, d: f32, enabled: bool, tip: &str) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(d), sense);
    named(&r, tip);
    let t = if enabled { hover_t(ui, &r) } else { 0.0 };
    let p = ui.painter();
    let fill = if enabled { mix(fill, Color32::WHITE, 0.15 * t) } else { theme::TRACK };
    p.circle_filled(rect.center(), d / 2.0, fill);
    // Le triangle paraît centré un peu à droite de son milieu.
    let nudge = if ic == icon::PLAY { d * 0.02 } else { 0.0 };
    glyph(p, rect.center() + vec2(nudge, 0.0), ic, d * 0.44, theme::ON_ACCENT, true);
    focus_ring(ui, &r, rect.expand(2.0), (d / 2.0) as u8 + 2);
    r.on_hover_text(tip)
}

/// État vide ou erreur. Dans une petite fenêtre, l'illustration disparaît
/// pour que le bouton reste visible sans défiler.
pub fn empty_state(ui: &mut Ui, ic: &str, title: &str, text: &str, action: Option<(&str, &str)>) -> bool {
    let small = ui.ctx().content_rect().height() < 600.0;
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(if small { 18.0 } else { 48.0 });
        if !small {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 36.0, theme::ACCENT.gamma_multiply(0.16));
            glyph(ui.painter(), r.center(), ic, 32.0, theme::ACCENT, false);
            ui.add_space(18.0);
        }
        ui.label(theme::text(title, size::TITLE - 2.0, weight::BOLD).color(theme::TEXT));
        ui.add_space(6.0);
        ui.scope(|ui| {
            ui.set_max_width((ui.available_width() - 16.0).min(360.0));
            ui.label(theme::text(text, size::BODY, weight::REGULAR).color(theme::MUTED));
        });
        if let Some((ic, label)) = action {
            ui.add_space(16.0);
            // Dans un bouton plein l'icône est remplie : pas pour la loupe ni le +.
            let ic = (![icon::MAGNIFYING_GLASS, icon::PLUS].contains(&ic)).then_some(ic);
            clicked = widgets::button(ui, widgets::Kind::Primary, ic, label, true).clicked();
        }
        ui.add_space(24.0);
    });
    clicked
}

/// Texte cliquable, souligné au survol ; posé à `pos` (coin haut gauche).
#[derive(Clone, Copy)]
pub struct Link {
    pub size: f32,
    pub color: Color32,
    pub max_w: f32,
    /// Faux : simple texte (YouTube Music n'a pas donné la page à ouvrir).
    pub on: bool,
}

pub fn link_at(ui: &Ui, id: Id, pos: egui::Pos2, text: &str, o: Link) -> Response {
    let g = line(ui.painter(), text, o.size, weight::REGULAR, o.color, o.max_w);
    let rect = Rect::from_min_size(pos, g.size());
    if !o.on {
        ui.painter().galley(pos, g, o.color);
        return ui.interact(rect, id, Sense::empty());
    }
    let r = ui.interact(rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    named(&r, text);
    let color = mix(o.color, theme::TEXT, hover_t(ui, &r));
    ui.painter().galley_with_override_text_color(pos, g, color);
    if r.hovered() || r.has_focus() {
        ui.painter().hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(1.0, color));
    }
    r
}

/// Titre de section, avec un lien facultatif à droite (« Tout afficher »).
pub fn section(ui: &mut Ui, title: &str, more: Option<&str>) -> bool {
    ui.add_space(22.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let g = line(ui.painter(), title, size::SUBTITLE + 1.0, weight::BOLD, theme::TEXT, rect.width());
    ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, theme::TEXT);
    let mut clicked = false;
    if let Some(label) = more {
        let g = line(ui.painter(), label, size::BODY, weight::SEMIBOLD, theme::MUTED, 200.0);
        let pos = pos2(rect.right() - g.size().x, rect.center().y - g.size().y / 2.0);
        let o = Link { size: size::BODY, color: theme::MUTED, max_w: 200.0, on: true };
        clicked = link_at(ui, ui.scope_id().with(("more", title)), pos, label, o).clicked();
    }
    ui.add_space(8.0);
    clicked
}

// ---------------------------------------------------------------------------
// Cartes

const CARD_GAP: f32 = 16.0;

/// Nombre de colonnes et largeur des cartes : elles remplissent la ligne, la
/// première est alignée sur le titre de la section.
pub fn columns(width: f32) -> (usize, f32) {
    let n = ((width + CARD_GAP) / (144.0 + CARD_GAP)).floor().max(2.0);
    (n as usize, ((width - CARD_GAP * (n - 1.0)) / n).floor())
}

/// Grille de cartes, limitée à `rows` lignes (`usize::MAX` : toutes).
pub fn cards(ui: &mut Ui, items: &[Collection], rows: usize, actions: &mut Vec<Action>) {
    cards_with(ui, items, rows, |i| subtitle(&items[i]), actions);
}

/// [`cards`] avec un sous-titre choisi pour chaque carte.
pub fn cards_with(
    ui: &mut Ui,
    items: &[Collection],
    rows: usize,
    subtitle: impl Fn(usize) -> String,
    actions: &mut Vec<Action>,
) {
    let (n, w) = columns(ui.available_width());
    let id = ui.next_auto_id();
    ui.spacing_mut().item_spacing.y = 0.0;
    for (r, chunk) in items.chunks(n).take(rows).enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), w + 58.0), Sense::hover());
        if !ui.is_rect_visible(row) {
            continue;
        }
        for (c, item) in chunk.iter().enumerate() {
            let min = row.min + vec2(c as f32 * (w + CARD_GAP), 0.0);
            let rect = Rect::from_min_size(min, vec2(w, w + 46.0));
            card(ui, id.with((r, c)), rect, item, &subtitle(r * n + c), actions);
        }
    }
}

fn card(ui: &mut Ui, id: Id, rect: Rect, item: &Collection, subtitle: &str, actions: &mut Vec<Action>) {
    let r = ui.interact(rect, id, Sense::click());
    named(&r, item.title());
    let hovered = ui.rect_contains_pointer(rect) || r.has_focus();
    let t = ui.ctx().animate_bool_with_time(id.with("h"), hovered, 0.12);
    ui.painter().rect_filled(rect.expand(7.0), theme::RADIUS_L, mix(Color32::TRANSPARENT, theme::HOVER, t));
    let side = rect.width();
    let round = matches!(item, Collection::Artist(_));
    let cover = Rect::from_min_size(rect.min, Vec2::splat(side));
    cover_of(ui, cover, item, if round { side / 2.0 } else { f32::from(theme::RADIUS_M) });

    let x = |w: f32| {
        if round { cover.center().x - w / 2.0 } else { rect.left() }
    };
    let p = ui.painter();
    let g = line(p, item.title(), size::BODY, weight::SEMIBOLD, theme::TEXT, side);
    let cut = g.elided;
    p.galley(pos2(x(g.size().x), cover.bottom() + 8.0), g, theme::TEXT);
    let g = line(p, subtitle, size::CAPTION, weight::REGULAR, theme::MUTED, side);
    p.galley(pos2(x(g.size().x), cover.bottom() + 27.0), g, theme::MUTED);
    focus_ring(ui, &r, rect.expand(5.0), theme::RADIUS_L);

    if t > 0.0 {
        let play = Rect::from_center_size(cover.right_bottom() - Vec2::splat(28.0), Vec2::splat(40.0));
        if play_over(ui, id.with("play"), play, t, &format!("Lire {}", item.title())) {
            actions.push(Action::PlayCollection(item.clone()));
            return;
        }
    }
    let r = if cut { r.on_hover_text(item.title()) } else { r };
    if r.clicked() {
        actions.push(super::home::open_action(item.clone()));
    }
}

/// Bouton ▶ violet posé sur une carte ou une tuile survolée.
pub fn play_over(ui: &Ui, id: Id, rect: Rect, t: f32, name: &str) -> bool {
    let r = ui.interact(rect, id, Sense::click());
    named(&r, name);
    let p = ui.painter();
    let (c, d) = (rect.center(), rect.width());
    p.circle_filled(c + vec2(0.0, 2.0), d / 2.0, Color32::from_black_alpha((70.0 * t) as u8));
    p.circle_filled(c, d / 2.0, mix(theme::ACCENT, Color32::WHITE, 0.18 * hover_t(ui, &r)).gamma_multiply(t));
    glyph(p, c + vec2(0.5, 0.0), icon::PLAY, d * 0.42, theme::ON_ACCENT.gamma_multiply(t), true);
    focus_ring(ui, &r, rect.expand(1.0), 22);
    r.clicked()
}

/// Pochette d'une collection dans `rect` (cœur pour les titres aimés).
pub fn cover_of(ui: &mut Ui, rect: Rect, item: &Collection, radius: impl Into<CornerRadius>) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    if item.id() == LIKED_PLAYLIST_ID {
        super::home::liked_tile(&mut child, rect.width(), radius);
    } else {
        // Une image à la taille utile : les petites ne coûtent presque rien.
        let px = if rect.width() > 64.0 { 300 } else { 128 };
        let thumb = item.thumbnail().map(|u| resize_google_thumb(u, px));
        rounded_cover(&mut child, thumb.as_deref(), rect.width(), radius);
    }
}

fn subtitle(item: &Collection) -> String {
    match item {
        Collection::Artist(_) => "Artiste".into(),
        Collection::Album(a) => format!("Album · {}", a.subtitle.replace(" • ", " · ")),
        Collection::Playlist(p) => format!("Playlist · {}", p.subtitle.replace(" • ", " · ")),
    }
}

// ---------------------------------------------------------------------------
// Lignes de titres

pub struct Rows<'a> {
    pub library: &'a [PlaylistInfo],
    pub liked: &'a HashSet<String>,
    pub current: Option<&'a str>,
    /// Pochette à gauche. Inutile sur un album : elle est déjà en grand.
    pub cover: bool,
    /// Colonne « Album », si la place le permet.
    pub album: bool,
    /// Numéro à gauche.
    pub number: bool,
    /// Artiste déjà écrit dans l'en-tête de la page : pas répété.
    pub hide_artist: Option<&'a str>,
    /// Playlist du compte dont on montre les titres : on peut les en retirer.
    pub playlist: Option<&'a PlaylistInfo>,
}

impl<'a> Rows<'a> {
    pub fn new(app: &'a App, pv: &'a PlayerView) -> Self {
        Self {
            library: &app.library,
            liked: &app.liked.ids,
            current: pv.current.as_ref().map(|t| t.video_id.as_str()),
            cover: true,
            album: true,
            number: true,
            hide_artist: None,
            playlist: None,
        }
    }

    pub fn height(&self) -> f32 {
        if self.cover { super::ROW_HEIGHT } else { 44.0 }
    }

    fn album_w(&self, width: f32) -> f32 {
        if self.album && width >= 620.0 { (width * 0.28).min(320.0) } else { 0.0 }
    }

    /// En-têtes des colonnes.
    pub fn header(&self, ui: &mut Ui) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
        let p = ui.painter();
        let y = rect.center().y - 2.0;
        let text = |x: f32, s: &str, a: Align2| {
            p.text(pos2(x, y), a, s, FontId::proportional(size::SMALL), theme::MUTED);
        };
        text(rect.left() + 20.0, "#", Align2::CENTER_CENTER);
        text(rect.left() + 44.0, "Titre", Align2::LEFT_CENTER);
        let album = self.album_w(rect.width());
        if album > 0.0 {
            text(rect.right() - RIGHT - album, "Album", Align2::LEFT_CENTER);
        }
        glyph(p, pos2(rect.right() - 62.0, y), icon::CLOCK, 16.0, theme::MUTED, false);
        p.hline(rect.x_range(), rect.bottom() - 4.0, Stroke::new(1.0, theme::LINE));
    }

    /// `tracks[i]` pour chaque `i` de `order`. Seules les lignes visibles sont
    /// traitées : le coût ne dépend pas de la longueur de la liste (#103).
    pub fn show(
        &self,
        ui: &mut Ui,
        salt: &str,
        tracks: &[Track],
        order: &[usize],
        actions: &mut Vec<Action>,
    ) -> Option<usize> {
        let h = self.height();
        let (all, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), h * order.len() as f32), Sense::hover());
        let clip = ui.clip_rect();
        let mut clicked = None;
        for n in visible(clip.top() - all.top(), clip.bottom() - all.top(), h, order.len()) {
            let i = order[n];
            let rect = Rect::from_min_size(all.min + vec2(0.0, n as f32 * h), vec2(all.width(), h));
            let id = ui.scope_id().with((salt, i));
            if self.row(ui, id, rect.shrink2(vec2(0.0, 1.0)), &tracks[i], i + 1, actions) {
                clicked = Some(i);
            }
        }
        clicked
    }

    fn row(&self, ui: &mut Ui, id: Id, rect: Rect, t: &Track, n: usize, actions: &mut Vec<Action>) -> bool {
        let r = ui.interact(rect, id, Sense::click());
        named(&r, &format!("{}, {}", t.title, t.artist));
        let more_rect = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), Vec2::splat(34.0));
        let more = ui.interact(more_rect, id.with("more"), Sense::click());
        named(&more, "Plus d'actions");
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more));
        let hot = ui.rect_contains_pointer(rect) || r.has_focus() || more.has_focus() || open;
        let current = self.current == Some(t.video_id.as_str());
        let liked = self.liked.contains(&t.video_id);
        let a = ui.ctx().animate_bool_with_time(id.with("h"), hot, 0.12);
        let base = if current { theme::SELECTED } else { Color32::TRANSPARENT };
        ui.painter().rect_filled(rect, theme::RADIUS_S, mix(base, Color32::from_white_alpha(16), a));
        focus_ring(ui, &r, rect.shrink(2.0), theme::RADIUS_S);

        let mut x = rect.left() + 8.0;
        let cy = rect.center().y;
        if self.number {
            let c = pos2(x + 12.0, cy);
            let p = ui.painter();
            if hot {
                glyph(p, c, icon::PLAY, 15.0, if current { theme::ACCENT } else { theme::TEXT }, true);
            } else if current {
                glyph(p, c, icon::SPEAKER_HIGH, 16.0, theme::ACCENT, true);
            } else {
                let font = FontId::proportional(size::SMALL);
                p.text(c, Align2::CENTER_CENTER, n.to_string(), font, theme::MUTED);
            }
            x += 36.0;
        }
        if self.cover {
            let c = Rect::from_min_size(pos2(x, cy - 20.0), Vec2::splat(40.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(c));
            rounded_cover(&mut child, t.thumbnail.as_deref(), 40.0, 6.0);
            x = c.right() + 12.0;
        }
        let album_w = self.album_w(rect.width());
        let w = rect.right() - RIGHT - album_w - 12.0 - x;
        let color = if current { theme::ACCENT } else { theme::TEXT };
        let title = line(ui.painter(), &t.title, size::BODY, weight::SEMIBOLD, color, w);
        let cut = title.elided;
        let show_artist = self.hide_artist != Some(t.artist.as_str());
        let (th, ah) = (title.size().y, if show_artist { 18.0 } else { 0.0 });
        let y = cy - (th + ah) / 2.0;
        ui.painter().galley(pos2(x, y), title, color);
        let link = Link { size: size::SMALL, color: theme::MUTED, max_w: w, on: t.artist_id.is_some() };
        if show_artist && link_at(ui, id.with("artist"), pos2(x, y + th + 1.0), &t.artist, link).clicked() {
            actions.push(Action::OpenArtistOf(t.clone()));
        }
        if album_w > 0.0
            && let Some(album) = &t.album
        {
            let ax = rect.right() - RIGHT - album_w;
            let link = Link { max_w: album_w - 16.0, on: t.album_id.is_some(), ..link };
            if link_at(ui, id.with("album"), pos2(ax, cy - 8.0), album, link).clicked() {
                actions.push(Action::OpenAlbumOf(t.clone()));
            }
        }

        // ♥, durée, ⋯
        if hot || liked {
            let c = Rect::from_center_size(pos2(rect.right() - RIGHT + 18.0, cy), Vec2::splat(34.0));
            let b = ui.interact(c, id.with("like"), Sense::click());
            let tip = if liked { "Retirer des titres aimés" } else { "J'aime" };
            let o = Btn { active: liked, filled: liked, d: 34.0, ..Btn::default() };
            if icon_btn_at(ui, c, b, icon::HEART, tip, o).clicked() {
                actions.push(Action::SetLiked(t.clone(), !liked));
            }
        }
        let d = t.duration.map(format_duration).unwrap_or_default();
        let font = FontId::proportional(size::SMALL);
        ui.painter().text(pos2(rect.right() - 46.0, cy), Align2::RIGHT_CENTER, d, font, theme::MUTED);
        if hot {
            let o = Btn { d: 34.0, ..Btn::default() };
            icon_btn_at(ui, more_rect, more.clone(), icon::DOTS_THREE, "Plus d'actions", o);
        }
        let mut menu = |ui: &mut Ui| {
            track_menu(ui, self.library, liked, t, actions);
            let Some(playlist) = self.playlist.filter(|_| t.entry_id.is_some()) else { return };
            ui.separator();
            if ui.button((theme::ic(icon::TRASH, 17.0), "Retirer de la playlist")).clicked() {
                actions.push(Action::RemoveFromPlaylist { playlist: playlist.clone(), track: t.clone() });
                ui.close();
            }
        };
        egui::Popup::menu(&more).show(&mut menu);
        r.context_menu(&mut menu);
        let r = if cut && !open { r.on_hover_text(&t.title) } else { r };
        r.clicked()
    }
}

/// Bloc de droite d'une ligne : ♥, durée, ⋯.
const RIGHT: f32 = 128.0;

/// Lignes de hauteur `h` qui touchent la zone `top..bottom`, parmi `len`.
pub fn visible(top: f32, bottom: f32, h: f32, len: usize) -> std::ops::Range<usize> {
    let first = (top / h).floor().max(0.0) as usize;
    let last = (bottom / h).ceil().max(0.0) as usize;
    first.min(len)..last.min(len)
}

/// Playlists où l'on peut ajouter un titre : pas « Titres aimés » ni les
/// épisodes à écouter plus tard (`SE`).
pub fn editable(library: &[PlaylistInfo]) -> impl Iterator<Item = &PlaylistInfo> {
    library.iter().filter(|p| p.id != LIKED_PLAYLIST_ID && p.id != "SE")
}

/// Menu d'un titre : toutes les lignes ont une icône, au même retrait (#114).
pub fn track_menu(ui: &mut Ui, library: &[PlaylistInfo], liked: bool, t: &Track, actions: &mut Vec<Action>) {
    ui.set_min_width(220.0);
    let item = |ui: &mut Ui, ic: &str, label: &str| {
        let hit = ui.button((theme::ic(ic, 17.0), label)).clicked();
        if hit {
            ui.close();
        }
        hit
    };
    if item(ui, icon::ARROW_BEND_DOWN_RIGHT, "Lire ensuite") {
        actions.push(Action::PlayNext(t.clone()));
    }
    if item(ui, icon::LIST_PLUS, "Ajouter à la file d'attente") {
        actions.push(Action::Enqueue(vec![t.clone()]));
    }
    ui.menu_button((theme::ic(icon::PLAYLIST, 17.0), "Ajouter à une playlist"), |ui| {
        egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            ui.set_max_width(260.0);
            if ui.button((theme::ic(icon::PLUS, 15.0), "Nouvelle playlist…")).clicked() {
                actions.push(Action::EditPlaylist(Edit::Create(Some(t.clone()))));
                ui.close();
            }
            for p in editable(library) {
                if ui.add(egui::Button::new(&p.title).truncate()).clicked() {
                    actions.push(Action::AddToPlaylist { playlist: p.clone(), track: t.clone() });
                    ui.close();
                }
            }
        });
    });
    let (ic, label) =
        if liked { (icon::HEART_BREAK, "Retirer des titres aimés") } else { (icon::HEART, "J'aime") };
    if item(ui, ic, label) {
        actions.push(Action::SetLiked(t.clone(), !liked));
    }
    ui.separator();
    if t.artist_id.is_some() && item(ui, icon::MICROPHONE_STAGE, "Aller à l'artiste") {
        actions.push(Action::OpenArtistOf(t.clone()));
    }
    if t.album_id.is_some() && item(ui, icon::VINYL_RECORD, "Aller à l'album") {
        actions.push(Action::OpenAlbumOf(t.clone()));
    }
    if item(ui, icon::LINK, "Copier le lien") {
        actions.push(Action::CopyLink(t.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_rows_are_drawn() {
        assert_eq!(visible(0.0, 500.0, 50.0, 400), 0..10);
        assert_eq!(visible(125.0, 300.0, 50.0, 400), 2..6);
        // Liste plus basse ou plus haute que l'écran : rien.
        assert!(visible(-900.0, -400.0, 50.0, 400).is_empty());
        assert!(visible(90_000.0, 90_500.0, 50.0, 400).is_empty());
        assert_eq!(visible(0.0, 500.0, 50.0, 3), 0..3);
    }

    #[test]
    fn cards_fill_the_row() {
        for w in [420.0, 600.0, 812.0, 1600.0] {
            let (n, c) = columns(w);
            let used = c * n as f32 + CARD_GAP * (n as f32 - 1.0);
            assert!(used <= w && w - used < n as f32, "{w} : {n} cartes de {c}");
        }
    }
}
