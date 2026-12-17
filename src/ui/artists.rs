//! Page Artistes : artistes suivis, avec recherche, tri et affichage en grille
//! ou en liste. La page d'un artiste est dans `artist`.

use super::{ROW_HEIGHT, kit, pages, rounded_cover, theme, views, widgets};
use crate::api::{ArtistInfo, resize_google_thumb};
use crate::app::{Action, App, Collection};
use crate::artists::{ArtistLayout, ArtistSort};
use egui::{Color32, Ui, Vec2, vec2};

/// Hauteur des contrôles de la barre d'outils (recherche, tri, affichage).
const TOOLBAR_H: f32 = 36.0;
/// Largeur maximale du champ de recherche de l'onglet Artistes.
const ARTIST_SEARCH_W: f32 = 240.0;

/// Onglet Artistes : artistes suivis, avec recherche, tri et affichage en
/// grille ou en liste.
pub fn draw(app: &mut App, head: &mut Ui, ui: &mut Ui, actions: &mut Vec<Action>) {
    let total = app.artists.followed.len();
    let searching = !app.list_filter.trim().is_empty();
    let count = if total == 0 {
        None
    } else if searching {
        let shown = crate::artists::arrange(
            &app.artists.followed,
            &app.list_filter,
            ArtistSort::Added,
            &Default::default(),
        )
        .len();
        Some(format!("{shown} sur {total}"))
    } else if total == 1 {
        Some("1 suivi".to_owned())
    } else {
        Some(format!("{total} suivis"))
    };
    pages::count_and_refresh(head, count.as_deref(), actions, |_, _| {});
    ui.add_space(6.0);

    // Barre d'outils : la recherche à gauche ; le tri et l'affichage à droite.
    // Le champ prend la place qui reste et rétrécit en premier.
    let (mut sort, mut layout) = (app.artists.sort(), app.artists.layout());
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let current = layout;
            let view_button = |ui: &mut Ui, ic, this, tip| {
                widgets::icon_button_sized(ui, ic, current == this, false, tip, TOOLBAR_H).clicked()
            };
            if view_button(ui, theme::icon::ROWS, ArtistLayout::List, "Afficher en liste") {
                layout = ArtistLayout::List;
            }
            if view_button(ui, theme::icon::SQUARES_FOUR, ArtistLayout::Grid, "Afficher en grille") {
                layout = ArtistLayout::Grid;
            }
            ui.add_space(4.0);
            if let Some(s) = sort_button(ui, sort) {
                sort = s;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let width = (ui.available_width() - 16.0).clamp(120.0, ARTIST_SEARCH_W);
                search_pill(ui, &mut app.list_filter, "Rechercher un artiste", width);
            });
        });
    });
    app.artists.set_sort(sort);
    app.artists.set_layout(layout);
    ui.add_space(16.0);

    let mut clear = false;
    let visit = app.visit;
    pages::scroll(ui, visit, |ui| {
        if total == 0 {
            if app.artists.loading {
                match layout {
                    ArtistLayout::Grid => pages::skeleton_cards(ui, true),
                    ArtistLayout::List => widgets::skeleton_rows(ui, 8),
                }
            } else if kit::empty_state(
                ui,
                theme::icon::MICROPHONE_STAGE,
                "Aucun artiste",
                "Les artistes que tu suis apparaîtront ici. Ouvre la page d'un artiste et choisis « Suivre ».",
                Some((theme::icon::MAGNIFYING_GLASS, "Rechercher un artiste")),
            ) {
                actions.push(Action::FocusSearch);
            }
            return;
        }
        let played = app.artists.played();
        let list = crate::artists::arrange(&app.artists.followed, &app.list_filter, sort, played);
        if list.is_empty() {
            let text = format!("Aucun artiste suivi ne correspond à « {} ».", app.list_filter.trim());
            clear = kit::empty_state(
                ui,
                theme::icon::MICROPHONE_STAGE,
                "Aucun artiste trouvé",
                &text,
                Some((theme::icon::X, "Effacer la recherche")),
            );
            return;
        }
        let now = crate::artists::now();
        let ago = |a: &ArtistInfo| played.get(&a.id).map(|&t| crate::artists::ago(t, now));
        match layout {
            ArtistLayout::Grid => {
                // Sous le nom : la dernière écoute en tri « Écoutés récemment »,
                // les abonnés sinon (ou pour un artiste jamais écouté).
                let items: Vec<_> = list.iter().map(|&a| Collection::Artist(a.clone())).collect();
                let subtitle = |i: usize| {
                    let last = ago(list[i]).filter(|_| sort == ArtistSort::Recent);
                    last.unwrap_or_else(|| subscribers_label(&list[i].subtitle))
                };
                kit::cards_with(ui, &items, usize::MAX, subtitle, actions);
            }
            ArtistLayout::List => {
                ui.spacing_mut().item_spacing.y = 2.0;
                for a in &list {
                    let last = ago(a).map(|t| format!("Écouté {t}"));
                    artist_row(ui, a, last.as_deref(), actions);
                }
            }
        }
    });
    if clear {
        app.list_filter.clear();
    }
}

/// Bouton « trier » en pilule (icône, tri actif, flèche) et son menu.
/// Renvoie le tri choisi dans le menu.
fn sort_button(ui: &mut Ui, current: ArtistSort) -> Option<ArtistSort> {
    use theme::{size, weight};
    let icon_font = || egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into()));
    let galley =
        widgets::line(ui.painter(), current.label(), size::BODY, weight::SEMIBOLD, theme::TEXT, 400.0);
    // Marges de 14 px, icônes de 16 px séparées du texte par 8 px.
    let width = 14.0 + 16.0 + 8.0 + galley.size().x + 8.0 + 16.0 + 14.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, TOOLBAR_H), egui::Sense::click());
    kit::named(&response, &format!("Trier les artistes : {}", current.label()));
    kit::focus_ring(ui, &response, rect, (TOOLBAR_H / 2.0) as u8);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if ui.is_rect_visible(rect) {
        let t = widgets::hover_t(ui, &response).max(if open { 1.0 } else { 0.0 });
        let painter = ui.painter();
        let fill = widgets::mix(Color32::from_white_alpha(16), Color32::from_white_alpha(30), t);
        painter.rect_filled(rect, egui::CornerRadius::same((TOOLBAR_H / 2.0) as u8), fill);
        let y = rect.center().y;
        let left = rect.left() + 14.0;
        painter.text(
            egui::pos2(left, y),
            egui::Align2::LEFT_CENTER,
            theme::icon::ARROWS_DOWN_UP,
            icon_font(),
            theme::MUTED,
        );
        let text_x = left + 16.0 + 8.0;
        painter.galley(egui::pos2(text_x, y - galley.size().y / 2.0), galley, theme::TEXT);
        let caret = if open { theme::icon::CARET_UP } else { theme::icon::CARET_DOWN };
        painter.text(
            egui::pos2(rect.right() - 14.0, y),
            egui::Align2::RIGHT_CENTER,
            caret,
            icon_font(),
            theme::MUTED,
        );
    }
    let response =
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Trier les artistes");

    let mut picked = None;
    egui::Popup::menu(&response)
        .align(egui::RectAlign::BOTTOM_END)
        .gap(6.0)
        .width(232.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(
            egui::Frame::new()
                .fill(theme::FLOATING)
                .corner_radius(theme::RADIUS_L)
                .stroke(egui::Stroke::new(1.0, theme::BORDER))
                .inner_margin(6),
        )
        .show(|ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for sort in ArtistSort::ALL {
                if sort_option(ui, sort.label(), sort == current).clicked() {
                    picked = Some(sort);
                    ui.close();
                }
            }
        });
    picked
}

/// Ligne du menu de tri : coche violette devant le tri actif.
fn sort_option(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), egui::Sense::click());
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::named_choice(&response, egui::Role::MenuItemRadio, label, selected);
    kit::focus_ring(ui, &response, rect.shrink(2.0), theme::RADIUS_S);
    if ui.is_rect_visible(rect) {
        let t = widgets::hover_t(ui, &response);
        let painter = ui.painter();
        painter.rect_filled(rect, theme::RADIUS_S, widgets::mix(Color32::TRANSPARENT, theme::HOVER, t));
        if selected {
            painter.text(
                egui::pos2(rect.left() + 20.0, rect.center().y),
                egui::Align2::CENTER_CENTER,
                theme::icon::CHECK,
                egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FAMILY.into())),
                theme::ACCENT,
            );
        }
        let x = rect.left() + 40.0;
        let color = if selected { theme::ACCENT } else { theme::TEXT };
        let galley = widgets::line(
            painter,
            label,
            theme::size::BODY_L,
            theme::weight::MEDIUM,
            color,
            rect.right() - x - 12.0,
        );
        painter.galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
    }
    response
}

/// Champ de recherche en pilule de la hauteur de la barre d'outils : loupe,
/// saisie, croix pour vider. Ctrl+F y place le curseur, Échap le vide.
fn search_pill(ui: &mut Ui, text: &mut String, hint: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, TOOLBAR_H), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same((TOOLBAR_H / 2.0) as u8),
        Color32::from_white_alpha(16),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(14.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    child.label(theme::ic(theme::icon::MAGNIFYING_GLASS, 16.0).color(theme::MUTED));
    // Place gardée pour la croix, même cachée : le texte ne saute pas.
    let clear_w = 16.0;
    let edit = child.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .frame(egui::Frame::NONE)
            .desired_width(child.available_width() - clear_w - 8.0),
    );
    views::filter_keys(ui, &edit, text);
    let clear = child.add_visible(
        !text.is_empty(),
        egui::Button::new(theme::ic(theme::icon::X, 14.0).color(theme::MUTED)).frame(false),
    );
    kit::named(&clear, "Effacer");
    if clear.on_hover_text("Effacer").clicked() {
        text.clear();
    }
}

/// Ligne d'artiste (affichage en liste) : photo ronde, nom, abonnés,
/// dernière écoute à droite ; ▶ au survol. Un clic ouvre la page.
fn artist_row(ui: &mut Ui, a: &ArtistInfo, last: Option<&str>, actions: &mut Vec<Action>) {
    use theme::{size, weight};
    const PAD: f32 = 8.0;
    const PHOTO: f32 = 40.0;
    const PLAY: f32 = 36.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW_HEIGHT), egui::Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    kit::named(&response, &a.name);
    let play_id = response.id.with("play");
    let hovered =
        ui.rect_contains_pointer(rect) || response.has_focus() || ui.memory(|m| m.has_focus(play_id));
    let t = ui.ctx().animate_bool_with_time(response.id.with("hover"), hovered, 0.12);
    ui.painter().rect_filled(rect, theme::RADIUS_M, widgets::mix(Color32::TRANSPARENT, theme::SELECTED, t));
    kit::focus_ring(ui, &response, rect.shrink(2.0), theme::RADIUS_M);

    let photo = egui::Rect::from_min_size(
        egui::pos2(rect.left() + PAD, rect.center().y - PHOTO / 2.0),
        Vec2::splat(PHOTO),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(photo));
    let thumb = a.thumbnail.as_deref().map(|u| resize_google_thumb(u, 120));
    rounded_cover(&mut child, thumb.as_deref(), PHOTO, PHOTO / 2.0);

    // À droite : ▶ (au survol), précédé de la dernière écoute si la place le permet.
    let play_center = egui::pos2(rect.right() - PAD - PLAY / 2.0, rect.center().y);
    let right_w = if width >= 560.0 { 190.0 } else { 0.0 };
    let text_x = photo.right() + 12.0;
    let name_w = rect.right() - PAD - PLAY - 12.0 - right_w - text_x;
    let painter = ui.painter();
    let name = widgets::line(painter, &a.name, size::BODY_L, weight::SEMIBOLD, theme::TEXT, name_w);
    let subs = widgets::line(
        painter,
        &subscribers_label(&a.subtitle),
        size::SMALL,
        weight::REGULAR,
        theme::MUTED,
        name_w,
    );
    let gap = 2.0;
    let y = rect.center().y - (name.size().y + gap + subs.size().y) / 2.0;
    let name_h = name.size().y;
    painter.galley(egui::pos2(text_x, y), name, theme::TEXT);
    painter.galley(egui::pos2(text_x, y + name_h + gap), subs, theme::MUTED);
    if right_w > 0.0 {
        let last = last.unwrap_or("Pas encore écouté");
        let g = widgets::line(painter, last, size::SMALL, weight::REGULAR, theme::MUTED, right_w);
        let x = play_center.x - PLAY / 2.0 - 12.0 - g.size().x;
        painter.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, theme::MUTED);
    }

    let mut play_clicked = false;
    if t > 0.0 {
        let play_rect = egui::Rect::from_center_size(play_center, Vec2::splat(PLAY));
        let play = ui.interact(play_rect, play_id, egui::Sense::click());
        kit::named(&play, &format!("Lire {}", a.name));
        kit::focus_ring(ui, &play, play_rect.expand(1.0), (PLAY / 2.0) as u8 + 1);
        let painter = ui.painter();
        let fill =
            if play.hovered() { widgets::mix(theme::ACCENT, Color32::WHITE, 0.15) } else { theme::ACCENT };
        painter.circle_filled(play_center, PLAY / 2.0, fill.gamma_multiply(t));
        painter.text(
            play_center,
            egui::Align2::CENTER_CENTER,
            theme::icon::PLAY,
            egui::FontId::new(16.0, egui::FontFamily::Name(theme::ICON_FILL_FAMILY.into())),
            theme::ON_ACCENT.gamma_multiply(t),
        );
        play_clicked = play.on_hover_text("Lire").clicked();
    }
    if play_clicked {
        actions.push(Action::PlayCollection(Collection::Artist(a.clone())));
    } else if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        actions.push(Action::OpenArtist(a.clone()));
    }
}

/// « 7.24M » → « 7.24M abonnés » ; un texte déjà complet est gardé tel quel.
pub fn subscribers_label(s: &str) -> String {
    let s = s.trim();
    let is_count = |c: char| c.is_ascii_digit() || ".,KMBkmb \u{a0}\u{202f}".contains(c);
    if s.is_empty() {
        "Artiste".to_string()
    } else if s.chars().all(is_count) {
        format!("{s} abonnés")
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::subscribers_label as l;

    #[test]
    fn subscribers() {
        assert_eq!(l("7.24M"), "7.24M abonnés");
        assert_eq!(l("1,2\u{a0}M"), "1,2\u{a0}M abonnés");
        assert_eq!(l("7.24M subscribers"), "7.24M subscribers");
        assert_eq!(l(""), "Artiste");
    }
}
