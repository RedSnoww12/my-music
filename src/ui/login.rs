//! Écran de connexion : fenêtre Google là où elle existe, sinon (ou en secours)
//! import des cookies du navigateur, en étapes numérotées.

use super::kit;
use super::theme::{self, icon, size, weight};
use super::widgets::{self, Kind};
use crate::app::{Action, App, Busy};
use egui::{Align2, Color32, FontId, RichText, Sense, Ui, vec2};

/// Largeur de la colonne centrale.
const COLUMN_W: f32 = 600.0;
/// Haut de la fenêtre teinté, plus lumineux que dans l'application.
const GLOW: Color32 = Color32::from_rgb(58, 40, 120);

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    super::paint_content_background(ui.painter(), ui.max_rect(), GLOW, 520.0);
    if app.login.busy == Some(Busy::Connecting) || app.login.can_retry() {
        reconnect(app, ui, actions);
        return;
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let width = ui.available_width().min(COLUMN_W);
        let side = (ui.available_width() - width) / 2.0;
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                header(ui);
                ui.add_space(24.0);
                egui::Frame::new()
                    .fill(theme::PANEL.gamma_multiply(0.85))
                    .stroke(egui::Stroke::new(1.0, theme::LINE))
                    .corner_radius(20)
                    .inner_margin(egui::Margin::same(24))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if app.login.google {
                            google(app, ui, actions);
                        }
                        if app.login.manual {
                            if app.login.google {
                                ui.add_space(16.0);
                            }
                            steps(ui);
                            ui.add_space(22.0);
                            form(app, ui, actions);
                        }
                        if let Some(err) = &app.login.error {
                            ui.add_space(12.0);
                            super::views::error_line(ui, err);
                        }
                        ui.add_space(12.0);
                        privacy(ui);
                    });
                ui.add_space(32.0);
            });
        });
    });
}

/// YouTube Music ou le trousseau n'a pas (encore) répondu.
fn reconnect(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.add_space(ui.available_height() * 0.2);
    if app.login.busy.is_some() {
        kit::empty_state(ui, icon::MUSIC_NOTES, "Connexion…", "", None);
        return;
    }
    let text = app.login.error.as_deref().unwrap_or_default();
    let retry = Some((icon::ARROW_CLOCKWISE, "Réessayer"));
    if kit::empty_state(ui, icon::WARNING, "Connexion impossible", text, retry) {
        actions.push(Action::Reconnect);
    }
    ui.vertical_centered(|ui| {
        if widgets::button(ui, Kind::Ghost, None, "Se connecter autrement", true).clicked() {
            actions.push(Action::ShowLoginForm);
        }
    });
}

fn header(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(40.0);
        let (rect, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        ui.painter().rect_filled(rect, theme::RADIUS_XL, theme::ACCENT);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon::MUSIC_NOTES,
            FontId::new(30.0, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
            theme::ON_ACCENT,
        );
        ui.add_space(16.0);
        ui.label(theme::text("Bienvenue sur My Music", size::HEADING, weight::EXTRABOLD));
        ui.add_space(4.0);
        ui.label(
            theme::text("Connecte ton compte YouTube Music.", size::LABEL, weight::REGULAR)
                .color(theme::MUTED),
        );
    });
}

/// Connexion dans une fenêtre Google, et accès à l'import des cookies.
fn google(app: &App, ui: &mut Ui, actions: &mut Vec<Action>) {
    let width = Some(ui.available_width());
    let busy = app.login.busy.is_some();
    let label = if busy { "Connexion…" } else { "Se connecter avec Google" };
    if widgets::button_sized(ui, Kind::Primary, Some(icon::SIGN_IN), label, !busy, width).clicked() {
        actions.push(Action::GoogleSignIn);
    }
    ui.add_space(8.0);
    ui.label(muted(if busy {
        "Termine la connexion dans la fenêtre qui vient de s'ouvrir. Ferme-la pour annuler."
    } else {
        "La page de Google s'ouvre dans une fenêtre. Ton mot de passe n'est ni lu ni gardé par l'app."
    }));
    ui.add_space(8.0);
    let label =
        if app.login.manual { "Cacher l'import des cookies" } else { "Importer des cookies à la place" };
    if widgets::button_sized(ui, Kind::Ghost, None, label, !busy, width).clicked() {
        actions.push(Action::ToggleCookieImport);
    }
}

/// Les quatre étapes, chacune avec son numéro dans un rond violet.
fn steps(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 16.0;
    step(ui, 1, "Ouvre une fenêtre privée", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(muted("Dans ton navigateur :"));
            for k in ["Ctrl", "Maj", "N"] {
                widgets::keycap(ui, k);
            }
        });
    });
    step(ui, 2, "Connecte-toi à music.youtube.com", |ui| {
        ui.label(muted("Avec ton compte Google habituel."));
    });
    step(ui, 3, "Exporte les cookies", |ui| {
        ui.label(muted(
            "Avec l'extension « Get cookies.txt LOCALLY » (fichier cookies.txt), ou copie l'en-tête \
             « Cookie » d'une requête dans les outils de développement (F12 › Réseau).",
        ));
    });
    step(ui, 4, "Importe-les ici, puis ferme la fenêtre privée", |ui| {
        ui.label(muted("Sinon Google renouvelle les cookies et ceux-ci ne marchent plus."));
    });
}

fn muted(text: &str) -> RichText {
    theme::text(text, size::SMALL + 0.5, weight::REGULAR).color(theme::MUTED)
}

fn step(ui: &mut Ui, n: u8, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 16.0, theme::ACCENT.gamma_multiply(0.18));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            n.to_string(),
            FontId::proportional(size::BODY),
            theme::ACCENT,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(5.0);
            ui.label(theme::text(title, size::LABEL, weight::SEMIBOLD));
            body(ui);
        });
    });
}

/// Import du fichier, ou texte collé, puis connexion.
fn form(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.y = 12.0;
    let width = ui.available_width();
    let busy = app.login.busy.is_some();
    if widgets::button_sized(
        ui,
        Kind::Primary,
        Some(icon::FOLDER_OPEN),
        "Importer un fichier cookies.txt",
        !busy,
        Some(width),
    )
    .clicked()
    {
        actions.push(Action::ImportCookieFile);
    }

    // « ou colle le texte », entre deux traits.
    let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    let painter = ui.painter();
    let label =
        widgets::line(painter, "ou colle le texte", size::SMALL, weight::REGULAR, theme::MUTED, width);
    let half = label.size().x / 2.0 + 12.0;
    let y = rect.center().y;
    let stroke = egui::Stroke::new(1.0, theme::LINE);
    painter.hline(rect.left()..=rect.center().x - half, y, stroke);
    painter.hline(rect.center().x + half..=rect.right(), y, stroke);
    painter.galley(rect.center() - label.size() / 2.0, label, theme::MUTED);

    egui::Frame::new()
        .fill(theme::FIELD)
        .stroke(egui::Stroke::new(1.0, theme::BORDER))
        .corner_radius(theme::RADIUS_L)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut app.login.input)
                    .frame(egui::Frame::NONE)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("VISITOR_INFO1_LIVE=…; SAPISID=…; __Secure-3PAPISID=…"),
            );
        });

    let can = !busy && !app.login.input.trim().is_empty();
    if widgets::button_sized(ui, Kind::Outline, None, "Se connecter", can, Some(width)).clicked() {
        actions.push(Action::Login(app.login.input.clone()));
    }
}

fn privacy(ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(theme::ic(icon::LOCK_SIMPLE, 16.0).color(theme::SUCCESS));
        ui.label(muted(
            "Ta connexion (des cookies) reste sur cet ordinateur, chiffrée. Elle n'est envoyée qu'à YouTube.",
        ));
    });
}
