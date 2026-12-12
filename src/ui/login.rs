//! Écran de connexion : import des cookies du navigateur.

use super::theme;
use crate::app::{Action, App};
use egui::{RichText, Ui};

pub fn draw(app: &mut App, ui: &mut Ui, actions: &mut Vec<Action>) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(640.0);
            ui.add_space(30.0);
            ui.label(RichText::new("▶ My Music").size(34.0).strong().color(theme::ACCENT));
            ui.label(RichText::new("Connecte ton compte YouTube Music").size(18.0));
            ui.add_space(18.0);
        });

        ui.vertical_centered_justified(|ui| {
            ui.set_max_width(640.0);
            egui::Frame::new()
                .fill(theme::PANEL)
                .corner_radius(10)
                .inner_margin(egui::Margin::same(18))
                .show(ui, |ui| {
                    ui.label(RichText::new("Comment faire (une seule fois) :").strong());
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
                        .add_enabled(!app.login.busy, egui::Button::new(RichText::new("📂  Importer un fichier cookies.txt").size(15.0)))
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
                        if ui.add_enabled(can, egui::Button::new(RichText::new("Se connecter").strong().size(15.0))).clicked() {
                            actions.push(Action::Login(app.login.input.clone()));
                        }
                        if app.login.busy {
                            ui.spinner();
                            ui.label("Connexion…");
                        }
                    });
                    if let Some(err) = &app.login.error {
                        ui.add_space(6.0);
                        ui.colored_label(theme::ACCENT, err);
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
