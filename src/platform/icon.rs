//! Icône de l'application dessinée par le code (pas de fichier à embarquer) :
//! un disque violet avec un triangle « lecture » blanc.

/// Image RGBA carrée de `size` pixels.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let (cx, cy, r) = (s / 2.0, s / 2.0, s / 2.0 - 0.5);
    // Triangle de lecture, légèrement décalé à droite pour paraître centré.
    let (ax, ay) = (s * 0.40, s * 0.30);
    let (bx, by) = (s * 0.40, s * 0.70);
    let (tx, ty) = (s * 0.72, s * 0.50);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            // Anticrénelage simple sur le bord du disque.
            let alpha = (r - d + 0.5).clamp(0.0, 1.0);
            let inside_triangle = {
                let sign = |x1: f32, y1: f32, x2: f32, y2: f32| (px - x2) * (y1 - y2) - (x1 - x2) * (py - y2);
                let d1 = sign(ax, ay, bx, by);
                let d2 = sign(bx, by, tx, ty);
                let d3 = sign(tx, ty, ax, ay);
                let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
                let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
                !(neg && pos)
            };
            // Dégradé violet (distinct du logo officiel de YouTube Music).
            let t = py / s;
            let bg = (
                (124.0 - 40.0 * t) as u8,
                (58.0 - 20.0 * t) as u8,
                (237.0 - 50.0 * t) as u8,
            );
            let (r8, g8, b8) = if inside_triangle { (255, 255, 255) } else { bg };
            out.extend_from_slice(&[r8, g8, b8, (alpha * 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn icon_has_right_size() {
        assert_eq!(super::rgba(32).len(), 32 * 32 * 4);
    }

    /// Génère les fichiers d'icône utilisés pour le packaging :
    /// `cargo test generate_icon_assets -- --ignored`
    #[test]
    #[ignore]
    fn generate_icon_assets() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        std::fs::create_dir_all(&dir).unwrap();
        for (size, name) in [(512, "icon.png"), (256, "icon-256.png"), (32, "icon-32.png")] {
            image::save_buffer(dir.join(name), &super::rgba(size), size, size, image::ColorType::Rgba8)
                .unwrap();
        }
    }
}
