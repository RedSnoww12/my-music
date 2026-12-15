//! Barre latérale : deux panneaux arrondis, la navigation en haut et les
//! playlists de la bibliothèque (avec miniatures) en dessous.

use super::theme::{self, icon, size, weight};
use super::widgets;
use crate::api::PlaylistInfo;
use crate::app::{Action, App, UpdateStatus, View};
use egui::{Align2, Color32, CornerRadius, FontId, Sense, Ui, Vec2, pos2, vec2};

pub fn draw(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    panel(egui::Margin { left: 10, right: 10, top: 18, bottom: 10 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 2.0;
        logo(ui);
        ui.add_space(14.0);

        let entries = [
            (View::Home, icon::HOUSE, "Accueil"),
            (View::Search, icon::MAGNIFYING_GLASS, "Rechercher"),
            (View::Library, icon::BOOKS, "Bibliothèque"),
            (View::Artists, icon::MICROPHONE_STAGE, "Artistes"),
            (View::Liked, icon::HEART, "Titres aimés"),
            (View::Queue, icon::QUEUE, "File d'attente"),
            (View::Settings, icon::GEAR_SIX, "Réglages"),
        ];
        for (view, ic, label) in entries {
            let selected = app.view == view;
            if widgets::nav_item(ui, Some(ic), label, selected).clicked() {
                actions.push(Action::Navigate(view));
            }
        }

        if let Some(update) = &app.update {
            ui.add_space(10.0);
            update_banner(
                ui,
                &update.version,
                &update.url,
                update.install.is_some(),
                &app.update_status,
                actions,
            );
        }
    });

    ui.add_space(theme::GAP);

    panel(egui::Margin { left: 10, right: 6, top: 16, bottom: 10 }).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(ui.available_height());
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(theme::text("TES PLAYLISTS", size::CAPTION, weight::SEMIBOLD).color(theme::MUTED));
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for p in &app.library {
                let selected = app.view == View::Playlist(p.id.clone());
                if playlist_item(ui, p, selected).clicked() {
                    actions.push(Action::OpenPlaylist(p.clone()));
                }
            }
        });
    });
}

fn panel(margin: egui::Margin) -> egui::Frame {
    egui::Frame::new().fill(theme::PANEL).corner_radius(theme::RADIUS_XL).inner_margin(margin)
}

/// Logo : note de musique sur un carré violet, puis le nom.
fn logo(ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        ui.painter().rect_filled(rect, theme::RADIUS_M, theme::ACCENT);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon::MUSIC_NOTES,
            FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
            theme::ON_ACCENT,
        );
        ui.add_space(4.0);
        ui.label(theme::text("My Music", size::SUBTITLE, weight::EXTRABOLD));
    });
}

/// Playlist de la barre latérale : miniature 42 px, nom et description.
fn playlist_item(ui: &mut Ui, p: &PlaylistInfo, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let t = widgets::hover_t(ui, &response);
    let fill = if selected { theme::SELECTED } else { widgets::mix(Color32::TRANSPARENT, theme::HOVER, t) };
    ui.painter().rect_filled(rect, CornerRadius::same(theme::RADIUS_M), fill);

    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(8.0, 6.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    super::rounded_cover(&mut child, p.thumbnail.as_deref(), 42.0, f32::from(theme::RADIUS_S));
    child.add_space(4.0);
    let x = child.cursor().left();
    let width = rect.right() - 8.0 - x;
    let painter = ui.painter();
    let title_color = if selected { theme::ACCENT } else { theme::TEXT };
    let title = widgets::line(painter, &p.title, size::BODY, weight::SEMIBOLD, title_color, width);
    let sub = (!p.subtitle.is_empty())
        .then(|| widgets::line(painter, &p.subtitle, size::CAPTION, weight::REGULAR, theme::MUTED, width));
    let title_h = title.size().y;
    let total = title_h + sub.as_ref().map_or(0.0, |s| s.size().y + 2.0);
    let y = rect.center().y - total / 2.0;
    painter.galley(pos2(x, y), title, title_color);
    if let Some(sub) = sub {
        painter.galley(pos2(x, y + title_h + 2.0), sub, theme::MUTED);
    }
    response.on_hover_text(&p.title)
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
        // Largeur utile du panneau de navigation : largeur de la barre, moins
        // sa marge de gauche et les marges intérieures du panneau.
        let inner = super::super::SIDEBAR_W - theme::GAP - 20.0;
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
