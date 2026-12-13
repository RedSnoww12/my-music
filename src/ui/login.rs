//! Écran de connexion : import des cookies du navigateur.

use super::theme::{self, icon, size, weight};
use crate::app::{Action, App};
use egui::{RichText, Ui};

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(640.0);
            ui.add_space(30.0);
            ui.label(theme::ic(icon::MUSIC_NOTES, 40.0).color(theme::ACCENT));
            ui.label(theme::text("My Music", size::HEADING, weight::EXTRABOLD));
            ui.label(theme::text("Connecte ton compte YouTube Music", size::SUBTITLE, weight::REGULAR).color(theme::MUTED));
            ui.add_space(18.0);
        });

        ui.vertical_centered_justified(|ui| {
            ui.set_max_width(640.0);
            egui::Frame::new()
                .fill(theme::PANEL)
                .corner_radius(theme::RADIUS_XL)
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.label(theme::text("Comment faire (une seule fois) :", size::BODY_L, weight::SEMIBOLD));
                    ui.add_space(4.0);
                    for step in [
                        "1. Ouvre une fenêtre de navigation privée dans ton navigateur (Ctrl+Maj+N).",
                        "2. Connecte-toi sur music.youtube.com avec ton compte Google.",
                        "3. Exporte les cookies avec l'extension « Get cookies.txt LOCALLY » \
                         (fichier cookies.txt), ou copie l'en-tête « Cookie » d'une requête \
                         dans les outils de développement (F12 > Réseau).",
                        "4. Importe le fichier ou colle le texte ci-dessous, puis ferme la fenêtre privée \
                         (sinon Google renouvelle les cookies et ceux-ci deviennent invalides).",
                    ] {
                        ui.label(RichText::new(step).color(theme::MUTED));
                    }
                    ui.add_space(12.0);
                    if ui
                        .add_enabled(!app.login.busy, egui::Button::new((
                            theme::ic(icon::FOLDER_OPEN, size::ICON),
                            theme::text("Importer un fichier cookies.txt", size::LABEL, weight::MEDIUM),
                        )))
                        .clicked()
                    {
                        actions.push(Action::ImportCookieFile);
                    }
                    ui.add_space(8.0);
                    ui.label("… ou colle l'en-tête Cookie / le contenu du fichier :");
                    ui.add(
                        egui::TextEdit::multiline(&mut app.login.input)
                            .desired_rows(5)
                            .hint_text("VISITOR_INFO1_LIVE=…; SAPISID=…; __Secure-3PAPISID=…")
                            .password(false),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let can = !app.login.busy && !app.login.input.trim().is_empty();
                        if ui.add_enabled(can, egui::Button::new(theme::text("Se connecter", size::LABEL, weight::SEMIBOLD))).clicked() {
                            actions.push(Action::Login(app.login.input.clone()));
                        }
                        if app.login.busy {
                            ui.spinner();
                            ui.label("Connexion…");
                        }
                    });
                    if let Some(err) = &app.login.error {
                        ui.add_space(6.0);
                        ui.colored_label(theme::DANGER, err);
                    }
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(
                            "Les cookies restent sur cet ordinateur, chiffrés. Ils ne sont envoyés qu'à YouTube.",
                        )
                        .small()
                        .color(theme::MUTED),
                    );
                });
        });
    });
}
