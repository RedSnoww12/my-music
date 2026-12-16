//! Barre de titre dessinée par l'app, à la place de celle du système.
//!
//! Elle a le fond de la fenêtre ([`theme::BG`]) : les panneaux arrondis
//! commencent juste en dessous, sans coupure. On y glisse pour déplacer la
//! fenêtre, un double-clic l'agrandit ou la restaure.
//!
//! Sous Windows et Linux la fenêtre n'a plus de cadre natif (voir `main.rs`) :
//! la barre porte les boutons Réduire / Agrandir / Fermer et [`resize_edges`]
//! rend les bords redimensionnables. Sous macOS la barre native est
//! transparente et garde ses feux tricolores : on ne dessine que le fond.

use super::theme;
use super::widgets::{hover_t, mix};
use egui::{
    Color32, CursorIcon, Id, Order, PointerButton, Rect, ResizeDirection, Sense, Stroke, Ui, ViewportCommand,
    pos2, vec2,
};

/// Hauteur de la barre.
pub const HEIGHT: f32 = 32.0;

/// La barre native est gardée (transparente) : pas de boutons à dessiner.
pub const NATIVE_CONTROLS: bool = cfg!(target_os = "macos");

/// Largeur d'un bouton de fenêtre (celle de Windows 11).
const BUTTON_W: f32 = 46.0;
/// Côté des glyphes des boutons.
const GLYPH: f32 = 10.0;
/// Fond du bouton Fermer survolé (rouge de Windows).
const CLOSE_HOVER: Color32 = Color32::from_rgb(196, 43, 28);
/// Épaisseur des bords de redimensionnement.
const EDGE: f32 = 5.0;
/// Côté des coins de redimensionnement : un peu plus larges que les bords pour
/// être faciles à attraper, sans trop mordre sur le bouton Fermer.
const CORNER: f32 = 8.0;

#[derive(Clone, Copy)]
enum Control {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Dessine la barre en haut de `ui`.
pub fn draw(ui: &mut Ui) {
    egui::Panel::top("title_bar")
        .exact_size(HEIGHT)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(theme::BG))
        .show(ui, |ui| {
            if NATIVE_CONTROLS {
                // macOS déplace et agrandit la fenêtre lui-même.
                return;
            }
            let rect = ui.max_rect();
            // La zone de glisser est posée avant les boutons : ceux-ci, ajoutés
            // après, passent devant pour le survol et le clic.
            let bar = ui.interact(rect, Id::unique("title_bar_drag"), Sense::CLICK | Sense::DRAG);
            let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            if bar.double_clicked() {
                ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            } else if bar.drag_started_by(PointerButton::Primary) {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }

            let controls = [
                Control::Minimize,
                if maximized { Control::Restore } else { Control::Maximize },
                Control::Close,
            ];
            let mut x = rect.right() - BUTTON_W * controls.len() as f32;
            for control in controls {
                let button = Rect::from_min_size(pos2(x, rect.top()), vec2(BUTTON_W, HEIGHT));
                if control_button(ui, button, control).clicked() {
                    let cmd = match control {
                        Control::Minimize => ViewportCommand::Minimized(true),
                        Control::Maximize => ViewportCommand::Maximized(true),
                        Control::Restore => ViewportCommand::Maximized(false),
                        // Même chemin que la croix native : `App::logic` cache
                        // la fenêtre si l'icône système est active.
                        Control::Close => ViewportCommand::Close,
                    };
                    ui.ctx().send_viewport_cmd(cmd);
                }
                x += BUTTON_W;
            }
        });
}

fn control_button(ui: &mut Ui, rect: Rect, control: Control) -> egui::Response {
    let (id, tip) = match control {
        Control::Minimize => ("minimize", "Réduire"),
        Control::Maximize => ("maximize", "Agrandir"),
        Control::Restore => ("restore", "Restaurer"),
        Control::Close => ("close", "Fermer"),
    };
    let response = ui.interact(rect, Id::unique("title_bar").with(id), Sense::click()).on_hover_text(tip);
    super::kit::named(&response, tip);
    let t = hover_t(ui, &response);
    let (fill, glyph) = match control {
        Control::Close => (CLOSE_HOVER, mix(theme::ICON, Color32::WHITE, t)),
        _ => (theme::SELECTED, mix(theme::MUTED, theme::TEXT, t)),
    };
    let painter = ui.painter();
    if t > 0.0 {
        painter.rect_filled(rect, 0, mix(Color32::TRANSPARENT, fill, t));
    }

    // Glyphes fins tracés à la main, comme ceux de Windows 11 : nets à toute
    // échelle, sans dépendre d'une police.
    let stroke = Stroke::new(1.0, glyph);
    let c = rect.center();
    let h = GLYPH / 2.0;
    match control {
        Control::Minimize => {
            painter.hline(c.x - h..=c.x + h, c.y, stroke);
        }
        Control::Maximize => {
            let r = Rect::from_center_size(c, vec2(GLYPH, GLYPH));
            painter.rect_stroke(r, 1, stroke, egui::StrokeKind::Inside);
        }
        Control::Restore => {
            let d = 2.0;
            let front = Rect::from_center_size(c + vec2(-d / 2.0, d / 2.0), vec2(GLYPH - d, GLYPH - d));
            painter.rect_stroke(front, 1, stroke, egui::StrokeKind::Inside);
            // Fenêtre de derrière : seuls ses bords haut et droit dépassent.
            let back = front.translate(vec2(d, -d));
            painter.hline(back.left() + d..=back.right(), back.top(), stroke);
            painter.vline(back.right(), back.top()..=back.bottom() - d, stroke);
        }
        Control::Close => {
            painter.line_segment([c + vec2(-h, -h), c + vec2(h, h)], stroke);
            painter.line_segment([c + vec2(-h, h), c + vec2(h, -h)], stroke);
        }
    }
    response
}

/// Bords et coins de la fenêtre qui la redimensionnent, faute de cadre natif.
///
/// Chaque zone est une petite `Area` au premier plan : elle passe devant les
/// widgets qu'elle recouvre. Rien sous macOS (cadre natif) ni quand la fenêtre
/// est agrandie ou en plein écran.
pub fn resize_edges(ctx: &egui::Context) {
    if NATIVE_CONTROLS {
        return;
    }
    let (maximized, fullscreen) =
        ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if maximized || fullscreen {
        return;
    }
    for (dir, rect) in edge_rects(ctx.content_rect()) {
        egui::Area::new(Id::unique("resize_edge").with(dir_name(dir)))
            .order(Order::Foreground)
            .fixed_pos(rect.min)
            .movable(false)
            .constrain(false)
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(rect.size(), Sense::DRAG);
                if response.hovered() || response.dragged() {
                    ui.ctx().set_cursor_icon(cursor(dir));
                }
                if response.drag_started_by(PointerButton::Primary) {
                    ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
                }
            });
    }
}

/// Zones de redimensionnement de la fenêtre `screen` : quatre bords et les
/// quatre coins carrés qui les séparent.
fn edge_rects(screen: Rect) -> [(ResizeDirection, Rect); 8] {
    let (l, r, t, b) = (screen.left(), screen.right(), screen.top(), screen.bottom());
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    [
        (ResizeDirection::North, rect(l + CORNER, t, r - CORNER, t + EDGE)),
        (ResizeDirection::South, rect(l + CORNER, b - EDGE, r - CORNER, b)),
        (ResizeDirection::West, rect(l, t + CORNER, l + EDGE, b - CORNER)),
        (ResizeDirection::East, rect(r - EDGE, t + CORNER, r, b - CORNER)),
        (ResizeDirection::NorthWest, rect(l, t, l + CORNER, t + CORNER)),
        (ResizeDirection::NorthEast, rect(r - CORNER, t, r, t + CORNER)),
        (ResizeDirection::SouthWest, rect(l, b - CORNER, l + CORNER, b)),
        (ResizeDirection::SouthEast, rect(r - CORNER, b - CORNER, r, b)),
    ]
}

fn dir_name(dir: ResizeDirection) -> &'static str {
    match dir {
        ResizeDirection::North => "n",
        ResizeDirection::South => "s",
        ResizeDirection::West => "w",
        ResizeDirection::East => "e",
        ResizeDirection::NorthWest => "nw",
        ResizeDirection::NorthEast => "ne",
        ResizeDirection::SouthWest => "sw",
        ResizeDirection::SouthEast => "se",
    }
}

fn cursor(dir: ResizeDirection) -> CursorIcon {
    match dir {
        ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
        ResizeDirection::West | ResizeDirection::East => CursorIcon::ResizeHorizontal,
        ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
        ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_stay_inside_the_window() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(1120.0, 740.0));
        for (dir, rect) in edge_rects(screen) {
            assert!(screen.contains_rect(rect), "{} déborde", dir_name(dir));
            assert!(rect.width() >= EDGE && rect.height() >= EDGE, "{} trop fin", dir_name(dir));
        }
    }

    #[test]
    fn corners_cover_the_window_corners() {
        let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));
        let rects = edge_rects(screen);
        let at = |p| rects.iter().find(|(_, r)| r.contains(p)).map(|(d, _)| dir_name(*d));
        assert_eq!(at(pos2(1.0, 1.0)), Some("nw"));
        assert_eq!(at(pos2(799.0, 1.0)), Some("ne"));
        assert_eq!(at(pos2(1.0, 599.0)), Some("sw"));
        assert_eq!(at(pos2(799.0, 599.0)), Some("se"));
        assert_eq!(at(pos2(400.0, 2.0)), Some("n"));
        assert_eq!(at(pos2(400.0, 300.0)), None);
    }
}
