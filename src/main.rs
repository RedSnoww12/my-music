//! My Music — client YouTube Music léger et natif, en Rust.
//!
//! Architecture :
//! - `app` / `ui`   : interface egui (simple vue de l'état) ;
//! - `player`       : thread contrôleur (audio rodio, file d'attente, radio) ;
//! - `api`          : YouTube Music via ytmapi-rs (cookies du navigateur) ;
//! - `stream`       : extraction et téléchargement de l'audio ;
//! - `platform`     : touches média, icône système, icône de l'app.

// Pas de console noire derrière la fenêtre sous Windows (en version release).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod api;
mod app;
mod artists;
mod auth;
mod config;
mod error;
mod history;
mod liked;
mod lyrics;
mod paths;
mod platform;
mod player;
mod search;
mod search_history;
mod session;
mod signin;
mod stream;
mod ui;
mod update;

use std::sync::Arc;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn,my_music=info")).init();
    if signin::run_if_requested() {
        return Ok(());
    }

    let data_dir = paths::data_dir();
    let config = config::Config::load(&data_dir);

    // Deux threads suffisent pour le réseau : on reste sobre en mémoire.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("net")
        .enable_all()
        .build()
        .expect("runtime tokio");
    let rt = runtime.handle().clone();

    let icon_size = 64;
    let icon = egui::IconData { rgba: platform::icon::rgba(icon_size), width: icon_size, height: icon_size };
    let viewport = egui::ViewportBuilder::default()
        .with_title("My Music")
        .with_app_id("my-music")
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([780.0, 500.0])
        .with_icon(Arc::new(icon));
    // La barre de titre est dessinée par l'app (`ui::title_bar`) : sous macOS on
    // garde les feux tricolores natifs sur une barre transparente, ailleurs la
    // fenêtre n'a plus de cadre du tout.
    let viewport = if ui::title_bar::NATIVE_CONTROLS {
        viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    } else {
        viewport.with_decorations(false)
    };
    let options = eframe::NativeOptions { viewport, ..Default::default() };

    let result = eframe::run_native(
        "My Music",
        options,
        Box::new(move |cc| {
            let (ui_tx, ui_rx) = crossbeam_channel::unbounded();
            let (media_tx, media_rx) = crossbeam_channel::unbounded();
            let (notify_tx, notify_rx) = crossbeam_channel::unbounded();
            let (discord_tx, discord_rx) = crossbeam_channel::unbounded();
            let ctx = cc.egui_ctx.clone();
            let player = player::spawn(
                player::SpawnArgs {
                    rt: rt.clone(),
                    config,
                    data_dir: data_dir.clone(),
                    notify: Box::new(move || ctx.request_repaint()),
                },
                vec![media_tx, notify_tx, discord_tx],
            );
            platform::notify::start(notify_rx, player.state.clone(), rt.clone());
            platform::discord::start(discord_rx, player.state.clone());
            Ok(Box::new(app::App::new(cc, rt, data_dir, player, ui_tx, ui_rx, media_rx)))
        }),
    );
    drop(runtime);
    result
}
