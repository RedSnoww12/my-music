//! Le panneau à côté de la scène : « Danse » et « Mon avatar ». Chaque choix se
//! voit tout de suite et s'enregistre avec les réglages.

use super::Avatar;
use super::figure::Figure;
use super::look::{
    Body, Bottom, CLOTHES, Dance, HAIRS, Hair, Hat, Look, Render, SKINS, Shoes, Size, Top, rgb,
};
use super::pose::{REST, STILL};
use super::render::{self, Camera};
use super::show::Style;
use super::space::{V3, v};
use crate::app::{Action, App};
use crate::player::Command;
use crate::ui::theme::{self, size, weight};
use crate::ui::{kit, widgets};
use egui::{Color32, ColorImage, Rect, Sense, Stroke, StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2};

/// Côté d'une vignette de coiffure, en points d'image.
const THUMB: usize = 144;
const GAP: f32 = 6.0;

#[derive(Default)]
pub struct Panel {
    pub open: bool,
    /// Onglet « Danse » plutôt que « Mon avatar ».
    dance: bool,
    /// Apparences précédentes, pour « Annuler ».
    past: Vec<Look>,
    /// Les coiffures, et l'apparence pour laquelle elles ont été dessinées.
    thumbs: Option<(Look, TextureHandle)>,
    dice: u64,
}

impl Panel {
    pub fn close(&mut self) {
        self.open = false;
        // Les vignettes ne servent plus : on rend leur mémoire.
        self.thumbs = None;
    }

    fn roll(&mut self, n: usize) -> usize {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        ((self.dice >> 16) % n.max(1) as u64) as usize
    }
}

pub fn draw(app: &mut App, ui: &mut Ui, rect: Rect, actions: &mut Vec<Action>) {
    let avatar = &mut app.avatar;
    ui.painter().rect_filled(rect, theme::RADIUS_XL, theme::SURFACE);
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(16.0)));
    ui.spacing_mut().item_spacing = vec2(GAP, GAP);
    tabs(&mut ui, &mut avatar.panel.dance);
    ui.add_space(6.0);
    let (look, dance) = (avatar.look, avatar.dance);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut ui, |ui| {
        ui.set_max_width(ui.available_width() - 8.0);
        if avatar.panel.dance {
            dancing(ui, &mut avatar.dance)
        } else {
            dressing(ui, avatar)
        }
        ui.add_space(12.0);
    });
    if avatar.look != look {
        avatar.dress();
        actions.push(Action::Player(Command::SetAvatarLook(avatar.look)));
    }
    if avatar.dance != dance {
        avatar.restyle(dance.style != avatar.dance.style);
        actions.push(Action::Player(Command::SetAvatarDance(avatar.dance)));
    }
}

fn tabs(ui: &mut Ui, dance: &mut bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::RADIUS_M, Color32::from_black_alpha(130));
    let half = vec2(rect.width() / 2.0 - 3.0, 40.0);
    for (i, label) in ["Danse", "Mon avatar"].into_iter().enumerate() {
        let on = *dance == (i == 0);
        let r = Rect::from_min_size(rect.min + vec2(3.0 + half.x * i as f32, 3.0), half);
        let response = ui.interact(r, ui.scope_id().with(("avatar_tab", i)), Sense::click());
        if option(ui, r, response, label, on, false) {
            *dance = i == 0;
        }
    }
}

fn dancing(ui: &mut Ui, dance: &mut Dance) {
    title(ui, "Danseurs");
    choices(ui, &[(false, "Seul"), (true, "À trois")], &mut dance.trio);
    title(ui, "Style");
    let mut all = vec![(None, "Selon le titre")];
    all.extend(Style::ALL.iter().map(|s| (Some(*s), s.name())));
    choices(ui, &all, &mut dance.style);
    hint(ui, "« Selon le titre » devine le style au tempo et aux basses.");
    title(ui, "Souplesse");
    let w = ui.available_width();
    let out = widgets::slider(ui, "Souplesse", dance.soft, w, theme::ACCENT, true);
    if let Some(to) = out.committed.or(out.dragging) {
        dance.soft = to;
    }
    hint(ui, "À gauche, des gestes nets. À droite, des gestes très souples.");
}

fn dressing(ui: &mut Ui, avatar: &mut Avatar) {
    let before = avatar.look;
    let (mut undo, mut look) = (false, before);
    ui.horizontal(|ui| {
        if widgets::button(ui, widgets::Kind::Primary, None, "Au hasard", true).clicked() {
            if avatar.panel.dice == 0 {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                avatar.panel.dice = now.map_or(1, |t| t.as_nanos() as u64) | 1;
            }
            look = look.random(|n| avatar.panel.roll(n));
        }
        let some = !avatar.panel.past.is_empty();
        undo = widgets::button(ui, widgets::Kind::Outline, None, "Annuler", some).clicked();
    });
    title(ui, "Corps");
    choices(ui, Body::CHOICES, &mut look.body);
    title(ui, "Silhouette");
    choices(ui, Size::CHOICES, &mut look.size);
    title(ui, "Rendu");
    choices(ui, Render::CHOICES, &mut look.render);
    hint(ui, look.render.hint());
    title(ui, "Peau");
    swatches(ui, "Peau", SKINS, &mut look.skin);
    title(ui, "Coiffure");
    hairs(ui, &mut avatar.panel, &mut look);
    title(ui, "Couleur des cheveux");
    swatches(ui, "Cheveux", HAIRS, &mut look.hair_color);
    title(ui, "Haut");
    choices(ui, Top::CHOICES, &mut look.top);
    swatches(ui, "Haut", CLOTHES, &mut look.top_color);
    title(ui, "Bas");
    choices(ui, Bottom::CHOICES, &mut look.bottom);
    swatches(ui, "Bas", CLOTHES, &mut look.bottom_color);
    title(ui, "Chaussures et couvre-chef");
    choices(ui, Shoes::CHOICES, &mut look.shoes);
    choices(ui, Hat::CHOICES, &mut look.hat);
    swatches(ui, "Chaussures et couvre-chef", CLOTHES, &mut look.shoe_color);
    title(ui, "Accessoires");
    ui.horizontal_wrapped(|ui| {
        for (label, on) in [("Casque", &mut look.headphones), ("Lunettes", &mut look.glasses)] {
            if chip(ui, label, *on) {
                *on = !*on;
            }
        }
    });
    if undo {
        look = avatar.panel.past.pop().unwrap_or(look);
    } else if look != before {
        if avatar.panel.past.len() == 50 {
            avatar.panel.past.remove(0);
        }
        avatar.panel.past.push(before);
    }
    avatar.look = look;
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(10.0);
    ui.label(theme::text(text, size::LABEL, weight::SEMIBOLD).color(theme::TEXT));
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(theme::text(text, size::SMALL, weight::REGULAR).color(theme::MUTED));
}

/// Une puce par choix ; celle qui est choisie est cerclée.
fn choices<T: Copy + PartialEq>(ui: &mut Ui, all: &[(T, &str)], value: &mut T) {
    ui.horizontal_wrapped(|ui| {
        for (item, label) in all {
            if chip(ui, label, *value == *item) {
                *value = *item;
            }
        }
    });
}

fn chip(ui: &mut Ui, label: &str, on: bool) -> bool {
    let w = kit::line(ui.painter(), label, size::BODY, weight::SEMIBOLD, theme::TEXT, 400.0).size().x;
    let (rect, response) = ui.allocate_exact_size(vec2(w + 24.0, 38.0), Sense::click());
    option(ui, rect, response, label, on, true)
}

/// Dessine un choix dans `rect` ; vrai s'il vient d'être cliqué.
fn option(ui: &Ui, rect: Rect, response: egui::Response, label: &str, on: bool, edge: bool) -> bool {
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    kit::named_choice(&response, egui::Role::Button, label, on);
    if ui.is_rect_visible(rect) {
        frame(ui, rect, &response, on, edge);
        let g = kit::line(ui.painter(), label, size::BODY, weight::SEMIBOLD, theme::TEXT, rect.width());
        ui.painter().galley(rect.center() - g.size() / 2.0, g, theme::TEXT);
    }
    response.clicked()
}

fn frame(ui: &Ui, rect: Rect, response: &egui::Response, on: bool, edge: bool) {
    let hover = kit::hover_t(ui, response);
    let rest = if on {
        theme::SELECTED
    } else if edge {
        Color32::from_white_alpha(12)
    } else {
        Color32::TRANSPARENT
    };
    let fill = kit::mix(rest, Color32::from_white_alpha(34), if on { 0.0 } else { hover });
    ui.painter().rect_filled(rect, theme::RADIUS_M, fill);
    if on && edge {
        let line = Stroke::new(1.0, theme::ACCENT);
        ui.painter().rect_stroke(rect, theme::RADIUS_M, line, StrokeKind::Inside);
    }
    kit::focus_ring(ui, response, rect, theme::RADIUS_M);
}

fn swatches(ui: &mut Ui, what: &str, all: &[(u32, &str)], value: &mut u8) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, (color, name)) in all.iter().enumerate() {
            let on = usize::from(*value) == i;
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::click());
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            kit::named_choice(&response, egui::Role::Button, &format!("{what} : {name}"), on);
            let [r, g, b] = rgb(*color).map(|c| c as u8);
            let grow = 13.5 + 1.5 * kit::hover_t(ui, &response);
            ui.painter().circle(
                rect.center(),
                grow,
                Color32::from_rgb(r, g, b),
                Stroke::new(1.0, Color32::from_white_alpha(45)),
            );
            if on {
                ui.painter().circle_stroke(rect.center(), 18.0, Stroke::new(1.5, theme::TEXT));
            }
            kit::focus_ring(ui, &response, rect, 19);
            if response.on_hover_text(*name).clicked() {
                *value = i as u8;
            }
        }
    });
}

/// Grille de coiffures, chacune dessinée avec la peau et les cheveux choisis.
fn hairs(ui: &mut Ui, panel: &mut Panel, look: &mut Look) {
    const COLUMNS: usize = 4;
    let key = Look { hair: Hair::Short, body: Body::Cartoon, hat: Hat::None, ..*look };
    let key = Look { headphones: false, glasses: false, size: Size::Medium, ..key };
    if panel.thumbs.as_ref().is_none_or(|(k, _)| *k != key) {
        let image = thumbs(key);
        let texture = match panel.thumbs.take() {
            Some((_, mut t)) => {
                t.set(image, egui::TextureOptions::LINEAR);
                t
            }
            None => ui.ctx().load_texture("avatar_hair", image, egui::TextureOptions::LINEAR),
        };
        panel.thumbs = Some((key, texture));
    }
    let Some((_, texture)) = &panel.thumbs else { return };
    let w = ((ui.available_width() - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32).floor();
    let count = Hair::CHOICES.len() as f32;
    for (row, items) in Hair::CHOICES.chunks(COLUMNS).enumerate() {
        ui.horizontal(|ui| {
            for (i, (hair, label)) in items.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(vec2(w, w * 0.8 + 22.0), Sense::click());
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                let on = look.hair == *hair;
                kit::named_choice(&response, egui::Role::Button, label, on);
                if response.clicked() {
                    look.hair = *hair;
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                frame(ui, rect, &response, on, true);
                let side = w * 0.8;
                let at = pos2(rect.center().x - side / 2.0, rect.top() + 2.0);
                let n = (row * COLUMNS + i) as f32;
                // Un point de marge : le voisin ne déborde pas.
                let edge = 1.0 / THUMB as f32;
                let uv = Rect::from_min_max(
                    pos2(edge, (n + edge) / count),
                    pos2(1.0 - edge, (n + 1.0 - edge) / count),
                );
                let image = Rect::from_min_size(at, Vec2::splat(side));
                ui.painter().image(texture.id(), image, uv, Color32::WHITE);
                let g = kit::line(ui.painter(), label, size::SMALL, weight::SEMIBOLD, theme::TEXT, w - 8.0);
                let y = rect.bottom() - g.size().y - 5.0;
                ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, y), g, theme::TEXT);
            }
        });
    }
}

/// Toutes les têtes, l'une sous l'autre.
fn thumbs(look: Look) -> ColorImage {
    let mut sheet = ColorImage::filled([THUMB, THUMB * Hair::CHOICES.len()], Color32::TRANSPARENT);
    let mut tmp = render::Scratch::default();
    for (n, (hair, _)) in Hair::CHOICES.iter().enumerate() {
        let mut figure = Figure::new(Look { hair: *hair, ..look });
        for _ in 0..14 {
            figure.pose(&REST, &STILL, (1.0, 0.04), 1.0);
        }
        let (skull, r) = figure.skull();
        let side = THUMB as f32;
        let cam = Camera {
            center: pos2(side / 2.0, side / 2.0),
            target: skull + v(0.0, 0.1 * r, 0.0),
            scale: side / 2.0 / (1.72 * r),
            far: 7.18 * r,
            yaw: 0.211,
            pitch: 0.078,
            soft: 1.0,
        };
        // Les gros carrés rendraient les vignettes illisibles.
        let render = if look.render == Render::Pixel { Render::Soft } else { look.render };
        let clip = Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(side));
        let shot = render::Shot { cam, dense: 1.0, fine: true, render, color: [165.0, 139.0, 255.0], clip };
        let Some((rect, image)) = render::shoot(&[(&figure, V3::default())], &shot, &mut tmp) else {
            continue;
        };
        let (x0, y0) = (rect.left() as usize, rect.top() as usize);
        for y in 0..image.height().min(THUMB - y0.min(THUMB)) {
            for x in 0..image.width().min(THUMB - x0.min(THUMB)) {
                sheet[(x0 + x, n * THUMB + y0 + y)] = image[(x, y)];
            }
        }
    }
    sheet
}
