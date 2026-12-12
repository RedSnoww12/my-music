//! Icône dans la zone de notification (Windows), la barre des menus (macOS)
//! ou la zone StatusNotifier (Linux, via `ksni`, sans GTK).
//!
//! Menu : Afficher, Lecture/Pause, Suivant, Précédent, Quitter.

use crate::player::Command;
use crossbeam_channel::Sender;
use std::sync::Arc;

pub type ShowFn = Arc<dyn Fn() + Send + Sync>;

/// Objet à garder en vie tant que l'icône doit rester affichée.
pub struct Tray {
    #[cfg(not(target_os = "linux"))]
    _icon: tray_icon::TrayIcon,
}

#[cfg(not(target_os = "linux"))]
pub fn start(player: Sender<Command>, show: ShowFn, _rt: &tokio::runtime::Handle) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show_item = MenuItem::new("Afficher", true, None);
    let toggle_item = MenuItem::new("Lecture / Pause", true, None);
    let next_item = MenuItem::new("Suivant", true, None);
    let prev_item = MenuItem::new("Précédent", true, None);
    let quit_item = MenuItem::new("Quitter", true, None);
    let menu = Menu::new();
    let appended = menu.append_items(&[
        &show_item,
        &PredefinedMenuItem::separator(),
        &toggle_item,
        &next_item,
        &prev_item,
        &PredefinedMenuItem::separator(),
        &quit_item,
    ]);
    if let Err(e) = appended {
        log::warn!("Menu de l'icône impossible : {e}");
        return None;
    }

    let ids = (
        show_item.id().clone(),
        toggle_item.id().clone(),
        next_item.id().clone(),
        prev_item.id().clone(),
        quit_item.id().clone(),
    );
    let (menu_player, menu_show) = (player.clone(), show.clone());
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        let id = event.id();
        if *id == ids.0 {
            menu_show();
        } else if *id == ids.1 {
            let _ = menu_player.send(Command::Toggle);
        } else if *id == ids.2 {
            let _ = menu_player.send(Command::Next);
        } else if *id == ids.3 {
            let _ = menu_player.send(Command::Prev);
        } else if *id == ids.4 {
            let _ = menu_player.send(Command::Quit);
        }
    })));

    // Clic gauche sur l'icône : afficher la fenêtre (Windows).
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            show();
        }
    }));

    let size = 32;
    let icon = tray_icon::Icon::from_rgba(super::icon::rgba(size), size, size).ok()?;
    let builder = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("My Music")
        .with_icon(icon);
    #[cfg(target_os = "windows")]
    let builder = builder.with_menu_on_left_click(false);
    match builder.build() {
        Ok(icon) => Some(Tray { _icon: icon }),
        Err(e) => {
            log::warn!("Icône système impossible : {e}");
            None
        }
    }
}

#[cfg(target_os = "linux")]
pub fn start(player: Sender<Command>, show: ShowFn, rt: &tokio::runtime::Handle) -> Option<Tray> {
    use ksni::TrayMethods;

    struct LinuxTray {
        player: Sender<Command>,
        show: ShowFn,
    }

    impl ksni::Tray for LinuxTray {
        fn id(&self) -> String {
            "my-music".into()
        }
        fn title(&self) -> String {
            "My Music".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            let size = 32;
            // ksni attend de l'ARGB32 (ordre réseau), on convertit depuis RGBA.
            let data = super::icon::rgba(size as u32)
                .chunks_exact(4)
                .flat_map(|p| [p[3], p[0], p[1], p[2]])
                .collect();
            vec![ksni::Icon { width: size, height: size, data }]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            (self.show)();
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            let item = |label: &str, f: fn(&mut LinuxTray)| -> ksni::MenuItem<Self> {
                StandardItem { label: label.into(), activate: Box::new(f), ..Default::default() }.into()
            };
            vec![
                item("Afficher", |t| (t.show)()),
                ksni::MenuItem::Separator,
                item("Lecture / Pause", |t| {
                    let _ = t.player.send(Command::Toggle);
                }),
                item("Suivant", |t| {
                    let _ = t.player.send(Command::Next);
                }),
                item("Précédent", |t| {
                    let _ = t.player.send(Command::Prev);
                }),
                ksni::MenuItem::Separator,
                item("Quitter", |t| {
                    let _ = t.player.send(Command::Quit);
                }),
            ]
        }
    }

    let tray = LinuxTray { player, show };
    rt.spawn(async move {
        match tray.spawn().await {
            // Le handle doit vivre aussi longtemps que l'application.
            Ok(handle) => std::mem::forget(handle),
            Err(e) => log::warn!("Icône système indisponible : {e}"),
        }
    });
    Some(Tray {})
}
