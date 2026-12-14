//! Windows : intègre l'icône et le nom de l'app dans l'exe.
//!
//! Sans ressource d'icône, Windows affiche l'icône générique d'un programme dans
//! l'Explorateur, sur les raccourcis créés par l'installateur et dans la barre des
//! tâches (l'icône posée sur la fenêtre au lancement ne suffit pas). Le nom
//! (`FileDescription`) est celui du Gestionnaire des tâches.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico")
            .set("ProductName", "My Music")
            .set("FileDescription", "My Music")
            .set("OriginalFilename", "my-music.exe");
        res.compile().expect("ressources Windows (icône de l'exe)");
    }
}
