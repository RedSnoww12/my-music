//! Mémoire des pochettes. egui garde chaque image jusqu'à ce qu'on l'oublie :
//! ici, celles qui ne sont plus à l'écran partent de la plus ancienne à la
//! plus récente, au-delà d'un budget.
//!
//! Deux étages : la texture, lourde, puis le fichier téléchargé, environ dix
//! fois plus petit. Revenir sur une page ne retélécharge donc presque rien.

use egui::load::{SizedTexture, TexturePoll};
use egui::{Context, Vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Textures gardées hors de l'écran, en octets (environ 140 petites pochettes).
const TEXTURES: usize = 8 << 20;
/// Fichiers gardés hors de l'écran, comptés en octets une fois décodés : 5 Mo
/// environ dans la réalité.
const FILES: usize = 48 << 20;
/// Poids d'une image pas encore décodée : une petite pochette, 120 × 120.
const UNKNOWN: usize = 120 * 120 * 4;

struct Cover {
    /// Dernière passe d'affichage qui l'a demandée.
    used: u64,
    bytes: usize,
    texture: bool,
    failed: bool,
}

#[derive(Default)]
struct Covers(HashMap<String, Cover>);

type Shared = Arc<Mutex<Covers>>;

fn shared(ctx: &Context) -> Shared {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Shared>(egui::Id::unique("covers")).clone())
}

/// Note que l'image `url` sert à cette passe.
pub fn touch(ctx: &Context, url: &str) {
    let used = ctx.cumulative_pass_nr();
    let covers = shared(ctx);
    let mut covers = covers.lock().unwrap_or_else(|p| p.into_inner());
    match covers.0.get_mut(url) {
        Some(c) => c.used = used,
        None => {
            let c = Cover { used, bytes: UNKNOWN, texture: false, failed: false };
            covers.0.insert(url.to_owned(), c);
        }
    }
}

/// Texture de l'image `url`, si elle est prête. Lance le téléchargement sinon.
pub fn load(ctx: &Context, url: &str, size: f32) -> Option<SizedTexture> {
    touch(ctx, url);
    let loaded = egui::Image::new(url.to_owned()).load_for_size(ctx, Vec2::splat(size));
    let covers = shared(ctx);
    let mut covers = covers.lock().unwrap_or_else(|p| p.into_inner());
    let cover = covers.0.get_mut(url)?;
    cover.failed = loaded.is_err();
    let Ok(TexturePoll::Ready { texture }) = loaded else { return None };
    if !cover.texture {
        cover.texture = true;
        cover.bytes = (texture.size.x * texture.size.y) as usize * 4;
        // L'image décodée ferait double emploi avec la texture.
        for loader in ctx.loaders().image.lock().iter() {
            loader.forget(url);
        }
    }
    Some(texture)
}

/// À la fin de chaque passe : libère ce qui dépasse le budget.
pub fn trim(ctx: &Context) {
    let covers = shared(ctx);
    let mut covers = covers.lock().unwrap_or_else(|p| p.into_inner());
    let (files, textures) = covers.trim(ctx.cumulative_pass_nr());
    for url in files {
        ctx.forget_image(&url);
    }
    for url in textures {
        for loader in ctx.loaders().texture.lock().iter() {
            loader.forget(&url);
        }
    }
}

impl Covers {
    /// Images à oublier en entier, puis celles dont seule la texture part.
    fn trim(&mut self, now: u64) -> (Vec<String>, Vec<String>) {
        let hidden = || self.0.iter().filter(|(_, c)| c.used < now);
        let total: usize = hidden().map(|(_, c)| c.bytes).sum();
        if total <= TEXTURES && !hidden().any(|(_, c)| c.failed) {
            return Default::default();
        }
        let mut recent: Vec<_> = hidden().map(|(url, c)| (c.used, url.clone())).collect();
        recent.sort_unstable_by(|a, b| b.cmp(a));
        let (mut files, mut textures) = (Vec::new(), Vec::new());
        let (mut file_bytes, mut texture_bytes) = (0, 0);
        for (_, url) in recent {
            let Some(c) = self.0.get_mut(&url) else { continue };
            file_bytes += c.bytes;
            // Un échec est oublié tout de suite : l'image sera redemandée.
            if c.failed || file_bytes > FILES {
                self.0.remove(&url);
                files.push(url);
            } else if c.texture {
                texture_bytes += c.bytes;
                if texture_bytes > TEXTURES {
                    c.texture = false;
                    textures.push(url);
                }
            }
        }
        (files, textures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::load::{Bytes, BytesLoadResult, BytesLoader, BytesPoll, LoadError};
    use std::time::{Duration, Instant};

    /// Réseau simulé : compte les téléchargements.
    #[derive(Default)]
    struct Network {
        files: Mutex<HashMap<String, Arc<[u8]>>>,
        downloads: Mutex<Vec<String>>,
    }

    impl BytesLoader for Network {
        fn id(&self) -> &str {
            "network"
        }
        fn load(&self, _: &Context, uri: &str) -> BytesLoadResult {
            if !uri.starts_with("test://") {
                return Err(LoadError::NotSupported);
            }
            let mut files = self.files.lock().unwrap();
            let bytes = files.entry(uri.to_owned()).or_insert_with(|| {
                self.downloads.lock().unwrap().push(uri.to_owned());
                let mut png = std::io::Cursor::new(Vec::new());
                image::RgbImage::new(512, 512).write_to(&mut png, image::ImageFormat::Png).unwrap();
                png.into_inner().into()
            });
            Ok(BytesPoll::Ready { size: None, bytes: Bytes::Shared(bytes.clone()), mime: None })
        }
        fn forget(&self, uri: &str) {
            self.files.lock().unwrap().remove(uri);
        }
        fn forget_all(&self) {
            self.files.lock().unwrap().clear();
        }
        fn byte_size(&self) -> usize {
            0
        }
    }

    /// Affiche `urls` jusqu'à ce que toutes soient prêtes.
    fn show(ctx: &Context, urls: &[String]) {
        let start = Instant::now();
        loop {
            let mut ready = 0;
            let mut out = ctx.run_ui(Default::default(), |ui| {
                ready = urls.iter().filter(|u| load(ui.ctx(), u, 40.0).is_some()).count();
                trim(ui.ctx());
            });
            out.textures_delta.clear();
            if ready == urls.len() {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "image jamais prête");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn memory(ctx: &Context) -> (usize, usize) {
        let loaders = ctx.loaders();
        let textures = loaders.texture.lock().iter().map(|l| l.byte_size()).sum();
        let images = loaders.image.lock().iter().map(|l| l.byte_size()).sum();
        (textures, images)
    }

    #[test]
    fn covers_survive_a_page_change_within_the_budget() {
        let ctx = Context::default();
        egui_extras::install_image_loaders(&ctx);
        let network = Arc::new(Network::default());
        ctx.add_bytes_loader(network.clone());
        let urls: Vec<String> = (0..70).map(|i| format!("test://{i}")).collect();
        let one = 512 * 512 * 4;

        show(&ctx, &urls[..4]);
        show(&ctx, &urls[4..5]);
        assert_eq!(memory(&ctx), (5 * one, 0), "textures gardées, images décodées libérées");
        show(&ctx, &urls[..4]);
        assert_eq!(network.downloads.lock().unwrap().len(), 5);

        // Long défilement : la mémoire reste bornée.
        for url in &urls {
            show(&ctx, std::slice::from_ref(url));
        }
        assert!(memory(&ctx).0 <= TEXTURES + one);
        assert!(network.files.lock().unwrap().len() <= FILES / one + 1);

        // Texture partie mais fichier gardé : rien n'est retéléchargé.
        network.downloads.lock().unwrap().clear();
        show(&ctx, &urls[40..41]);
        assert!(network.downloads.lock().unwrap().is_empty());
        show(&ctx, &urls[..1]);
        assert_eq!(*network.downloads.lock().unwrap(), ["test://0"]);
    }

    #[test]
    fn failed_cover_is_asked_again_once_hidden() {
        let cover = |used, failed| Cover { used, bytes: UNKNOWN, texture: false, failed };
        let mut covers = Covers::default();
        covers.0.insert("visible".into(), cover(2, true));
        covers.0.insert("cachée".into(), cover(1, true));
        covers.0.insert("en cours".into(), cover(1, false));
        assert_eq!(covers.trim(2), (vec!["cachée".to_owned()], vec![]));
        assert_eq!(covers.0.len(), 2);
    }
}
