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
            let bg = ((124.0 - 40.0 * t) as u8, (58.0 - 20.0 * t) as u8, (237.0 - 50.0 * t) as u8);
            let (r8, g8, b8) = if inside_triangle { (255, 255, 255) } else { bg };
            out.extend_from_slice(&[r8, g8, b8, (alpha * 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    /// Fichiers PNG de `assets/` (packaging Linux et macOS) et leur taille.
    const PNG_ASSETS: [(u32, &str); 3] = [(512, "icon.png"), (256, "icon-256.png"), (32, "icon-32.png")];
    /// Tailles de `assets/icon.ico` (exe Windows, raccourcis, barre des tâches),
    /// de la petite icône de titre à la grande vignette de l'Explorateur.
    const ICO_SIZES: [u32; 6] = [16, 24, 32, 48, 64, 256];

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets")
    }

    fn png(size: u32) -> Vec<u8> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(&super::rgba(size), size, size, image::ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    /// Fichier `.ico` dont chaque image est un PNG (format accepté depuis Windows Vista).
    fn ico(sizes: &[u32]) -> Vec<u8> {
        let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s)).collect();
        let count = u16::try_from(sizes.len()).unwrap();
        let mut out = Vec::new();
        // En-tête : réservé, type 1 (icône), nombre d'images.
        for v in [0, 1, count] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        let mut offset = 6 + 16 * sizes.len();
        for (&size, data) in sizes.iter().zip(&images) {
            // 0 signifie 256 pixels.
            let side = u8::try_from(size).unwrap_or(0);
            out.extend_from_slice(&[side, side, 0, 0]);
            out.extend_from_slice(&1u16.to_le_bytes()); // plans
            out.extend_from_slice(&32u16.to_le_bytes()); // bits par pixel
            out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
            out.extend_from_slice(&u32::try_from(offset).unwrap().to_le_bytes());
            offset += data.len();
        }
        for data in images {
            out.extend_from_slice(&data);
        }
        out
    }

    /// Lit un `.ico` : (côté, image PNG) pour chaque entrée.
    fn read_ico(bytes: &[u8]) -> Vec<(u32, &[u8])> {
        let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((u16_at(0), u16_at(2)), (0, 1), "en-tête d'icône invalide");
        (0..usize::from(u16_at(4)))
            .map(|n| {
                let e = 6 + 16 * n;
                let side = if bytes[e] == 0 { 256 } else { u32::from(bytes[e]) };
                assert_eq!(bytes[e], bytes[e + 1], "icône non carrée");
                let (len, at) = (u32_at(e + 8), u32_at(e + 12));
                (side, &bytes[at..at + len])
            })
            .collect()
    }

    /// Vérifie qu'une image encodée correspond pixel pour pixel au dessin.
    fn assert_matches_drawing(encoded: &[u8], size: u32, what: &str) {
        let img = image::load_from_memory(encoded).unwrap().to_rgba8();
        assert_eq!(img.dimensions(), (size, size), "{what} : mauvaise taille");
        assert!(
            img.as_raw() == &super::rgba(size),
            "{what} n'est plus à jour : `cargo test generate_icon_assets -- --ignored`"
        );
    }

    #[test]
    fn icon_has_right_size() {
        assert_eq!(super::rgba(32).len(), 32 * 32 * 4);
    }

    #[test]
    fn ico_round_trips() {
        let bytes = ico(&ICO_SIZES);
        let entries = read_ico(&bytes);
        assert_eq!(entries.iter().map(|(s, _)| *s).collect::<Vec<_>>(), ICO_SIZES);
        for (size, data) in entries {
            assert_matches_drawing(data, size, &format!("entrée {size} px"));
        }
    }

    /// L'icône intégrée à l'exe Windows (build.rs) existe, contient toutes les
    /// tailles et correspond au dessin.
    #[test]
    fn ico_asset_is_up_to_date() {
        let bytes = std::fs::read(assets().join("icon.ico")).expect("assets/icon.ico manquant");
        let entries = read_ico(&bytes);
        assert_eq!(entries.iter().map(|(s, _)| *s).collect::<Vec<_>>(), ICO_SIZES);
        for (size, data) in entries {
            assert_matches_drawing(data, size, &format!("assets/icon.ico ({size} px)"));
        }
    }

    #[test]
    fn png_assets_are_up_to_date() {
        for (size, name) in PNG_ASSETS {
            let bytes = std::fs::read(assets().join(name)).unwrap();
            assert_matches_drawing(&bytes, size, &format!("assets/{name}"));
        }
    }

    /// Génère les fichiers d'icône utilisés pour le packaging :
    /// `cargo test generate_icon_assets -- --ignored`
    #[test]
    #[ignore]
    fn generate_icon_assets() {
        let dir = assets();
        std::fs::create_dir_all(&dir).unwrap();
        for (size, name) in PNG_ASSETS {
            std::fs::write(dir.join(name), png(size)).unwrap();
        }
        std::fs::write(dir.join("icon.ico"), ico(&ICO_SIZES)).unwrap();
    }
}
