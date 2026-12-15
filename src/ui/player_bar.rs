//! Lecteur flottant : une pilule posée en bas de la zone centrale.
//! Pochette, titre, progression, ⏮ ⏯ ⏭, ♥ et un menu « ⋯ » qui regroupe
//! aléatoire, répéter, radio, volume, file d'attente et playlists.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, widgets};
use crate::api::format_duration;
use crate::app::{Action, App, View};
use crate::player::Command;
use crate::player::queue::Repeat;
use crate::player::sleep::{PRESETS_MIN, SleepMode, SleepStatus, format_remaining};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Ui, pos2, vec2};
use std::time::Duration;

/// Hauteur de la pilule (marges comprises).
const HEIGHT: f32 = 70.0;
/// Écart entre la pilule et le bas de la zone centrale.
const BOTTOM: f32 = 20.0;

/// Ombre portée de la pilule et de son menu.
fn shadow() -> egui::Shadow {
    egui::Shadow { offset: [0, 14], blur: 36, spread: 0, color: Color32::from_black_alpha(140) }
}

/// Haut de la pilule dans `content` : ce qui flotte au-dessus (notifications,
/// barre d'enregistrement) se pose plus haut.
pub fn top(content: Rect) -> f32 {
    content.bottom() - BOTTOM - HEIGHT
}

/// Dessine la pilule centrée en bas de `content` (la zone centrale).
pub fn draw(app: &App, ctx: &egui::Context, content: Rect, pv: &PlayerView, actions: &mut Vec<Action>) {
    let width = (content.width() - 40.0).min(760.0);
    let pos = pos2(content.center().x - width / 2.0, top(content));
    egui::Area::new(egui::Id::unique("player_pill")).fixed_pos(pos).show(ctx, |ui| {
        // Clic sur la pilule (hors boutons et curseur, ajoutés après et donc
        // prioritaires) : ouvre « En lecture ».
        if pv.current.is_some() {
            let whole = Rect::from_min_size(pos, vec2(width, HEIGHT - 2.0));
            let open = ui
                .interact(whole, ui.scope_id().with("open_now_playing"), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if open.clicked() {
                actions.push(Action::Navigate(View::NowPlaying));
            }
        }
        egui::Frame::new()
            .fill(theme::FLOATING)
            .stroke(egui::Stroke::new(1.0, theme::BORDER))
            .corner_radius(theme::RADIUS_PILL)
            .shadow(shadow())
            .inner_margin(egui::Margin { left: 8, right: 10, top: 8, bottom: 8 })
            .show(ui, |ui| {
                ui.set_width(width - 20.0);
                ui.set_height(HEIGHT - 18.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.horizontal_centered(|ui| pill(app, ui, pv, actions));
            });
    });
}

fn pill(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let thumb = pv.current.as_ref().and_then(|t| t.thumbnail.as_deref());
    super::rounded_cover(ui, thumb, 52.0, f32::from(theme::RADIUS_L));

    // Boutons à droite : 4 de 44 px + lecture.
    let buttons_w = 5.0 * 44.0 + 5.0 * ui.spacing().item_spacing.x;
    let info_w = (ui.available_width() - buttons_w).max(80.0);
    ui.add_space(4.0);
    info(ui, pv, info_w - 4.0, actions);

    if widgets::icon_button(ui, icon::SKIP_BACK, false, true, "Précédent (Ctrl+←)").clicked() {
        actions.push(Action::Player(Command::Prev));
    }
    let main = if pv.loading {
        icon::CIRCLE_NOTCH
    } else if pv.playing {
        icon::PAUSE
    } else {
        icon::PLAY
    };
    if widgets::round_button(ui, main, Color32::WHITE, theme::ON_ACCENT, 44.0, "Lecture / Pause (Espace)")
        .clicked()
    {
        actions.push(Action::Player(Command::Toggle));
    }
    if widgets::icon_button(ui, icon::SKIP_FORWARD, false, true, "Suivant (Ctrl+→)").clicked() {
        actions.push(Action::Player(Command::Next));
    }
    match &pv.current {
        Some(track) => {
            let liked = app.liked.ids.contains(&track.video_id);
            let tip = if liked { "Retirer des titres aimés" } else { "J'aime" };
            if widgets::icon_button(ui, icon::HEART, liked, liked, tip).clicked() {
                actions.push(Action::SetLiked(track.clone(), !liked));
            }
        }
        None => {
            ui.add_space(44.0);
        }
    }
    more_menu(app, ui, pv, actions);
}

/// Titre, artiste, temps et barre de progression.
fn info(ui: &mut Ui, pv: &PlayerView, width: f32, actions: &mut Vec<Action>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
    let total = pv.duration.unwrap_or_default().as_secs_f32();
    let current = pv.position.as_secs_f32().min(total.max(0.0));
    let fraction = if total > 0.0 { current / total } else { 0.0 };

    // Barre de progression en bas ; le rail du curseur est 6 px plus court
    // de chaque côté que sa zone : on l'élargit pour l'aligner sur le texte.
    let bar = Rect::from_min_max(
        pos2(rect.left() - 6.0, rect.bottom() - 16.0),
        pos2(rect.right() + 6.0, rect.bottom()),
    );
    let enabled = total > 0.0 && pv.current.is_some();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(bar));
    let out = widgets::slider(&mut child, fraction, bar.width(), theme::ACCENT, enabled);
    if let Some(f) = out.committed {
        actions.push(Action::Player(Command::Seek(Duration::from_secs_f32(f * total))));
    }
    // Pendant le glisser, le temps affiché suit le curseur, pas la lecture.
    let shown = out.dragging.map_or(current, |f| f * total);

    let painter = ui.painter();
    let baseline_y = rect.top() + 12.0;
    let time = if pv.current.is_some() && total > 0.0 {
        format!("{} / {}", format_duration(shown as u64), format_duration(total as u64))
    } else {
        String::new()
    };
    let time = widgets::line(painter, &time, size::CAPTION, weight::REGULAR, theme::MUTED, width);
    let mut time_w = time.size().x;
    painter.galley(pos2(rect.right() - time_w, baseline_y - time.size().y / 2.0), time, theme::MUTED);

    // Minuterie de sommeil : lune et temps restant, à gauche du temps.
    let mut sleep_rect = None;
    if let Some(sleep) = &pv.sleep {
        let g = widgets::line(
            painter,
            &sleep_label(sleep),
            size::CAPTION,
            weight::SEMIBOLD,
            theme::ACCENT,
            120.0,
        );
        let gap = if time_w > 0.0 { 12.0 } else { 0.0 };
        let x = rect.right() - time_w - gap - g.size().x;
        let text_rect = Rect::from_min_size(pos2(x, baseline_y - g.size().y / 2.0), g.size());
        painter.galley(text_rect.min, g, theme::ACCENT);
        let moon = painter.text(
            pos2(x - 4.0, baseline_y),
            Align2::RIGHT_CENTER,
            icon::MOON,
            FontId::new(size::SMALL, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
            theme::ACCENT,
        );
        time_w = rect.right() - moon.left();
        sleep_rect = Some(moon.union(text_rect));
    }

    let text_w = (width - time_w - 12.0).max(0.0);
    let (title, sub, sub_color) = match (&pv.current, &pv.error) {
        (_, Some(err)) => (
            pv.current.as_ref().map_or("Erreur de lecture", |t| t.title.as_str()),
            err.as_str(),
            theme::DANGER,
        ),
        (Some(t), None) => (t.title.as_str(), t.artist.as_str(), theme::MUTED),
        (None, None) => ("Rien en lecture", "", theme::MUTED),
    };
    let title = widgets::line(painter, title, size::BODY_L, weight::SEMIBOLD, theme::TEXT, text_w * 0.65);
    let title_w = title.size().x;
    painter.galley(pos2(rect.left(), baseline_y - title.size().y / 2.0), title, theme::TEXT);
    let sub_x = rect.left() + title_w + 8.0;
    let sub_g =
        widgets::line(painter, sub, size::SMALL, weight::REGULAR, sub_color, rect.left() + text_w - sub_x);
    painter.galley(pos2(sub_x, baseline_y - sub_g.size().y / 2.0), sub_g, sub_color);

    if let Some(err) = &pv.error {
        ui.interact(rect.with_max_y(bar.top()), ui.scope_id().with("player_error"), Sense::hover())
            .on_hover_text(err);
    }
    if let (Some(r), Some(sleep)) = (sleep_rect, &pv.sleep) {
        ui.interact(r, ui.scope_id().with("sleep_timer"), Sense::hover()).on_hover_text(sleep_tip(sleep));
    }
}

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

/// Bouton « ⋯ » et son menu de réglages de lecture.
fn more_menu(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let more = widgets::icon_button(ui, icon::DOTS_THREE, false, false, "Plus d'options");
    // Fond plus clair tant que le menu est ouvert.
    if egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&more)) {
        ui.painter().circle_filled(more.rect.center(), 22.0, theme::BORDER);
        ui.painter().text(
            more.rect.center(),
            Align2::CENTER_CENTER,
            icon::DOTS_THREE,
            FontId::new(size::ICON, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
            Color32::WHITE,
        );
    }
    egui::Popup::menu(&more)
        .align(egui::RectAlign::TOP_END)
        .gap(14.0)
        .width(280.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(theme::FLOATING)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .corner_radius(theme::RADIUS_XL)
                .shadow(shadow())
                .inner_margin(egui::Margin::same(8)),
        )
        .show(|ui| {
            ui.set_width(264.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            menu_content(app, ui, pv, actions);
        });
}

fn menu_content(app: &App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let cfg = &pv.config;

    let mut shuffle = cfg.shuffle;
    if toggle_row(ui, icon::SHUFFLE, "Aléatoire", &mut shuffle) {
        actions.push(Action::Player(Command::SetShuffle(shuffle)));
    }

    let (repeat_icon, repeat_label) = match cfg.repeat {
        Repeat::Off => (icon::REPEAT, "Non"),
        Repeat::All => (icon::REPEAT, "Toute la file"),
        Repeat::One => (icon::REPEAT_ONCE, "Ce titre"),
    };
    let repeat = row(ui, repeat_icon, cfg.repeat != Repeat::Off, "Répéter", true, |ui| {
        ui.label(theme::text(repeat_label, size::BODY, weight::REGULAR).color(theme::MUTED));
    });
    if repeat.clicked() {
        actions.push(Action::Player(Command::CycleRepeat));
    }

    let mut radio = cfg.radio;
    let radio_label = if pv.radio_loading { "Radio (recherche…)" } else { "Radio" };
    if toggle_row(ui, icon::RADIO, radio_label, &mut radio) {
        actions.push(Action::Player(Command::SetRadio(radio)));
    }

    // Volume : icône, curseur, pourcentage.
    let volume = cfg.volume;
    let speaker = if volume == 0.0 { icon::SPEAKER_X } else { icon::SPEAKER_HIGH };
    row(ui, speaker, false, "", false, |ui| {
        ui.label(
            theme::text(format!("{:.0}", volume * 100.0), size::CAPTION, weight::REGULAR).color(theme::MUTED),
        );
        let slider = widgets::slider(ui, volume, ui.available_width(), theme::TEXT, true);
        if let Some(v) = slider.dragging.or(slider.committed) {
            actions.push(Action::Player(Command::SetVolume(v)));
        }
    });

    sleep_rows(ui, pv, actions);

    let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(line.x_range().shrink(8.0), line.center().y, egui::Stroke::new(1.0, theme::BORDER));

    let count = app.queue_cache.1.len();
    let queue_label = match count {
        0 => "vide".to_owned(),
        1 => "1 titre".to_owned(),
        n => format!("{n} titres"),
    };
    let queue = row(ui, icon::QUEUE, false, "File d'attente", true, |ui| {
        ui.label(theme::text(queue_label, size::BODY, weight::REGULAR).color(theme::MUTED));
    });
    if queue.clicked() {
        actions.push(Action::Navigate(View::Queue));
        ui.close();
    }
    if let Some(track) = &pv.current {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            super::add_to_playlist_menu(ui, &app.library, track, actions);
        });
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
    *value != before
}
