//! Barre latérale : les pages, puis les playlists de la bibliothèque. Les
//! réglages sont à côté du logo. Dans une petite fenêtre, elle se réduit à
//! une colonne d'icônes et de pochettes ; ailleurs, une flèche la replie ou
//! la déplie.

use super::kit::{self, Btn};
use super::theme::{self, icon, size, weight};
use super::{rounded_cover, widgets};
use crate::app::{Action, App, View};
use crate::player::Command;
use crate::update::UpdateStatus;
use egui::{Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};

pub const W: f32 = 248.0;
pub const COMPACT_W: f32 = 68.0;

const NAV: [(View, &str, &str); 5] = [
    (View::Home, icon::HOUSE, "Accueil"),
    (View::Search, icon::MAGNIFYING_GLASS, "Rechercher"),
    (View::Library, icon::BOOKS, "Bibliothèque"),
    (View::Artists, icon::MICROPHONE_STAGE, "Artistes"),
    (View::Liked, icon::HEART, "Titres aimés"),
];

/// `toggle` : état replié de la flèche, `None` quand la fenêtre est trop
/// étroite pour déplier la barre.
pub fn draw(
    app: &App,
    ui: &mut Ui,
    rect: Rect,
    compact: bool,
    toggle: Option<bool>,
    actions: &mut Vec<Action>,
) {
    let nav_h =
        if compact { 12.0 + NAV.len() as f32 * 42.0 + 10.0 } else { 58.0 + NAV.len() as f32 * 40.0 + 8.0 };
    let top = rect.with_max_y(rect.top() + nav_h);
    let mut lists = rect.with_min_y(top.bottom() + theme::GAP);
    if !compact && app.updates.available.is_some() {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(lists));
        update(app, &mut child, actions);
        lists.set_top(child.min_rect().bottom() + theme::GAP);
    }
    if compact && no_playlists(app) {
        // Rien à mettre dans la carte du bas : une seule carte, réglages en bas.
        ui.painter().rect_filled(rect, theme::RADIUS_XL, theme::PANEL);
    } else {
        for r in [top, lists] {
            ui.painter().rect_filled(r, theme::RADIUS_XL, theme::PANEL);
        }
    }

    let mut y = top.top() + 12.0;
    if !compact {
        logo(ui, pos2(top.left() + 18.0, top.top() + 13.0));
        let gear = Rect::from_center_size(pos2(top.right() - 28.0, top.top() + 29.0), Vec2::splat(36.0));
        settings(app, ui, gear, actions);
        y = top.top() + 58.0;
    }
    for (view, ic, label) in NAV {
        let h = if compact { 42.0 } else { 40.0 };
        let r = Rect::from_min_size(pos2(rect.left() + 8.0, y), vec2(rect.width() - 16.0, h - 2.0));
        if nav(ui, r, ic, label, app.view == view, compact).clicked() {
            actions.push(Action::Navigate(view));
        }
        y += h;
    }

    playlists(app, ui, lists, compact, toggle, actions);
}

/// Flèche qui replie (gauche) ou déplie (droite) la barre latérale.
fn collapse_btn(ui: &Ui, center: egui::Pos2, collapsed: bool, actions: &mut Vec<Action>) {
    let rect = Rect::from_center_size(center, Vec2::splat(28.0));
    let r = ui.interact(rect, egui::Id::unique("sidebar_toggle"), Sense::click());
    let (ic, tip) = if collapsed {
        (icon::CARET_RIGHT, "Déplier la barre latérale")
    } else {
        (icon::CARET_LEFT, "Replier la barre latérale")
    };
    let o = Btn { d: 28.0, ..Btn::default() };
    if kit::icon_btn_at(ui, rect, r, ic, tip, o).clicked() {
        actions.push(Action::Player(Command::SetSidebarCollapsed(!collapsed)));
    }
}

fn logo(ui: &Ui, min: egui::Pos2) {
    let p = ui.painter();
    let tile = Rect::from_min_size(min, Vec2::splat(32.0));
    p.rect_filled(tile, theme::RADIUS_M, theme::ACCENT);
    kit::glyph(p, tile.center(), icon::MUSIC_NOTES, 18.0, theme::ON_ACCENT, false);
    let g = kit::line(p, "My Music", size::SUBTITLE, weight::EXTRABOLD, theme::TEXT, 140.0);
    p.galley(pos2(tile.right() + 12.0, tile.center().y - g.size().y / 2.0), g, theme::TEXT);
}

fn settings(app: &App, ui: &Ui, rect: Rect, actions: &mut Vec<Action>) {
    let r = ui.interact(rect, egui::Id::unique("settings"), Sense::click());
    let o = Btn { active: app.view == View::Settings, ..Btn::default() };
    if kit::icon_btn_at(ui, rect, r, icon::GEAR_SIX, "Réglages", o).clicked() {
        actions.push(Action::Navigate(View::Settings));
    }
}

/// La loupe pleine est illisible : elle reste au trait.
fn view_fill(ic: &str) -> bool {
    ic != icon::MAGNIFYING_GLASS
}

fn nav(ui: &Ui, rect: Rect, ic: &str, label: &str, on: bool, compact: bool) -> egui::Response {
    let r = ui.interact(rect, ui.scope_id().with(("nav", label)), Sense::click());
    kit::named(&r, label);
    let t = kit::hover_t(ui, &r);
    let p = ui.painter();
    let fill = if on { theme::SELECTED } else { kit::mix(Color32::TRANSPARENT, theme::HOVER, t) };
    p.rect_filled(rect, theme::RADIUS_M, fill);
    let color = if on { theme::TEXT } else { kit::mix(theme::MUTED, theme::TEXT, t) };
    let x = if compact { rect.center().x } else { rect.left() + 22.0 };
    let ink = if on { theme::ACCENT } else { color };
    kit::glyph(p, pos2(x, rect.center().y), ic, size::ICON, ink, on && view_fill(ic));
    kit::focus_ring(ui, &r, rect.shrink(1.0), theme::RADIUS_M);
    if compact {
        return r.on_hover_text(label);
    }
    let g = kit::line(p, label, size::BODY_L, weight::MEDIUM, color, rect.width() - 50.0);
    p.galley(pos2(rect.left() + 44.0, rect.center().y - g.size().y / 2.0), g, color);
    r
}

fn no_playlists(app: &App) -> bool {
    app.library.is_empty() && !app.library_loading
}

fn playlists(
    app: &App,
    ui: &mut Ui,
    rect: Rect,
    compact: bool,
    toggle: Option<bool>,
    actions: &mut Vec<Action>,
) {
    let mut inner = rect.shrink2(vec2(8.0, 10.0));
    if compact {
        if let Some(collapsed) = toggle {
            collapse_btn(ui, pos2(inner.center().x, inner.top() + 14.0), collapsed, actions);
            inner.set_top(inner.top() + 34.0);
        }
        // Pas de place à côté du logo : les réglages vont tout en bas.
        let gear = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 26.0), Vec2::splat(36.0));
        settings(app, ui, gear, actions);
        inner.set_bottom(gear.top() - 6.0);
        if app.updates.available.is_some() {
            let spot = gear.translate(vec2(0.0, -40.0));
            let r = ui.interact(spot, egui::Id::unique("update"), Sense::click());
            let o = Btn { active: true, ..Btn::default() };
            let r = kit::icon_btn_at(ui, spot, r, icon::ARROW_CIRCLE_UP, "Nouvelle version disponible", o);
            egui::Popup::menu(&r)
                .align(egui::RectAlign::RIGHT_END)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_width(W);
                    update(app, ui, actions);
                });
            inner.set_bottom(spot.top() - 6.0);
        }
        if no_playlists(app) {
            return;
        }
    } else {
        let g =
            kit::line(ui.painter(), "Playlists", size::SMALL, weight::SEMIBOLD, theme::MUTED, inner.width());
        ui.painter().galley(inner.min + vec2(10.0, 4.0), g, theme::MUTED);
        if let Some(collapsed) = toggle {
            collapse_btn(ui, pos2(inner.right() - 14.0, inner.top() + 11.0), collapsed, actions);
        }
        inner.set_top(inner.top() + 30.0);
    }
    let h = if compact { 48.0 } else { 50.0 };
    let mut ui = super::child(ui, inner);
    egui::ScrollArea::vertical().id_salt("playlists").auto_shrink([false, false]).show(&mut ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if app.library.is_empty() && app.library_loading {
            for _ in 0..6 {
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
                let c = Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 19.0), Vec2::splat(38.0));
                ui.painter().rect_filled(c, theme::RADIUS_S, theme::HOVER);
                if !compact {
                    let b = Rect::from_min_size(c.right_center() + vec2(12.0, -5.0), vec2(110.0, 10.0));
                    ui.painter().rect_filled(b, 5, theme::HOVER);
                }
            }
        } else if app.library.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                let text = theme::text("Aucune playlist.", size::SMALL, weight::REGULAR);
                ui.label(text.color(theme::MUTED));
            });
        }
        for p in &app.library {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
            kit::named(&resp, &p.title);
            if !ui.is_rect_visible(r) {
                continue;
            }
            let on = app.view == View::Playlist(p.id.clone());
            let t = kit::hover_t(ui, &resp);
            let fill = if on { theme::SELECTED } else { kit::mix(Color32::TRANSPARENT, theme::HOVER, t) };
            ui.painter().rect_filled(r.shrink2(vec2(0.0, 1.0)), theme::RADIUS_M, fill);
            let c = Rect::from_min_size(pos2(r.left() + 6.0, r.center().y - 19.0), Vec2::splat(38.0));
            let mut cover = ui.new_child(egui::UiBuilder::new().max_rect(c));
            rounded_cover(&mut cover, p.thumbnail.as_deref(), 38.0, f32::from(theme::RADIUS_S));
            kit::focus_ring(ui, &resp, r.shrink(2.0), theme::RADIUS_M);
            if compact {
                resp.clone().on_hover_text(&p.title);
            } else {
                let x = c.right() + 10.0;
                let w = r.right() - 8.0 - x;
                let color = if on { theme::ACCENT } else { theme::TEXT };
                let painter = ui.painter();
                let title = widgets::line(painter, &p.title, size::BODY, weight::MEDIUM, color, w);
                let cut = title.elided;
                let sub = p.subtitle.rsplit(" • ").next().unwrap_or_default();
                let sub = widgets::line(painter, sub, size::CAPTION, weight::REGULAR, theme::MUTED, w);
                let y = r.center().y - (title.size().y + sub.size().y) / 2.0;
                let th = title.size().y;
                painter.galley(pos2(x, y), title, color);
                painter.galley(pos2(x, y + th), sub, theme::MUTED);
                if cut {
                    resp.clone().on_hover_text(&p.title);
                }
            }
            if resp.clicked() {
                actions.push(Action::OpenPlaylist(p.clone()));
            }
        }
    });
}

fn update(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let Some(update) = &app.updates.available else { return };
    update_banner(ui, &update.version, &update.url, update.install.is_some(), &app.updates.status, actions);
}

/// Bandeau « nouvelle version » : mise à jour sur place quand le format le
/// permet, lien vers la page de la release dans tous les cas, ou masquer.
fn update_banner(
    ui: &mut Ui,
    version: &str,
    url: &str,
    installable: bool,
    status: &UpdateStatus,
    actions: &mut Vec<Action>,
) {
    egui::Frame::new()
        .fill(theme::SELECTED)
        .stroke(egui::Stroke::new(1.0, theme::ACCENT))
        .corner_radius(theme::RADIUS_L)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.label(theme::ic(icon::ARROW_CIRCLE_UP, size::ICON).color(theme::ACCENT));
                // La croix d'abord, collée à droite ; le titre prend la place
                // restante et se tronque plutôt que d'élargir le bandeau.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(theme::ic(icon::X, size::BODY))
                        .on_hover_text("Masquer jusqu'au prochain lancement")
                        .clicked()
                    {
                        actions.push(Action::DismissUpdate);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // Tronqué, le titre complet s'affiche au survol.
                        let title = theme::text(
                            format!("Version {version} disponible"),
                            size::BODY,
                            weight::SEMIBOLD,
                        );
                        ui.add(egui::Label::new(title).truncate());
                    });
                });
            });
            let width = Some(ui.available_width());
            let mut link_kind = widgets::Kind::Primary;
            match status {
                UpdateStatus::Idle if installable => {
                    let install = widgets::button_sized(
                        ui,
                        widgets::Kind::Primary,
                        Some(icon::DOWNLOAD_SIMPLE),
                        "Mettre à jour",
                        true,
                        width,
                    );
                    if install
                        .on_hover_text(
                            "Télécharge la nouvelle version, la vérifie, l'installe et relance l'app",
                        )
                        .clicked()
                    {
                        actions.push(Action::InstallUpdate);
                    }
                    link_kind = widgets::Kind::Ghost;
                }
                UpdateStatus::Idle => {}
                UpdateStatus::Downloading(progress) => {
                    let fraction = progress.fraction();
                    let label = match fraction {
                        Some(f) => format!("Téléchargement… {} %", (f * 100.0).round() as u32),
                        None => "Téléchargement…".into(),
                    };
                    ui.label(theme::text(label, size::CAPTION, weight::REGULAR).color(theme::MUTED));
                    progress_bar(ui, fraction.unwrap_or(0.0));
                    if widgets::button_sized(ui, widgets::Kind::Outline, None, "Annuler", true, width)
                        .clicked()
                    {
                        actions.push(Action::CancelUpdate);
                    }
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                    return;
                }
                UpdateStatus::Restarting => {
                    ui.label(
                        theme::text("Installation… l'app va redémarrer", size::CAPTION, weight::REGULAR)
                            .color(theme::MUTED),
                    );
                    return;
                }
                UpdateStatus::Failed(error) => {
                    ui.label(
                        theme::text(
                            format!("Mise à jour impossible : {error}"),
                            size::CAPTION,
                            weight::REGULAR,
                        )
                        .color(theme::DANGER),
                    );
                }
            }
            let open = widgets::button_sized(ui, link_kind, None, "Voir la nouvelle version", true, width);
            if open.on_hover_text(url).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
            }
        });
}

/// Barre de progression fine, aux couleurs du lecteur.
fn progress_bar(ui: &mut Ui, fraction: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(2), theme::TRACK);
    let mut done = rect;
    done.set_right(egui::lerp(rect.left()..=rect.right(), fraction.clamp(0.0, 1.0)));
    ui.painter().rect_filled(done, CornerRadius::same(2), theme::ACCENT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le bandeau de mise à jour tient dans la barre latérale, quel que soit
    /// son état (bouton d'installation compris).
    #[test]
    fn update_banner_fits_the_sidebar() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let inner = W;
        let progress = std::sync::Arc::new(crate::update::Progress::default());
        let cases = [
            ("installable", true, UpdateStatus::Idle),
            ("lien seul", false, UpdateStatus::Idle),
            ("téléchargement", true, UpdateStatus::Downloading(progress)),
            ("redémarrage", true, UpdateStatus::Restarting),
            ("échec", true, UpdateStatus::Failed("somme de contrôle invalide pour l'archive".into())),
        ];
        for (name, installable, status) in cases {
            // Deux passes : la première charge les polices.
            for _ in 0..2 {
                let mut used = 0.0;
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    let rect = egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(inner, 600.0));
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                    let mut actions = Vec::new();
                    update_banner(
                        &mut child,
                        "10.12.100",
                        "https://exemple.test",
                        installable,
                        &status,
                        &mut actions,
                    );
                    used = child.min_rect().width();
                });
                out.textures_delta.clear();
                assert!(used <= inner + 0.5, "bandeau trop large ({name}) : {used} > {inner}");
            }
        }
    }
}
