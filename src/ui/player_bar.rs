//! Lecteur flottant en pilule : titre et artiste, commandes, volume, file
//! d'attente et « ⋯ ». La page s'arrête au-dessus de lui.

use super::kit::{self, Btn, Link};
use super::theme::{self, icon, size, weight};
use super::{PlayerView, rounded_cover, widgets};
use crate::api::{PlaylistInfo, Track, format_duration};
use crate::app::{Action, App, View};
use crate::player::Command;
use crate::player::queue::Repeat;
use crate::player::sleep::{PRESETS_MIN, SleepMode, SleepStatus, format_remaining};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Ui, Vec2, pos2, vec2};
use std::time::Duration;

pub const HEIGHT: f32 = 78.0;
/// En dessous, le curseur de volume passe dans une bulle.
const WIDE: f32 = 780.0;

pub fn draw(app: &mut App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let p = ui.painter();
    let shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) };
    p.add(shadow.as_shape(rect, theme::RADIUS_PILL));
    p.rect_filled(rect, theme::RADIUS_PILL, theme::FLOATING);

    let inner = rect.shrink2(vec2(12.0, 8.0));
    let wide = inner.width() >= WIDE;
    let right_w = if wide { 36.0 * 3.0 + 96.0 + 12.0 } else { 36.0 * 3.0 + 8.0 };
    // Le titre prend tout ce que les commandes n'utilisent pas.
    let center_w = (inner.width() * 0.39).clamp(204.0, 280.0);
    let left_w = (inner.width() - right_w - 24.0 - center_w).clamp(170.0, 320.0);
    // Commandes au centre du lecteur, ou du reste si la place manque.
    let free = Rect::from_min_max(
        pos2(inner.left() + left_w + 12.0, inner.top()),
        pos2(inner.right() - right_w - 12.0, inner.bottom()),
    );
    let half = (inner.center().x - free.left()).min(free.right() - inner.center().x);
    let center = if half > 150.0 {
        Rect::from_center_size(inner.center(), vec2((half * 2.0).min(560.0), inner.height()))
    } else {
        free
    };

    track_info(app, ui, inner.with_max_x(inner.left() + left_w), pv, actions);
    let transport = Rect::from_min_size(center.min, vec2(center.width(), 40.0));
    controls(ui, transport, pv, 40.0, 34.0, actions);
    progress(ui, center.with_min_y(center.bottom() - 18.0), pv, theme::ACCENT, actions);

    let mut right = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner.with_min_x(inner.right() - right_w))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right.spacing_mut().item_spacing.x = 4.0;
    more(app, &mut right, pv, actions);
    let side = ui.ctx().content_rect().width() >= super::SIDE_QUEUE;
    let on = if side { app.queue_open } else { app.view == View::Queue };
    let tip = format!("File d'attente ({})", app.queue_cache.1.len());
    if kit::icon_btn(&mut right, icon::QUEUE, &tip, Btn { active: on, ..Btn::default() }).clicked() {
        match (side, on) {
            (true, _) => app.queue_open = !app.queue_open,
            (false, true) => actions.push(Action::Back),
            (false, false) => actions.push(Action::Navigate(View::Queue)),
        }
    }
    volume(&mut right, pv, wide, actions);
}

/// Pochette (ouvre « En lecture »), titre, artiste cliquable et ♥.
fn track_info(app: &App, ui: &mut Ui, rect: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let cover = Rect::from_min_size(pos2(rect.left(), rect.center().y - 27.0), Vec2::splat(54.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cover));
    let thumb = pv.current.as_ref().and_then(|t| t.thumbnail.as_deref());
    rounded_cover(&mut child, thumb, 54.0, f32::from(theme::RADIUS_M));
    let x = cover.right() + 12.0;
    let w = rect.right() - x - 40.0;
    let Some(track) = &pv.current else {
        let g =
            kit::line(ui.painter(), "Rien en lecture", size::BODY, weight::MEDIUM, theme::MUTED, w + 40.0);
        ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, theme::MUTED);
        return;
    };
    // Pochette et titre ouvrent « En lecture » ; l'artiste ouvre sa page.
    let zone = Rect::from_min_max(cover.min, pos2(x + w, rect.center().y));
    let hit = zone.union(cover);
    let r = ui.interact(hit, ui.scope_id().with("open_np"), Sense::click());
    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::named(&r, "Ouvrir En lecture");
    let t = kit::hover_t(ui, &r);
    if t > 0.0 {
        ui.painter().rect_filled(cover, theme::RADIUS_M, Color32::from_black_alpha((130.0 * t) as u8));
        kit::glyph(
            ui.painter(),
            cover.center(),
            icon::CARET_UP,
            22.0,
            Color32::WHITE.gamma_multiply(t),
            false,
        );
    }
    kit::focus_ring(ui, &r, cover, theme::RADIUS_M);
    let g = kit::line(ui.painter(), &track.title, size::BODY_L, weight::SEMIBOLD, theme::TEXT, w);
    let cut = g.elided;
    ui.painter().galley(pos2(x, rect.center().y - g.size().y - 0.5), g, theme::TEXT);
    let r = if cut { r.on_hover_text(&track.title) } else { r };
    if r.clicked() {
        actions.push(Action::Navigate(View::NowPlaying));
    }
    let y = rect.center().y + 2.0;
    if let Some(err) = &pv.error {
        let g = kit::line(ui.painter(), "Lecture impossible", size::SMALL, weight::MEDIUM, theme::DANGER, w);
        let r = Rect::from_min_size(pos2(x, y), g.size());
        ui.painter().galley(r.min, g, theme::DANGER);
        ui.interact(r, ui.scope_id().with("p_err"), Sense::hover()).on_hover_text(err);
    } else {
        let o = Link { size: size::SMALL, color: theme::MUTED, max_w: w, on: track.artist_id.is_some() };
        if kit::link_at(ui, ui.scope_id().with("p_artist"), pos2(x, y), &track.artist, o).clicked() {
            actions.push(Action::OpenArtistOf(track.clone()));
        }
    }
    let c = Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), Vec2::splat(34.0));
    let b = ui.interact(c, ui.scope_id().with("p_like"), Sense::click());
    like(app, ui, c, b, track, actions);
}

pub fn like(app: &App, ui: &Ui, rect: Rect, r: egui::Response, track: &Track, actions: &mut Vec<Action>) {
    let liked = app.liked.ids.contains(&track.video_id);
    let tip = if liked { "Retirer des titres aimés" } else { "J'aime" };
    let o = Btn { active: liked, filled: liked, d: rect.width(), ..Btn::default() };
    if kit::icon_btn_at(ui, rect, r, icon::HEART, tip, o).clicked() {
        actions.push(Action::SetLiked(track.clone(), !liked));
    }
}

/// Aléatoire, précédent, lecture, suivant, répéter, centrés dans `rect`.
pub fn controls(ui: &mut Ui, rect: Rect, pv: &PlayerView, play: f32, small: f32, actions: &mut Vec<Action>) {
    let gap = if play > 50.0 { 14.0 } else { 6.0 };
    let w = 4.0 * small + play + 4.0 * gap;
    let mut ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(Rect::from_center_size(rect.center(), vec2(w, play)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    ui.spacing_mut().item_spacing.x = gap;
    let ui = &mut ui;
    let cfg = &pv.config;
    let has = pv.current.is_some();
    let o = Btn { d: small, enabled: has, ..Btn::default() };
    let tip = if cfg.shuffle { "Désactiver l'aléatoire" } else { "Aléatoire" };
    if kit::icon_btn(ui, icon::SHUFFLE, tip, Btn { active: cfg.shuffle, ..o }).clicked() {
        actions.push(Action::Player(Command::SetShuffle(!cfg.shuffle)));
    }
    let solid = Btn { filled: true, ..o };
    if kit::icon_btn(ui, icon::SKIP_BACK, "Précédent (Ctrl+←)", solid).clicked() {
        actions.push(Action::Player(Command::Prev));
    }
    let (ic, tip) = if pv.error.is_some() {
        (icon::ARROW_CLOCKWISE, "Réessayer")
    } else if pv.loading {
        (icon::DOTS_THREE, "Chargement…")
    } else if pv.playing {
        (icon::PAUSE, "Pause (Espace)")
    } else {
        (icon::PLAY, "Lecture (Espace)")
    };
    if kit::play_btn(ui, ic, Color32::WHITE, play, has, tip).clicked() {
        actions.push(Action::Player(Command::Toggle));
    }
    if kit::icon_btn(ui, icon::SKIP_FORWARD, "Suivant (Ctrl+→)", solid).clicked() {
        actions.push(Action::Player(Command::Next));
    }
    let (ic, tip) = match cfg.repeat {
        Repeat::Off => (icon::REPEAT, "Répéter : non"),
        Repeat::All => (icon::REPEAT, "Répéter : toute la file"),
        Repeat::One => (icon::REPEAT_ONCE, "Répéter : ce titre"),
    };
    if kit::icon_btn(ui, ic, tip, Btn { active: cfg.repeat != Repeat::Off, ..o }).clicked() {
        actions.push(Action::Player(Command::CycleRepeat));
    }
}

/// Temps écoulé, curseur, durée, sur une ligne.
pub fn progress(ui: &mut Ui, rect: Rect, pv: &PlayerView, fill: Color32, actions: &mut Vec<Action>) {
    let total = pv.duration.filter(|_| pv.current.is_some()).unwrap_or_default().as_secs_f32();
    let now = pv.position.as_secs_f32().min(total);
    let time_w = if total >= 3600.0 { 54.0 } else { 38.0 };
    let bar = rect.shrink2(vec2(time_w, 1.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar));
    let value = if total > 0.0 { now / total } else { 0.0 };
    let out = widgets::slider(&mut child, "Position dans le titre", value, bar.width(), fill, total > 0.0);
    if let Some(f) = out.committed {
        actions.push(Action::Player(Command::Seek(Duration::from_secs_f32(f * total))));
    }
    if total <= 0.0 {
        return;
    }
    let shown = out.dragging.map_or(now, |f| f * total);
    let font = FontId::proportional(size::CAPTION);
    let y = rect.center().y;
    let text = |x, a, s: f32| {
        ui.painter().text(pos2(x, y), a, format_duration(s as u64), font.clone(), theme::MUTED);
    };
    text(bar.left() - 2.0, Align2::RIGHT_CENTER, shown);
    text(bar.right() + 2.0, Align2::LEFT_CENTER, total);
}

/// Haut-parleur (clic : couper le son ; molette : régler) et curseur. Sans la
/// place pour le curseur, le haut-parleur l'ouvre dans une bulle.
pub fn volume(ui: &mut Ui, pv: &PlayerView, wide: bool, actions: &mut Vec<Action>) {
    let v = pv.config.volume;
    let set = |x: f32| Action::Player(Command::SetVolume(x));
    let ic = match v {
        0.0 => icon::SPEAKER_X,
        v if v < 0.5 => icon::SPEAKER_LOW,
        _ => icon::SPEAKER_HIGH,
    };
    let mute = if v == 0.0 { "Rétablir le son (M)" } else { "Couper le son (M)" };
    let mut zone = Rect::NOTHING;
    if wide {
        let before = ui.cursor();
        let s = widgets::slider(ui, "Volume", v, 92.0, theme::TEXT, true);
        actions.extend(s.dragging.or(s.committed).map(set));
        let b = kit::icon_btn(ui, ic, mute, Btn::default());
        if b.clicked() {
            actions.push(Action::ToggleMute);
        }
        zone = b.rect.union(Rect::from_min_max(b.rect.min, pos2(before.right(), b.rect.bottom())));
    } else {
        let b = kit::icon_btn(ui, ic, &format!("Volume : {:.0} %", v * 100.0), Btn::default());
        zone = zone.union(b.rect);
        egui::Popup::menu(&b)
            .align(egui::RectAlign::TOP)
            .gap(12.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.horizontal(|ui| {
                    if kit::icon_btn(ui, ic, mute, Btn::default()).clicked() {
                        actions.push(Action::ToggleMute);
                    }
                    let s = widgets::slider(ui, "Volume", v, 140.0, theme::TEXT, true);
                    actions.extend(s.dragging.or(s.committed).map(set));
                });
            });
    }
    if ui.rect_contains_pointer(zone) {
        let wheel = ui.input(|i| {
            let up = |e: &egui::Event| match e {
                egui::Event::MouseWheel { delta, .. } => delta.y,
                _ => 0.0,
            };
            i.events.iter().map(up).sum::<f32>()
        });
        if wheel != 0.0 {
            actions.push(set(super::step_volume(v, super::VOLUME_STEP * wheel.signum())));
        }
    }
}

/// « ⋯ » : ce qui sert moins souvent (radio, minuterie, page de l'artiste…).
pub fn more(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let on = pv.sleep.is_some();
    let tip = match &pv.sleep {
        Some(s) => sleep_tip(s),
        None => "Plus d'options".into(),
    };
    let b = kit::icon_btn(ui, icon::DOTS_THREE, &tip, Btn { active: on, ..Btn::default() });
    egui::Popup::menu(&b)
        .align(egui::RectAlign::TOP_END)
        .gap(14.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(theme::FLOATING)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .corner_radius(theme::RADIUS_XL)
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|ui| {
            ui.set_width(264.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            menu(app, ui, pv, actions);
        });
}

fn menu(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let mut radio = pv.config.radio;
    if toggle_row(ui, icon::RADIO, if pv.radio_loading { "Radio (recherche…)" } else { "Radio" }, &mut radio)
    {
        actions.push(Action::Player(Command::SetRadio(radio)));
    }
    sleep_rows(ui, pv, actions);
    let Some(track) = &pv.current else { return };
    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(line.x_range().shrink(8.0), line.center().y, egui::Stroke::new(1.0, theme::BORDER));
    if track.artist_id.is_some()
        && row(ui, icon::MICROPHONE_STAGE, false, "Aller à l'artiste", true, |_| {}).clicked()
    {
        actions.push(Action::OpenArtistOf(track.clone()));
        ui.close();
    }
    if track.album_id.is_some()
        && row(ui, icon::VINYL_RECORD, false, "Aller à l'album", true, |_| {}).clicked()
    {
        actions.push(Action::OpenAlbumOf(track.clone()));
        ui.close();
    }
    add_to_playlist(ui, &app.library, track, actions);
}

/// « Ajouter à une playlist » : déplie la liste sur place, comme la minuterie.
fn add_to_playlist(ui: &mut Ui, library: &[PlaylistInfo], track: &Track, actions: &mut Vec<Action>) {
    let id = ui.scope_id().with("add_open");
    let mut open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let caret = if open { icon::CARET_UP } else { icon::CARET_DOWN };
    let r = row(ui, icon::PLAYLIST, false, "Ajouter à une playlist", true, |ui| {
        ui.label(theme::ic(caret, 14.0).color(theme::MUTED));
    });
    if r.clicked() {
        open = !open;
    }
    if open {
        if row(ui, icon::PLUS, false, "Nouvelle playlist…", true, |_| {}).clicked() {
            actions.push(Action::EditPlaylist(crate::app::Edit::Create(Some(track.clone()))));
            open = false;
            ui.close();
        }
        egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
            for p in kit::editable(library) {
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                kit::named(&r, &p.title);
                let t = kit::hover_t(ui, &r);
                let fill = kit::mix(Color32::TRANSPARENT, theme::BORDER.gamma_multiply(0.6), t);
                ui.painter().rect_filled(rect, theme::RADIUS_S, fill);
                kit::focus_ring(ui, &r, rect.shrink(2.0), theme::RADIUS_S);
                let g = kit::line(
                    ui.painter(),
                    &p.title,
                    size::BODY,
                    weight::REGULAR,
                    theme::TEXT,
                    rect.width() - 56.0,
                );
                ui.painter().galley(
                    pos2(rect.left() + 44.0, rect.center().y - g.size().y / 2.0),
                    g,
                    theme::TEXT,
                );
                if r.clicked() {
                    actions.push(Action::AddToPlaylist { playlist: p.clone(), track: track.clone() });
                    open = false;
                    ui.close();
                }
            }
        });
    }
    ui.data_mut(|d| d.insert_temp(id, open));
}

// ---------------------------------------------------------------------------
// Lignes du menu « ⋯ »

/// Texte court de la minuterie : temps restant, ou « Fin du titre ».
pub fn sleep_label(sleep: &SleepStatus) -> String {
    match sleep.remaining {
        Some(d) if !sleep.end_of_track => format_remaining(d),
        _ => "Fin du titre".to_owned(),
    }
}

/// Bulle d'aide de l'indicateur de minuterie.
pub fn sleep_tip(sleep: &SleepStatus) -> String {
    match (sleep.end_of_track, sleep.remaining) {
        _ if sleep.fading => "Minuterie de sommeil : fondu avant la pause".to_owned(),
        (true, Some(d)) => {
            format!("Minuterie de sommeil : pause à la fin du titre ({})", format_remaining(d))
        }
        (true, None) => "Minuterie de sommeil : pause à la fin du titre".to_owned(),
        (false, d) => {
            format!("Minuterie de sommeil : pause dans {}", format_remaining(d.unwrap_or_default()))
        }
    }
}

/// Ligne « Minuterie de sommeil » : un clic déplie les durées proposées.
fn sleep_rows(ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let open_id = ui.scope_id().with("sleep_choices_open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id).unwrap_or(false));
    // État court (la ligne est étroite) : temps restant, y compris celui du
    // titre en cours pour « Fin du titre » ; le détail est dans la bulle.
    let state = match &pv.sleep {
        None => "Non".to_owned(),
        Some(s) => s.remaining.map_or_else(|| sleep_label(s), format_remaining),
    };
    let color = if pv.sleep.is_some() { theme::ACCENT } else { theme::MUTED };
    let mut resp = row(ui, icon::MOON, pv.sleep.is_some(), "Minuterie de sommeil", true, |ui| {
        ui.label(theme::text(&state, size::BODY, weight::REGULAR).color(color));
    });
    if let Some(sleep) = &pv.sleep {
        resp = resp.on_hover_text(sleep_tip(sleep));
    }
    if resp.clicked() {
        open = !open;
    }
    if open {
        let mut choice = None;
        ui.horizontal_wrapped(|ui| {
            ui.add_space(8.0);
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for minutes in PRESETS_MIN {
                if widgets::chip(ui, &format!("{minutes} min"), false).clicked() {
                    choice = Some(Some(SleepMode::After(Duration::from_secs(minutes * 60))));
                }
            }
            let eot = pv.sleep.is_some_and(|s| s.end_of_track);
            if widgets::chip(ui, "Fin du titre", eot).clicked() {
                choice = Some(Some(SleepMode::EndOfTrack));
            }
            if pv.sleep.is_some() && widgets::chip(ui, "Désactiver", false).clicked() {
                choice = Some(None);
            }
        });
        ui.add_space(6.0);
        if let Some(mode) = choice {
            actions.push(Action::Player(Command::SetSleepTimer(mode)));
            open = false;
        }
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
}

/// Ligne du menu : icône, libellé, puis `right` aligné à droite.
/// `clickable` : fond au survol et clic sur toute la ligne.
fn row(
    ui: &mut Ui,
    ic: &str,
    active: bool,
    label: &str,
    clickable: bool,
    right: impl FnOnce(&mut Ui),
) -> Response {
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), sense);
    if clickable {
        kit::named(&response, label);
    }
    let t = if clickable { widgets::hover_t(ui, &response) } else { 0.0 };
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(theme::RADIUS_M),
        widgets::mix(Color32::TRANSPARENT, theme::BORDER.gamma_multiply(0.6), t),
    );
    painter.text(
        pos2(rect.left() + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        ic,
        FontId::new(size::ICON, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        if active { theme::ACCENT } else { theme::ICON },
    );
    let text_x = rect.left() + 12.0 + size::ICON + 12.0;
    if !label.is_empty() {
        let g = widgets::line(painter, label, size::BODY, weight::MEDIUM, theme::TEXT, 150.0);
        painter.galley(pos2(text_x, rect.center().y - g.size().y / 2.0), g, theme::TEXT);
    }
    let right_rect = Rect::from_min_max(
        pos2(if label.is_empty() { text_x } else { rect.right() - 120.0 }, rect.top()),
        pos2(rect.right() - 12.0, rect.bottom()),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new().max_rect(right_rect).layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut child);
    kit::focus_ring(ui, &response, rect.shrink(2.0), theme::RADIUS_M);
    response
}

/// Ligne avec interrupteur ; renvoie `true` si la valeur a changé.
fn toggle_row(ui: &mut Ui, ic: &str, label: &str, value: &mut bool) -> bool {
    let before = *value;
    let mut toggled = false;
    let resp = row(ui, ic, *value, label, true, |ui| {
        toggled = widgets::toggle(ui, value).clicked();
    });
    if resp.clicked() && !toggled {
        *value = !*value;
    }
    kit::named_choice(&resp, egui::Role::Switch, label, *value);
    *value != before
}
