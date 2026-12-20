//! Page des réglages : cartes avec interrupteurs, section « Avancé »
//! repliable, compte et « À propos ». Une barre « Modifications non
//! enregistrées » apparaît au-dessus du lecteur dès qu'un réglage change.

use super::theme::{self, icon, size, weight};
use super::{PlayerView, kit, widgets};
use crate::app::{Action, App};
use crate::config::Config;
use crate::player::Command;
use crate::stream::AudioQuality;
use crate::update::{CheckStatus, Update, UpdateStatus};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Ui, pos2, vec2};
use widgets::Kind;

/// Largeur maximale de la colonne des réglages.
const MAX_W: f32 = 720.0;
/// Hauteur d'une ligne de réglage.
const ROW_H: f32 = 66.0;
/// Marge intérieure gauche et droite des cartes.
const PAD: f32 = 18.0;

pub fn draw(app: &mut App, ui: &mut Ui, pv: &PlayerView, actions: &mut Vec<Action>) {
    let view = ui.max_rect();
    let ytdlp = crate::stream::ytdlp_path();
    let App { settings_draft, settings_advanced, show_po_token, data_dir, updates, engine, .. } = app;
    let draft = settings_draft.get_or_insert_with(|| pv.config.clone());
    let advanced_open = settings_advanced.unwrap_or(ytdlp.is_none());

    egui::ScrollArea::vertical().auto_shrink([false, false]).content_margin(super::scroll_margin()).show(
        ui,
        |ui| {
            ui.set_max_width(MAX_W.min(ui.available_width()));
            ui.spacing_mut().item_spacing.y = 0.0;

            section(ui, "Lecture");
            card(ui, |ui| {
                // Appliqués tout de suite, la radio comme le mode hologramme :
                // ils se règlent aussi dans « En lecture », et le brouillon
                // pourrait annuler ce choix.
                let mut radio = pv.config.radio;
                toggle_row(
                    ui,
                    icon::RADIO,
                    "Radio",
                    "Continuer avec des titres similaires quand la file se termine",
                    &mut radio,
                );
                if radio != pv.config.radio {
                    actions.push(Action::Player(Command::SetRadio(radio)));
                }
                separator(ui);
                toggle_row(
                    ui,
                    icon::CLOCK_COUNTER_CLOCKWISE,
                    "Historique YouTube Music",
                    "Ajouter mes écoutes à l'historique de mon compte",
                    &mut draft.send_history,
                );
                separator(ui);
                quality_row(ui, &mut draft.audio_quality);
                separator(ui);
                let mut hologram = pv.config.hologram;
                toggle_row(
                    ui,
                    icon::SPEAKER_HIFI,
                    "Mode hologramme",
                    "Dans « En lecture » : pochette projetée par un haut-parleur au lieu de la vue simple",
                    &mut hologram,
                );
                if hologram != pv.config.hologram {
                    actions.push(Action::Player(Command::SetHologram(hologram)));
                }
                separator(ui);
                let mut avatar = pv.config.avatar;
                toggle_row(
                    ui,
                    icon::PERSON_SIMPLE_TAI_CHI,
                    "Avatar danseur",
                    "Danse au coin des pages, et en groupe sur scène dans « En lecture »",
                    &mut avatar,
                );
                if avatar != pv.config.avatar {
                    actions.push(Action::Player(Command::SetAvatar(avatar)));
                }
            });

            section(ui, "Application");
            card(ui, |ui| {
                toggle_row(
                    ui,
                    icon::ARROWS_CLOCKWISE,
                    "Mises à jour",
                    "Vérifier au démarrage si une nouvelle version est disponible (GitHub)",
                    &mut draft.check_updates,
                );
                separator(ui);
                update_row(ui, updates.available.as_ref(), &updates.status, &updates.check, actions);
                separator(ui);
                toggle_row(
                    ui,
                    icon::MAGNIFYING_GLASS,
                    "Historique des recherches",
                    "Garder mes 10 dernières recherches sur cet ordinateur",
                    &mut draft.search_history,
                );
                separator(ui);
                toggle_row(
                    ui,
                    icon::BELL,
                    "Notification de titre",
                    "Afficher une notification système à chaque nouveau titre, fenêtre en arrière-plan",
                    &mut draft.notify_track_change,
                );
                separator(ui);
                toggle_row(
                    ui,
                    icon::DISCORD_LOGO,
                    "Afficher le titre sur Discord",
                    "Montrer le titre en cours sur ton profil, si Discord est ouvert",
                    &mut draft.discord_presence,
                );
            });

            section(ui, "Compte");
            card(ui, |ui| account(ui, actions));

            ui.add_space(26.0);
            if advanced_header(ui, advanced_open).clicked() {
                *settings_advanced = Some(!advanced_open);
            }
            ui.add_space(10.0);
            if advanced_open {
                card(ui, |ui| {
                    toggle_row(
                        ui,
                        icon::WAVEFORM,
                        "Moteur audio yt-dlp",
                        "Recommandé : l'extracteur intégré est souvent bloqué par YouTube",
                        &mut draft.use_ytdlp,
                    );
                    separator(ui);
                    ytdlp_status(ui, ytdlp.as_deref(), engine, actions);
                    separator(ui);
                    po_token(ui, &mut draft.po_token, show_po_token);
                });
            }

            section(ui, "À propos");
            card(ui, |ui| about(ui, data_dir, actions));
        },
    );

    if changed(draft, &pv.config) {
        let draft = draft.clone();
        if let Some(save) = save_bar(ui, view) {
            if save {
                actions.push(Action::SaveConfig(to_save(draft, &pv.config)));
            } else {
                *settings_draft = None;
            }
        }
    }
}

/// `true` si un réglage de cette page diffère de la configuration en place
/// (le volume, l'aléatoire et la répétition se règlent ailleurs ; la radio et
/// le mode hologramme s'appliquent tout de suite).
fn changed(draft: &Config, saved: &Config) -> bool {
    draft.send_history != saved.send_history
        || draft.check_updates != saved.check_updates
        || draft.search_history != saved.search_history
        || draft.notify_track_change != saved.notify_track_change
        || draft.discord_presence != saved.discord_presence
        || draft.use_ytdlp != saved.use_ytdlp
        || draft.po_token != saved.po_token
        || draft.audio_quality != saved.audio_quality
}

/// Configuration à enregistrer : le brouillon, sauf ce qui se règle depuis le
/// lecteur et a pu changer depuis l'ouverture de la page.
fn to_save(mut draft: Config, saved: &Config) -> Config {
    draft.volume = saved.volume;
    draft.shuffle = saved.shuffle;
    draft.repeat = saved.repeat;
    draft.radio = saved.radio;
    draft.hologram = saved.hologram;
    draft.avatar = saved.avatar;
    draft.avatar_look = saved.avatar_look;
    draft.avatar_dance = saved.avatar_dance;
    draft.sidebar_collapsed = saved.sidebar_collapsed;
    draft
}

// ---------------------------------------------------------------------------
// Cartes et lignes

/// Titre de section en petites capitales, au-dessus d'une carte.
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(26.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(theme::text(title.to_uppercase(), size::CAPTION, weight::SEMIBOLD).color(theme::MUTED));
    });
    ui.add_space(10.0);
}

/// Carte arrondie, à peine plus claire que le fond, sans marge intérieure :
/// les lignes gèrent la leur.
fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(Color32::from_white_alpha(11))
        .stroke(egui::Stroke::new(1.0, theme::LINE))
        .corner_radius(theme::RADIUS_XL)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::LINE);
}

/// Carré arrondi avec une icône, à gauche des lignes.
fn icon_box(painter: &egui::Painter, center: egui::Pos2, glyph: &str) {
    painter.rect_filled(
        Rect::from_center_size(center, vec2(36.0, 36.0)),
        CornerRadius::same(10),
        theme::SELECTED,
    );
    painter.text(
        center,
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(18.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        theme::ICON,
    );
}

/// Titre et description d'une ligne, de `x` jusqu'à `right`.
fn row_text(ui: &Ui, rect: Rect, x: f32, right: f32, title: &str, desc: &str) {
    let painter = ui.painter();
    let w = right - x;
    let t = widgets::line(painter, title, size::LABEL, weight::SEMIBOLD, theme::TEXT, w);
    let d = widgets::line(painter, desc, size::SMALL, weight::REGULAR, theme::MUTED, w);
    let h = t.size().y + 3.0 + d.size().y;
    let y = rect.center().y - h / 2.0;
    let th = t.size().y;
    painter.galley(pos2(x, y), t, theme::TEXT);
    painter.galley(pos2(x, y + th + 3.0), d, theme::MUTED);
}

/// Ligne avec interrupteur : toute la ligne est cliquable.
fn toggle_row(ui: &mut Ui, glyph: &str, title: &str, desc: &str, value: &mut bool) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    kit::named_choice(&response, egui::Role::Switch, title, *value);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let hover = widgets::hover_t(ui, &response);
    let on = ui.ctx().animate_bool_with_time(response.id.with("on"), *value, 0.12);
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, Color32::from_white_alpha((6.0 * hover) as u8));
    icon_box(painter, pos2(rect.left() + PAD + 18.0, rect.center().y), glyph);
    // Interrupteur 44 × 24.
    let switch =
        Rect::from_min_size(pos2(rect.right() - PAD - 44.0, rect.center().y - 12.0), vec2(44.0, 24.0));
    painter.rect_filled(switch, CornerRadius::same(12), widgets::mix(theme::TRACK, theme::ACCENT, on));
    let x = egui::lerp(switch.left() + 12.0..=switch.right() - 12.0, on);
    painter.circle_filled(pos2(x, switch.center().y), 9.0, widgets::mix(theme::MUTED, theme::ON_ACCENT, on));
    row_text(ui, rect, rect.left() + PAD + 36.0 + 16.0, switch.left() - 16.0, title, desc);
    kit::focus_ring(ui, &response, rect.shrink(3.0), theme::RADIUS_M);
}

/// Ligne « Qualité audio » : une puce par qualité, à droite.
fn quality_row(ui: &mut Ui, value: &mut AudioQuality) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    // Puces alignées à droite, de la dernière à la première.
    let mut right = rect.right() - PAD;
    for quality in AudioQuality::ALL.into_iter().rev() {
        let galley =
            widgets::line(ui.painter(), quality.label(), size::BODY, weight::SEMIBOLD, theme::TEXT, 400.0);
        let w = galley.size().x + 32.0;
        let chip = Rect::from_min_size(pos2(right - w, rect.center().y - 18.0), vec2(w, 36.0));
        let selected = *value == quality;
        let response = ui
            .new_child(
                egui::UiBuilder::new()
                    .max_rect(chip)
                    .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
            )
            .add(|ui: &mut Ui| widgets::chip(ui, quality.label(), selected))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            *value = quality;
        }
        right = chip.left() - 8.0;
    }
    let painter = ui.painter();
    icon_box(painter, pos2(rect.left() + PAD + 18.0, rect.center().y), icon::CELL_SIGNAL_MEDIUM);
    let desc = "Économie de données : flux plus léger, démarre plus vite. S'applique au titre suivant";
    row_text(ui, rect, rect.left() + PAD + 36.0 + 16.0, right - 8.0, "Qualité audio", desc);
}

/// Bouton à droite de la ligne « Version ».
#[derive(Debug, PartialEq, Eq)]
enum UpdateButton {
    /// « Rechercher » (grisé pendant la recherche).
    Check {
        enabled: bool,
    },
    /// « Mettre à jour » : téléchargement et installation sur place.
    Install,
    /// « Voir la version » : page de la release (format non mis à jour sur place).
    Open,
    None,
}

/// Description de la ligne « Version » et bouton à afficher.
fn update_row_state(
    update: Option<&Update>,
    status: &UpdateStatus,
    check: &CheckStatus,
) -> (String, UpdateButton) {
    if let Some(update) = update {
        let v = &update.version;
        return match status {
            UpdateStatus::Downloading(progress) => {
                let pct = progress.fraction().map(|f| format!(" {} %", (f * 100.0).round() as u32));
                (format!("Téléchargement de la version {v}…{}", pct.unwrap_or_default()), UpdateButton::None)
            }
            UpdateStatus::Restarting => ("Installation… l'app va redémarrer".into(), UpdateButton::None),
            UpdateStatus::Failed(e) => (format!("Mise à jour impossible : {e}"), UpdateButton::Install),
            UpdateStatus::Idle if update.install.is_some() => {
                (format!("Version {v} disponible"), UpdateButton::Install)
            }
            UpdateStatus::Idle => {
                (format!("Version {v} disponible, à installer depuis GitHub"), UpdateButton::Open)
            }
        };
    }
    match check {
        CheckStatus::Idle => {
            ("Rechercher si une nouvelle version est publiée".into(), UpdateButton::Check { enabled: true })
        }
        CheckStatus::Checking => ("Recherche en cours…".into(), UpdateButton::Check { enabled: false }),
        CheckStatus::UpToDate => ("My Music est à jour".into(), UpdateButton::Check { enabled: true }),
        CheckStatus::Failed(e) => {
            (format!("Vérification impossible : {e}"), UpdateButton::Check { enabled: true })
        }
    }
}

/// Ligne « Version » : version installée, recherche manuelle d'une mise à
/// jour, puis téléchargement et installation si elle existe.
fn update_row(
    ui: &mut Ui,
    update: Option<&Update>,
    status: &UpdateStatus,
    check: &CheckStatus,
    actions: &mut Vec<Action>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (desc, button) = update_row_state(update, status, check);
    let (kind, glyph, label, enabled) = match button {
        UpdateButton::Check { enabled } => {
            (Kind::Outline, Some(icon::ARROWS_CLOCKWISE), "Rechercher", enabled)
        }
        UpdateButton::Install => (Kind::Primary, Some(icon::DOWNLOAD_SIMPLE), "Mettre à jour", true),
        UpdateButton::Open => (Kind::Outline, Some(icon::ARROW_SQUARE_OUT), "Voir la version", true),
        UpdateButton::None => (Kind::Ghost, None, "", false),
    };
    let mut right = rect.right() - PAD;
    if button != UpdateButton::None {
        let w = 170.0;
        let at = Rect::from_min_size(pos2(right - w, rect.center().y - 20.0), vec2(w, 40.0));
        // Sous-ui : `ui.put` ramènerait le curseur au bas du bouton et la
        // ligne suivante chevaucherait celle-ci.
        let response = ui
            .new_child(
                egui::UiBuilder::new()
                    .max_rect(at)
                    .layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)),
            )
            .add(|ui: &mut Ui| widgets::button_sized(ui, kind, glyph, label, enabled, Some(w)));
        if response.clicked() {
            match button {
                UpdateButton::Check { .. } => actions.push(Action::CheckUpdate),
                UpdateButton::Install => actions.push(Action::InstallUpdate),
                UpdateButton::Open => {
                    if let Some(update) = update {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&update.url));
                    }
                }
                UpdateButton::None => {}
            }
        }
        right = at.left() - 8.0;
    } else {
        // Pourcentage du téléchargement.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
    icon_box(ui.painter(), pos2(rect.left() + PAD + 18.0, rect.center().y), icon::ARROW_CIRCLE_UP);
    let title = format!("Version {}", env!("CARGO_PKG_VERSION"));
    row_text(ui, rect, rect.left() + PAD + 36.0 + 16.0, right - 8.0, &title, &desc);
}

fn account(ui: &mut Ui, actions: &mut Vec<Action>) {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(PAD as i8, 14)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (rect, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 22.0, theme::ACCENT.gamma_multiply(0.18));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                icon::LOCK_SIMPLE,
                FontId::new(20.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::ACCENT,
            );
            let button_w = 170.0;
            let text_w = (ui.available_width() - button_w - 16.0).max(120.0);
            ui.allocate_ui_with_layout(vec2(text_w, 44.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(theme::text("Connecté à YouTube Music", size::LABEL, weight::SEMIBOLD));
                ui.add(
                    egui::Label::new(
                        theme::text(
                            "Via les cookies de ton navigateur, stockés chiffrés sur cet ordinateur",
                            size::SMALL,
                            weight::REGULAR,
                        )
                        .color(theme::MUTED),
                    )
                    .truncate(),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button(ui, Kind::Danger, Some(icon::SIGN_OUT), "Se déconnecter", true).clicked()
                {
                    actions.push(Action::Logout);
                }
            });
        });
    });
}

/// En-tête cliquable de la section « Avancé », avec un chevron.
fn advanced_header(ui: &mut Ui, open: bool) -> egui::Response {
    let painter = ui.painter();
    let galley = widgets::line(painter, "AVANCÉ", size::CAPTION, weight::SEMIBOLD, theme::MUTED, 200.0);
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + 40.0, 28.0), Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::named(
        &response,
        if open { "Masquer les réglages avancés" } else { "Afficher les réglages avancés" },
    );
    kit::focus_ring(ui, &response, rect, theme::RADIUS_S);
    let t = widgets::hover_t(ui, &response);
    let color = widgets::mix(theme::MUTED, theme::TEXT, t);
    let painter = ui.painter();
    painter.galley(pos2(rect.left() + 4.0, rect.center().y - galley.size().y / 2.0), galley, color);
    painter.text(
        pos2(rect.right() - 14.0, rect.center().y),
        Align2::CENTER_CENTER,
        if open { icon::CARET_UP } else { icon::CARET_DOWN },
        FontId::new(14.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
        color,
    );
    response
}

fn ytdlp_status(
    ui: &mut Ui,
    path: Option<&std::path::Path>,
    engine: &crate::engine::Engine,
    actions: &mut Vec<Action>,
) {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(PAD as i8, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let status = |ui: &mut Ui, glyph: &str, color: Color32| {
            let (rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 11.0, color.gamma_multiply(0.2));
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                glyph,
                FontId::new(13.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                color,
            );
        };
        match path {
            // L'app sait installer ce qui manque : yt-dlp, Deno ou les deux.
            _ if engine.installable() => {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    status(ui, icon::WARNING, theme::DANGER);
                    let text = format!("Il manque {} pour lire la musique", engine.names());
                    ui.label(theme::text(text, size::SMALL, weight::MEDIUM).color(theme::DANGER));
                });
                super::engine::install(ui, engine, ui.available_width().min(260.0), actions);
            }
            Some(path) => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    status(ui, icon::CHECK, theme::SUCCESS);
                    ui.label(theme::text("yt-dlp trouvé", size::SMALL, weight::MEDIUM).color(theme::ICON));
                    ui.add(
                        egui::Label::new(
                            RichText::new(path.display().to_string()).monospace().color(theme::MUTED),
                        )
                        .truncate(),
                    );
                });
            }
            None => {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    status(ui, icon::WARNING, theme::DANGER);
                    ui.label(
                        theme::text("yt-dlp introuvable. Pour l'installer :", size::SMALL, weight::MEDIUM)
                            .color(theme::DANGER),
                    );
                });
                let cmd = if cfg!(windows) {
                    "winget install yt-dlp.yt-dlp DenoLand.Deno"
                } else if cfg!(target_os = "macos") {
                    "brew install yt-dlp deno"
                } else {
                    "pipx install yt-dlp && curl -fsSL https://deno.land/install.sh | sh"
                };
                ui.horizontal(|ui| {
                    egui::Frame::new()
                        .fill(theme::FIELD)
                        .stroke(egui::Stroke::new(1.0, theme::BORDER))
                        .corner_radius(theme::RADIUS_S)
                        .inner_margin(egui::Margin::symmetric(10, 7))
                        .show(ui, |ui| ui.label(RichText::new(cmd).monospace().color(theme::TEXT)));
                    if widgets::icon_button_sized(ui, icon::COPY, false, false, "Copier la commande", 36.0)
                        .clicked()
                    {
                        ui.ctx().copy_text(cmd.to_string());
                    }
                });
                ui.label(
                    theme::text("Puis relance l'application.", size::SMALL, weight::REGULAR)
                        .color(theme::MUTED),
                );
            }
        }
    });
}

fn po_token(ui: &mut Ui, token: &mut String, shown: &mut bool) {
    egui::Frame::new()
        .inner_margin(egui::Margin { left: PAD as i8, right: PAD as i8, top: 14, bottom: 18 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(theme::text("PO token", size::LABEL, weight::SEMIBOLD));
            ui.label(
                theme::text(
                    "Optionnel. Seulement si YouTube bloque la lecture.",
                    size::SMALL,
                    weight::REGULAR,
                )
                .color(theme::MUTED),
            );
            ui.add_space(8.0);
            egui::Frame::new()
                .fill(theme::FIELD)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .corner_radius(theme::RADIUS_M)
                .inner_margin(egui::Margin { left: 14, right: 4, top: 4, bottom: 4 })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let edit_w = ui.available_width() - 44.0;
                        ui.add(
                            egui::TextEdit::singleline(token)
                                .frame(egui::Frame::NONE)
                                .password(!*shown)
                                .hint_text("Aucun")
                                .desired_width(edit_w),
                        );
                        let (glyph, tip) = if *shown {
                            (icon::EYE_SLASH, "Masquer le PO token")
                        } else {
                            (icon::EYE, "Afficher le PO token")
                        };
                        if widgets::icon_button_sized(ui, glyph, false, false, tip, 36.0).clicked() {
                            *shown = !*shown;
                        }
                    });
                });
        });
}

/// Raccourcis clavier affichés dans « À propos ».
const SHORTCUTS: [(&[&str], &str); 8] = [
    (&["Espace"], "Lecture / pause"),
    (&["Ctrl", "F"], "Rechercher (filtrer sur une liste)"),
    (&["←", "→"], "Reculer / avancer de 10 s"),
    (&["↑", "↓"], "Monter / baisser le volume de 5 %"),
    (&["Ctrl", "←"], "Titre précédent"),
    (&["Ctrl", "→"], "Titre suivant"),
    (&["F5"], "Actualiser la page"),
    (&["Échap"], "Fermer « En lecture »"),
];

fn about(ui: &mut Ui, data_dir: &std::path::Path, actions: &mut Vec<Action>) {
    egui::Frame::new().inner_margin(egui::Margin::symmetric(PAD as i8, 16)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(theme::text(
                format!("My Music {}", env!("CARGO_PKG_VERSION")),
                size::LABEL,
                weight::SEMIBOLD,
            ));
            ui.label(
                theme::text(format!("Données : {}", data_dir.display()), size::SMALL, weight::REGULAR)
                    .color(theme::MUTED),
            );
        });
        ui.add_space(12.0);
        if widgets::button(ui, Kind::Outline, Some(icon::FOLDER_OPEN), "Ouvrir le dossier des logs", true)
            .clicked()
        {
            actions.push(Action::OpenLogDir);
        }
        ui.add_space(14.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(20.0, 10.0);
            for (keys, label) in SHORTCUTS {
                ui.allocate_ui_with_layout(
                    vec2(260.0, 26.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for k in keys {
                            widgets::keycap(ui, k);
                        }
                        ui.add_space(4.0);
                        ui.label(theme::text(label, size::BODY, weight::REGULAR).color(theme::MUTED));
                    },
                );
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Barre d'enregistrement

/// Fond de la barre, comme les notifications.
const BAR_FILL: Color32 = Color32::from_rgb(46, 40, 64);

/// Barre flottante au-dessus du lecteur. `Some(true)` : enregistrer,
/// `Some(false)` : annuler.
fn save_bar(ui: &Ui, view: Rect) -> Option<bool> {
    let mut choice = None;
    let bottom = pos2(view.center().x, view.bottom() - 8.0);
    egui::Area::new(egui::Id::unique("settings_save_bar"))
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(bottom)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(BAR_FILL)
                .stroke(egui::Stroke::new(1.0, Color32::from_rgb(74, 68, 98)))
                .corner_radius(theme::RADIUS_XL)
                .inner_margin(egui::Margin { left: 18, right: 8, top: 8, bottom: 8 })
                .shadow(egui::Shadow {
                    offset: [0, 14],
                    blur: 36,
                    spread: 0,
                    color: Color32::from_black_alpha(140),
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.label(theme::text("Modifications non enregistrées", size::BODY, weight::MEDIUM));
                        ui.add_space(6.0);
                        if widgets::button(ui, Kind::Ghost, None, "Annuler", true).clicked() {
                            choice = Some(false);
                        }
                        if widgets::button(ui, Kind::Primary, None, "Enregistrer", true).clicked() {
                            choice = Some(true);
                        }
                    });
                });
        });
    choice
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_row_states() {
        let idle = UpdateStatus::Idle;
        let (_, b) = update_row_state(None, &idle, &CheckStatus::Idle);
        assert_eq!(b, UpdateButton::Check { enabled: true });
        let (_, b) = update_row_state(None, &idle, &CheckStatus::Checking);
        assert_eq!(b, UpdateButton::Check { enabled: false }, "pas deux recherches à la fois");
        let (d, _) = update_row_state(None, &idle, &CheckStatus::UpToDate);
        assert_eq!(d, "My Music est à jour");
        let (d, _) = update_row_state(None, &idle, &CheckStatus::Failed("hors ligne".into()));
        assert!(d.contains("hors ligne"));

        // Format non mis à jour sur place (build de dev, .deb, macOS) : lien seul.
        let update = Update { version: "9.0.0".into(), url: "https://exemple.test".into(), install: None };
        let (d, b) = update_row_state(Some(&update), &idle, &CheckStatus::UpToDate);
        assert!(d.contains("9.0.0"));
        assert_eq!(b, UpdateButton::Open);
        let progress = std::sync::Arc::new(crate::update::Progress::default());
        let (_, b) =
            update_row_state(Some(&update), &UpdateStatus::Downloading(progress), &CheckStatus::Idle);
        assert_eq!(b, UpdateButton::None);
    }

    #[test]
    fn old_draft_keeps_the_hologram_chosen_in_the_player() {
        let mut draft = Config::default();
        // Bouton de « En lecture », après l'ouverture des réglages.
        let mut saved = draft.clone();
        saved.hologram = !draft.hologram;
        assert!(!changed(&draft, &saved), "rien à enregistrer sur cette page");
        draft.notify_track_change = !draft.notify_track_change;
        let cfg = to_save(draft.clone(), &saved);
        assert_eq!(cfg.hologram, saved.hologram);
        assert_eq!(cfg.notify_track_change, draft.notify_track_change);
    }

    #[test]
    fn old_draft_keeps_the_sidebar_folded_from_the_sidebar() {
        let mut draft = Config::default();
        // Flèche de la barre latérale, après l'ouverture des réglages.
        let mut saved = draft.clone();
        saved.sidebar_collapsed = !draft.sidebar_collapsed;
        assert!(!changed(&draft, &saved), "rien à enregistrer sur cette page");
        draft.notify_track_change = !draft.notify_track_change;
        let cfg = to_save(draft, &saved);
        assert_eq!(cfg.sidebar_collapsed, saved.sidebar_collapsed);
    }

    #[test]
    fn old_draft_keeps_the_radio_chosen_in_the_player() {
        let mut draft = Config::default();
        // Menu « ⋯ » de « En lecture », après l'ouverture des réglages.
        let mut saved = draft.clone();
        saved.radio = !draft.radio;
        assert!(!changed(&draft, &saved), "rien à enregistrer sur cette page");
        draft.notify_track_change = !draft.notify_track_change;
        let cfg = to_save(draft.clone(), &saved);
        assert_eq!(cfg.radio, saved.radio);
        assert_eq!(cfg.notify_track_change, draft.notify_track_change);
    }

    #[test]
    fn only_page_settings_count_as_changes() {
        let saved = Config::default();
        let mut draft = saved.clone();
        assert!(!changed(&draft, &saved));
        // Réglés depuis le lecteur : pas une modification de cette page.
        draft.volume = 0.1;
        draft.shuffle = !saved.shuffle;
        assert!(!changed(&draft, &saved));
        draft.send_history = !saved.send_history;
        assert!(changed(&draft, &saved));
        let mut draft = saved.clone();
        draft.po_token = "abc".into();
        assert!(changed(&draft, &saved));
        let mut draft = saved.clone();
        draft.audio_quality = AudioQuality::DataSaver;
        assert!(changed(&draft, &saved));
        let mut draft = saved.clone();
        draft.discord_presence = !saved.discord_presence;
        assert!(changed(&draft, &saved));
    }
}
