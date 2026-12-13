//! Couleur dominante des pochettes, pour teinter le haut des pages
//! playlist, album et artiste.
//!
//! Les octets de l'image viennent du cache d'egui (la pochette est déjà
//! téléchargée pour l'affichage) ; le décodage, réduit à 32 × 32, se fait
//! hors de l'interface. Le résultat est gardé par URL : quelques octets.

use super::theme;
use egui::Color32;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Côté de l'image réduite analysée.
const SAMPLE: u32 = 32;

/// Couleurs déjà calculées, par URL. `None` : en cours, ou pas de couleur
/// nette (pochette en noir et blanc) ; on garde alors le violet du thème.
#[derive(Clone, Default)]
pub struct CoverColors {
    cache: Arc<Mutex<HashMap<String, Option<Color32>>>>,
}

impl CoverColors {
    /// Teinte de fond pour la pochette `url`, si elle est déjà connue.
    /// Lance le calcul la première fois que les octets sont disponibles.
    pub fn get(&self, ctx: &egui::Context, rt: &tokio::runtime::Handle, url: &str) -> Option<Color32> {
        let mut cache = self.cache.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(color) = cache.get(url) {
            return *color;
        }
        let Ok(egui::load::BytesPoll::Ready { bytes, .. }) = ctx.try_load_bytes(url) else {
            // Pas encore téléchargée : egui redessine quand elle arrive.
            return None;
        };
        let bytes: Arc<[u8]> = match bytes {
            egui::load::Bytes::Static(b) => b.into(),
            egui::load::Bytes::Shared(b) => b,
        };
        cache.insert(url.to_owned(), None);
        let (cache, ctx, url) = (self.cache.clone(), ctx.clone(), url.to_owned());
        rt.spawn_blocking(move || {
            let color = decode(&bytes).and_then(|px| dominant(&px)).and_then(background);
            cache.lock().unwrap_or_else(|p| p.into_inner()).insert(url, color);
            ctx.request_repaint();
        });
        None
    }
}

/// Pixels RVB de l'image réduite.
fn decode(bytes: &[u8]) -> Option<Vec<[u8; 3]>> {
    match image::load_from_memory(bytes) {
        Ok(img) => Some(img.thumbnail(SAMPLE, SAMPLE).to_rgb8().pixels().map(|p| p.0).collect()),
        Err(e) => {
            log::debug!("Pochette illisible pour la couleur dominante : {e}");
            None
        }
    }
}

/// Saturation et luminosité (modèle TSV), de 0 à 1.
fn sat_val([r, g, b]: [u8; 3]) -> (f32, f32) {
    let max = f32::from(r.max(g).max(b)) / 255.0;
    let min = f32::from(r.min(g).min(b)) / 255.0;
    let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
    (sat, max)
}

/// Couleur dominante : les pixels sont rangés dans 512 cases (3 bits par
/// canal), les couleurs vives comptent plus que les gris, le noir et le
/// blanc sont ignorés. Renvoie la moyenne de la case la plus lourde.
pub fn dominant(pixels: &[[u8; 3]]) -> Option<[u8; 3]> {
    let mut weight = [0.0f32; 512];
    let mut sum = [[0.0f32; 3]; 512];
    for &px in pixels {
        let (s, v) = sat_val(px);
        if v < 0.12 || (v > 0.92 && s < 0.12) {
            continue;
        }
        let [r, g, b] = px;
        let bin = usize::from(r >> 5) << 6 | usize::from(g >> 5) << 3 | usize::from(b >> 5);
        let w = 0.15 + s;
        weight[bin] += w;
        for (acc, c) in sum[bin].iter_mut().zip(px) {
            *acc += w * f32::from(c);
        }
    }
    let (bin, &w) = weight.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    if w <= 0.0 {
        return None;
    }
    Some(sum[bin].map(|c| (c / w).round() as u8))
}

/// Teinte de fond tirée de `rgb` : même couleur, assez sombre pour que le
/// texte secondaire reste lisible dessus (contraste ≥ 4,5:1). `None` pour
/// une couleur presque grise.
pub fn background(rgb: [u8; 3]) -> Option<Color32> {
    let (s, v) = sat_val(rgb);
    if s < 0.15 || v < 0.12 {
        return None;
    }
    let [r, g, b] = rgb.map(f32::from);
    let max = r.max(g).max(b);
    // Saturation adoucie, puis on assombrit jusqu'au contraste voulu.
    let soften = |c: f32| max - (max - c) * 0.8;
    let (r, g, b) = (soften(r) / max, soften(g) / max, soften(b) / max);
    let mut value = 0.5;
    loop {
        let to8 = |c: f32| (c * value * 255.0).round() as u8;
        let color = Color32::from_rgb(to8(r), to8(g), to8(b));
        if contrast(theme::MUTED, color) >= 4.8 || value <= 0.15 {
            return Some(color);
        }
        value -= 0.02;
    }
}

/// Rapport de contraste WCAG entre deux couleurs.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    fn lum(c: Color32) -> f32 {
        let ch = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vivid_color_wins_over_grey() {
        // 60 % de gris, 40 % de rouge : le rouge l'emporte.
        let mut px = vec![[120, 120, 120]; 60];
        px.extend(vec![[200, 30, 40]; 40]);
        assert_eq!(dominant(&px), Some([200, 30, 40]));
    }

    #[test]
    fn black_and_white_are_ignored() {
        let mut px = vec![[0, 0, 0]; 50];
        px.extend(vec![[255, 255, 255]; 40]);
        px.extend(vec![[30, 90, 200]; 10]);
        assert_eq!(dominant(&px), Some([30, 90, 200]));
        assert_eq!(dominant(&[[0, 0, 0], [255, 255, 255]]), None);
        assert_eq!(dominant(&[]), None);
    }

    #[test]
    fn background_keeps_text_readable() {
        for rgb in [[255, 230, 0], [200, 30, 40], [30, 90, 200], [40, 220, 120], [255, 120, 200]] {
            let bg = background(rgb).expect("couleur vive");
            assert!(contrast(theme::MUTED, bg) >= 4.5, "{rgb:?} → {bg:?}");
            // La teinte est gardée : le canal dominant reste dominant.
            let max = rgb.iter().position(|&c| c == *rgb.iter().max().unwrap_or(&0)).unwrap_or(0);
            let out = [bg.r(), bg.g(), bg.b()];
            assert_eq!(out[max], *out.iter().max().unwrap_or(&0), "{rgb:?} → {bg:?}");
        }
        // Gris et noir : on garde le violet du thème.
        assert_eq!(background([128, 128, 128]), None);
        assert_eq!(background([10, 5, 8]), None);
    }

    #[test]
    fn decodes_a_real_image() {
        let mut png = Vec::new();
        let img = image::RgbImage::from_pixel(64, 64, image::Rgb([20, 160, 90]));
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap_or_default();
        let px = decode(&png).expect("PNG valide");
        assert_eq!(px.len(), (SAMPLE * SAMPLE) as usize);
        assert_eq!(dominant(&px), Some([20, 160, 90]));
        assert!(decode(b"pas une image").is_none());
    }
}
