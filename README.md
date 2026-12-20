<div align="center">

<img src="assets/icon-256.png" alt="My Music" width="128" height="128">

# My Music

**Un client YouTube Music léger, rapide et natif, écrit en Rust.**

Ta musique, tes playlists, tes titres aimés, sans garder un navigateur de 1 Go ouvert.

<!-- Statut du projet -->
[![CI](https://img.shields.io/github/actions/workflow/status/RedSnoww12/my-music/ci.yml?branch=main&style=for-the-badge&logo=githubactions&logoColor=white&label=CI)](https://github.com/RedSnoww12/my-music/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/RedSnoww12/my-music?style=for-the-badge&logo=github&color=8b5cf6&include_prereleases)](https://github.com/RedSnoww12/my-music/releases/latest)
[![Téléchargements](https://img.shields.io/github/downloads/RedSnoww12/my-music/total?style=for-the-badge&logo=download&color=22c55e&label=t%C3%A9l%C3%A9chargements)](https://github.com/RedSnoww12/my-music/releases)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-blue?style=for-the-badge)](LICENSE)

<!-- Technologies -->
[![Rust](https://img.shields.io/badge/Rust-2024-dea584?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![egui](https://img.shields.io/badge/UI-egui%200.38-ff6b6b?style=flat-square)](https://github.com/emilk/egui)
[![rodio](https://img.shields.io/badge/audio-rodio%20%2B%20symphonia-f59e0b?style=flat-square)](https://github.com/RustAudio/rodio)
[![tokio](https://img.shields.io/badge/async-tokio-463f3f?style=flat-square)](https://tokio.rs)
[![RAM](https://img.shields.io/badge/RAM-~120%20Mo-10b981?style=flat-square)](#-pourquoi)
[![Unsafe](https://img.shields.io/badge/rustls-no%20OpenSSL-informational?style=flat-square)](https://github.com/rustls/rustls)

<!-- Plateformes -->
[![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6?style=flat-square&logo=windows11&logoColor=white)](#-installation)
[![Ubuntu](https://img.shields.io/badge/Ubuntu-22.04%2B-E95420?style=flat-square&logo=ubuntu&logoColor=white)](#-installation)
[![macOS](https://img.shields.io/badge/macOS-Intel%20%7C%20Apple%20Silicon-000000?style=flat-square&logo=apple&logoColor=white)](#-installation)

<!-- Communauté -->
[![Stars](https://img.shields.io/github/stars/RedSnoww12/my-music?style=social)](https://github.com/RedSnoww12/my-music/stargazers)
[![Issues](https://img.shields.io/github/issues/RedSnoww12/my-music?style=flat-square&logo=github)](https://github.com/RedSnoww12/my-music/issues)
[![Dernier commit](https://img.shields.io/github/last-commit/RedSnoww12/my-music?style=flat-square&label=dernier%20commit)](https://github.com/RedSnoww12/my-music/commits/main)
[![PRs bienvenues](https://img.shields.io/badge/PRs-bienvenues-brightgreen?style=flat-square)](https://github.com/RedSnoww12/my-music/pulls)
[![Discussions](https://img.shields.io/github/discussions/RedSnoww12/my-music?style=flat-square&logo=github&label=discussions)](https://github.com/RedSnoww12/my-music/discussions)
[![Conventional Commits](https://img.shields.io/badge/Conventional%20Commits-1.0.0-FE5196?style=flat-square&logo=conventionalcommits&logoColor=white)](https://www.conventionalcommits.org/fr/v1.0.0/)

[Installation](#-installation) ·
[Connexion](#-connexion) ·
[Fonctionnalités](#-fonctionnalités) ·
[Aperçu](#-aperçu) ·
[Compiler](#%EF%B8%8F-compiler) ·
[Architecture](#-architecture) ·
[FAQ](#-faq)

</div>

---

## 💡 Pourquoi ?

Écouter YouTube Music dans un navigateur, c'est **environ 1 Go de RAM** pour un
simple lecteur. *My Music* fait la même chose dans une petite application
native : une fenêtre egui, un moteur audio Rust, et rien d'autre.

| | Navigateur + music.youtube.com | **My Music** |
|---|---|---|
| RAM | ~1 Go | **~90 à 125 Mo** selon l'écran (budget < 150 Mo) |
| CPU au repos | onglet actif, animations | **~0 %** (redessin seulement quand il se passe quelque chose) |
| Démarrage | navigateur + page web | **instantané** |
| Touches média / barre système | selon le navigateur | **natif** sur les 3 systèmes |

## ✨ Fonctionnalités

- 🔎 **Recherche** : titres, albums, playlists, vidéos
- 📚 **Ta bibliothèque** : playlists et titres aimés, avec les **comptes de marque** (plusieurs chaînes)
- ▶️ **Lecture** : seek, volume, précédent / suivant, préchargement du titre suivant
- 📜 **File d'attente** : aléatoire, répétition (tout / un titre), réordonnancement
- 🔊 **Mode hologramme** au choix dans « En lecture » : la pochette suit le rythme du son
- 🕺 **Avatar danseur** à personnaliser, au choix : il danse en rythme, seul ou à trois
- 🎤 **Paroles** du titre en cours, dans « En lecture »
- 📻 **Radio automatique** : la musique continue avec des titres similaires
- ❤️ **J'aime**, **playlists** (créer, renommer, supprimer, ajouter ou retirer des titres), synchronisés avec ton compte
- 🕘 **Historique** YouTube Music tenu à jour (désactivable)
- ⌨️ **Touches média** et contrôles du système (SMTC Windows, MPRIS Linux, Centre de contrôle macOS)
- 🧷 **Icône dans la barre système** : fermer la fenêtre ne coupe pas la musique
- 🔐 **Cookies chiffrés** (ChaCha20-Poly1305, clé dans le trousseau du système)
- 💼 **Mode portable** : un dossier `data/` à côté de l'exécutable et tout reste sur la clé USB

## 📸 Aperçu

| Accueil | Album ou playlist |
|---|---|
| ![Accueil : reprise de la lecture, raccourcis et écoutés récemment](assets/screenshots/accueil.jpg) | ![Page d'un album avec sa pochette, ses boutons de lecture et la liste des titres](assets/screenshots/album.jpg) |
| **En lecture** | **Le menu « ⋯ » du lecteur** |
| ![Vue « En lecture » en plein écran avec la pochette et les titres à suivre](assets/screenshots/en-lecture.jpg) | ![File d'attente à droite et menu du lecteur : radio, minuterie, artiste, album, playlists](assets/screenshots/menu.jpg) |

**Mode hologramme** (bouton en haut à droite de « En lecture », ou dans les réglages) :

![Mode hologramme : la pochette projetée par un haut-parleur posé sur l'eau, les titres voisins de chaque côté](assets/screenshots/hologramme.jpg)

**Avatar danseur** (bouton à côté, ou dans les réglages) :

![Avatar danseur : trois personnages sur scène, et le panneau pour choisir corps, rendu, peau et coiffure](assets/screenshots/avatar.jpg)

## 📦 Installation

Télécharge la dernière version sur la page [**Releases**](https://github.com/RedSnoww12/my-music/releases/latest).

| Système | Fichier | Remarque |
|---|---|---|
| 🪟 Windows | `my-music-portable.exe` ou installeur `.exe` | aucune installation nécessaire pour la version portable |
| 🐧 Ubuntu / Debian | `.deb` ou `.AppImage` | `sudo apt install ./my-music_*.deb` |
| 🍎 macOS | `.dmg` | app non signée : au premier lancement, clic droit → **Ouvrir** |

### Moteur audio : yt-dlp

YouTube protège ses flux audio (signatures, PO tokens, défis JavaScript), et
aucune bibliothèque Rust ne sait les passer aujourd'hui. L'app s'appuie donc
sur [**yt-dlp**](https://github.com/yt-dlp/yt-dlp) (avec [Deno](https://deno.com))
pour récupérer l'audio ; tout le reste (interface, bibliothèque, lecteur) est en Rust.

**Rien à préparer** : s'il en manque un, l'app propose de les installer (70 à 85 Mo). Elle télécharge
les fichiers officiels depuis GitHub, vérifie leur empreinte SHA-256 et les range dans son propre
dossier. Elle met ensuite son yt-dlp à jour toute seule au démarrage, sauf si « Mises à jour » est
désactivé dans les réglages.

Tu peux aussi les installer toi-même, l'app utilisera alors les tiens :

```sh
# Windows
winget install yt-dlp.yt-dlp DenoLand.Deno
# macOS
brew install yt-dlp deno
# Ubuntu
pipx install yt-dlp && curl -fsSL https://deno.land/install.sh | sh
```

Si YouTube change ses protections, mets alors yt-dlp à jour de la même façon, sans attendre une
nouvelle version de l'app.
Sans yt-dlp, l'app essaie un extracteur 100 % Rust, souvent bloqué par YouTube.

### 🏷️ Versions

Chaque version est publiée automatiquement sur la page
[Releases](https://github.com/RedSnoww12/my-music/releases), avec ses paquets pour les 3 systèmes :
tu peux installer **n'importe quelle version**, pas seulement la dernière. Le détail des changements
est dans le [CHANGELOG](CHANGELOG.md).

Les numéros suivent [SemVer](https://semver.org/lang/fr/) et sont calculés à partir des commits :
`fix` → `0.1.1`, `feat` → `0.2.0`, changement incompatible (`feat!`) → version majeure.

**Mettre à jour** : au démarrage, l'app vérifie sur GitHub si une version plus récente existe et
l'annonce dans le menu de gauche (désactivable dans Réglages). Avec l'installeur Windows, l'exe
portable ou l'AppImage, le bouton **« Mettre à jour et redémarrer »** télécharge la nouvelle version,
vérifie son intégrité (SHA-256), l'installe et relance l'app en gardant tes réglages, ta connexion et
ta file d'attente. Rien ne s'installe sans ce clic. Pour le `.deb` et le `.dmg`, le bouton « Voir la
nouvelle version » ouvre la page de la release : installe le nouveau paquet à la main.

## 🔑 Connexion

**Sous Windows** : clique sur **« Se connecter avec Google »** et connecte-toi dans la fenêtre qui
s'ouvre. Elle se ferme toute seule une fois la connexion faite.

**Sous Linux et macOS**, ou avec « Importer des cookies à la place » :

1. Ouvre une **fenêtre de navigation privée** et connecte-toi sur music.youtube.com.
2. Exporte les cookies avec l'extension « Get cookies.txt LOCALLY », ou copie
   l'en-tête `Cookie` d'une requête (F12 → Réseau).
3. Importe-les dans l'app, puis ferme la fenêtre privée (pour que Google ne renouvelle pas les cookies).

> [!TIP]
> Les **comptes de marque** (plusieurs chaînes sur un même compte Google) sont
> détectés automatiquement : l'app affiche la bibliothèque de la chaîne active.

## ⌨️ Raccourcis

| Touche | Action |
|---|---|
| <kbd>Espace</kbd> | lecture / pause |
| <kbd>←</kbd> / <kbd>→</kbd> | reculer / avancer de 10 s |
| <kbd>Ctrl</kbd> + <kbd>←</kbd> / <kbd>→</kbd> | titre précédent / suivant |
| <kbd>↑</kbd> / <kbd>↓</kbd> | monter / baisser le volume de 5 % |
| <kbd>M</kbd> | couper / rétablir le son |
| <kbd>Alt</kbd> + <kbd>←</kbd> / <kbd>→</kbd> ou boutons latéraux de la souris | page précédente / suivante |
| touches média | lecture, pause, suivant, précédent |

## 🛠️ Compiler

Prérequis : [Rust](https://rustup.rs) stable (édition 2024).

```sh
git clone https://github.com/RedSnoww12/my-music.git
cd my-music
cargo run --release
```

```sh
cargo test                                   # tests unitaires
cargo test real_fetch -- --ignored --nocapture   # test réseau réel (yt-dlp requis)
```

Ubuntu : `sudo apt install libasound2-dev libdbus-1-dev pkg-config` avant de compiler.

Les paquets (`.exe`, `.deb`, `.AppImage`, `.dmg`) sont produits par
[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) dans la CI
GitHub Actions à chaque nouvelle version (voir [Versions](#-versions)).

## 🧩 Architecture

```
src/
├── main.rs          démarrage : runtime tokio + fenêtre eframe (glow)
├── app.rs           état de l'interface, navigation, messages (connexion dans app/)
├── ui/              vues egui : un fichier par écran, thème, composants
├── api/             YouTube Music (InnerTube via ytmapi-rs) → nos modèles
├── stream.rs        récupération de l'audio (yt-dlp, secours Rust)
├── player/          thread lecteur : rodio, file d'attente, radio, cache
├── platform/        touches média (souvlaki), icône système (tray-icon / ksni),
│                    notifications, programmes externes, dossiers
├── liked.rs         titres aimés : cœur immédiat, retour arrière en cas d'erreur
├── artists.rs       artistes suivis : recherche, tri, dernière écoute
├── search.rs        recherche : texte, suggestions, résultats
├── lyrics.rs        paroles du titre en cours
├── history.rs       playlists, albums et artistes écoutés récemment
├── search_history.rs  recherches récentes
├── session.rs       dernière session : file, titre et position à reprendre
├── config.rs        réglages enregistrés
├── update.rs        mises à jour : vérification et installation (état dans update/)
├── auth.rs          import et chiffrement des cookies
├── signin.rs        fenêtre « Se connecter avec Google » (Windows, processus à part)
├── logs.rs          journal : sortie d'erreur et fichier my-music.log
├── error.rs         erreur partagée par les tâches, le lecteur et l'interface
└── paths.rs         dossier de données (standard ou portable)
```

Un clic suit toujours le même trajet :

```
clic → Action → App::apply → Command → thread lecteur → PlayerState → vue
                    └→ tâche réseau → UiMsg → App::handle_msg
```

L'interface n'est qu'une vue : la lecture tourne dans un thread séparé, si bien
que les touches média et l'icône système fonctionnent même fenêtre cachée.

## ❓ FAQ

<details>
<summary><b>Pourquoi pas 100 % Rust ?</b></summary>

Fin 2026, YouTube exige des PO tokens et l'exécution de son JavaScript pour
fournir l'audio. Les extracteurs Rust testés (rusty_ytdl, rustypipe) sont
bloqués (erreur 403 ou déchiffrement cassé). yt-dlp est maintenu
quotidiennement et ne tourne que quelques secondes par titre.
</details>

<details>
<summary><b>Est-ce officiel ?</b></summary>

Non. L'app utilise l'API interne de YouTube Music, comme yt-dlp ou NewPipe.
Usage personnel uniquement ; elle n'est ni affiliée ni approuvée par YouTube ou Google.
</details>

<details>
<summary><b>Mes cookies sont-ils en sécurité ?</b></summary>

Ils sont chiffrés sur le disque, la clé est dans le trousseau du système
(Gestionnaire d'identifiants Windows, Trousseau macOS, Secret Service Linux),
et ils ne sont envoyés qu'à YouTube. Bouton « Se déconnecter » dans les réglages.

La fenêtre « Se connecter avec Google » montre la vraie page de Google : ton mot de passe n'est ni lu
ni gardé par l'app. Pour que la connexion dure, la protection qui lie une session à un seul navigateur
y est désactivée : comme avec des cookies exportés, quelqu'un qui volerait ces cookies pourrait s'en
servir ailleurs.
</details>

## 🤝 Contribuer

Les contributions sont les bienvenues ! Tout est expliqué dans le **[guide de contribution](CONTRIBUTING.md)** :
signaler un bug, labels et cycle de vie des issues, environnement de développement, pull requests,
CI et releases.

En bref :

- 💬 Questions, idées à discuter, retours : les [**Discussions**](https://github.com/RedSnoww12/my-music/discussions).
- 🐛 Bug reproductible ou fonctionnalité précise : les [formulaires d'issue](https://github.com/RedSnoww12/my-music/issues/new/choose) ;
  failles de sécurité [en privé](https://github.com/RedSnoww12/my-music/security/advisories/new).
- 🛠️ Après le clone : `make setup` (hooks git), puis `make check` avant chaque PR.
- 🔀 Fork → branche `<type>/<sujet>` → PR vers `main` avec un titre [Conventional Commits](https://www.conventionalcommits.org/fr/v1.0.0/)
  (≤ 72 caractères), fusionnée en squash.
- 🌱 Pour commencer : les issues [`good first issue`](https://github.com/RedSnoww12/my-music/labels/good%20first%20issue).

## 📄 Licence

[MIT](LICENSE). Contient une copie modifiée de
[ytmapi-rs](https://github.com/nick42d/youtui) (MIT), voir [vendor/ytmapi-rs/PATCH.md](vendor/ytmapi-rs/PATCH.md).

<div align="center">

Fait avec 🦀 et ☕ — si l'app te plaît, laisse une ⭐ !

</div>
