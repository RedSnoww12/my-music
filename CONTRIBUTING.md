# Contribuer à My Music

Merci de vouloir aider ! Que ce soit pour signaler un bug, proposer une idée, améliorer la doc ou
écrire du code, tout est bienvenu. Ce guide explique comment le projet fonctionne pour que ta
contribution arrive sur `main` sans friction.

**Sommaire**

1. [Signaler un bug, proposer une idée](#1-signaler-un-bug-proposer-une-idée)
2. [Le cycle de vie d'une issue (labels)](#2-le-cycle-de-vie-dune-issue-labels)
3. [Préparer son environnement](#3-préparer-son-environnement)
4. [Faire une pull request](#4-faire-une-pull-request)
5. [Ce que vérifie la CI](#5-ce-que-vérifie-la-ci)
6. [Relecture, merge et releases](#6-relecture-merge-et-releases)
7. [Règles de code](#7-règles-de-code)

> Reste bienveillant et constructif, dans les issues comme dans les revues.
> On parle du code, jamais des personnes.

---

## 1. Signaler un bug, proposer une idée

**Discussions ou issue ?**

- Les [**Discussions**](https://github.com/RedSnoww12/my-music/discussions) servent à **échanger** :
  - 🙏 [Q&A](https://github.com/RedSnoww12/my-music/discussions/categories/q-a) : une question sur l'installation, la connexion, l'utilisation ;
  - 💡 [Ideas](https://github.com/RedSnoww12/my-music/discussions/categories/ideas) : une idée encore floue, à discuter ;
  - 🙌 Show and tell, 💬 General : le reste.
- Les **issues** servent au **travail concret** : un bug reproductible ou une fonctionnalité précise.
  Une idée des Discussions qui fait consensus est convertie en issue.

Les issues passent par des [formulaires](https://github.com/RedSnoww12/my-music/issues/new/choose) :

| Formulaire | Pour | Labels ajoutés |
|---|---|---|
| 🐛 **Signaler un bug** | quelque chose ne marche pas | `type: bug`, `statut: à trier` |
| ✨ **Proposer une fonctionnalité** | une amélioration précise | `type: fonctionnalité`, `statut: à trier` |

Le titre commence par un préfixe entre crochets qui suit le label `type:` :
`[Bug]`, `[Feature]`, `[Amélioration]`, `[Maintenance]`, `[Sécurité]`, `[Doc]`.
`[Idée]` reste réservé aux cas exceptionnels : une proposition encore floue ou bloquée.

Avant d'ouvrir une issue, cherche si elle [n'existe pas déjà](https://github.com/RedSnoww12/my-music/issues?q=is%3Aissue).

> ⚠️ **Ne colle jamais tes cookies** (ni `cookie.txt`, `cookie.enc`, `key.bin`) dans une issue, une discussion,
> une PR ou un log. Ils donnent accès à ton compte Google.

🔒 **Faille de sécurité** (cookies, chiffrement…) : signale-la
[en privé](https://github.com/RedSnoww12/my-music/security/advisories/new), jamais dans une issue publique.

---

## 2. Le cycle de vie d'une issue (labels)

Les labels sont définis dans [`.github/labels.yml`](.github/labels.yml) et synchronisés
automatiquement : pour en ajouter ou en modifier un, fais une PR sur ce fichier.

### Statut : où en est l'issue ?

```
statut: à trier ──► statut: confirmé ──► statut: en cours ──► fermée par la PR
       │                                        │
       ├──► statut: besoin d'infos              └──► statut: bloqué
       └──► doublon / invalide / ne sera pas fait (fermée)
```

| Label | Signification |
|---|---|
| `statut: à trier` | nouvelle, pas encore examinée |
| `statut: besoin d'infos` | en attente d'une réponse de l'auteur |
| `statut: confirmé` | reproduite ou validée : on peut s'y mettre |
| `statut: en cours` | quelqu'un travaille dessus (commente pour la réserver) |
| `statut: bloqué` | dépend d'autre chose (ex. un changement côté YouTube) |
| `doublon`, `invalide`, `ne sera pas fait` | fermée, avec une explication |

### Type, domaine, système, priorité

| Catégorie | Labels |
|---|---|
| **Type** | `type: bug`, `type: fonctionnalité`, `type: amélioration`, `type: performance`, `type: documentation`, `type: question`, `type: maintenance`, `type: sécurité` |
| **Domaine** | `domaine: interface`, `domaine: lecteur`, `domaine: audio`, `domaine: api`, `domaine: système`, `domaine: ci`, `domaine: packaging`, `domaine: dépendances` |
| **Système** | `os: windows`, `os: linux`, `os: macos` |
| **Priorité** | `priorité: critique`, `priorité: haute`, `priorité: basse` |
| **Changement incompatible** | `breaking change` |

### Par où commencer ?

- [`good first issue`](https://github.com/RedSnoww12/my-music/labels/good%20first%20issue) : idéal pour une première contribution.
- [`help wanted`](https://github.com/RedSnoww12/my-music/labels/help%20wanted) : toute aide est la bienvenue.

Commente l'issue avant de commencer (« je m'en occupe ») pour éviter de travailler à deux sur la même chose.

---

## 3. Préparer son environnement

**Prérequis**

- [Rust](https://rustup.rs) stable (édition 2024) avec `rustfmt` et `clippy`.
- **Ubuntu** : `sudo apt install libasound2-dev libdbus-1-dev pkg-config`.
- **yt-dlp** et **Deno** pour la lecture audio (voir le [README](README.md#moteur-audio--yt-dlp)).
- `make` (facultatif) : sous Windows, `choco install make` ou `winget install GnuWin32.Make`.

**Installation**

```sh
# 1. Forke le dépôt sur GitHub, puis :
git clone https://github.com/<ton-compte>/my-music.git
cd my-music
git remote add upstream https://github.com/RedSnoww12/my-music.git

# 2. Active les hooks git (une seule fois)
make setup        # ou : git config core.hooksPath .githooks

# 3. Lance l'app et les tests
cargo run
make check        # format + clippy + tests, comme la CI
```

**Hooks git** (dans [`.githooks/`](.githooks)) :

| Hook | Quand | Vérifie |
|---|---|---|
| `pre-commit` | avant chaque commit | fichiers interdits (`cookie.txt`, clés, `data/`), secrets, fichiers > 5 Mo, `cargo fmt --check`, `cargo clippy -D warnings` |
| `commit-msg` | à l'écriture du message | format Conventional Commits, première ligne ≤ 72 caractères |
| `pre-push` | avant chaque push | `cargo test`, seulement si du code est poussé |

**Tests réseau réels** (facultatifs, jamais lancés par la CI) :

```sh
make test-real    # nécessite yt-dlp ; et cookie.txt à la racine pour les tests du compte
```

`cookie.txt` est ignoré par git **et** bloqué par le hook `pre-commit` : il ne peut pas partir dans un commit.

---

## 4. Faire une pull request

1. **Pars d'un `main` à jour** et crée une branche nommée `<type>/<sujet>` :
   ```sh
   git switch main && git pull upstream main
   git switch -c fix/pagination-playlists
   ```
2. **Code**, en petits commits. Leurs messages sont libres : seul le titre de la PR compte.
3. **Vérifie** : `make check`.
4. **Pousse** sur ton fork et ouvre une **PR vers `main`**. Le [modèle de PR](.github/pull_request_template.md)
   se remplit automatiquement : coche les cases, décris le changement, ajoute des captures si
   l'interface change.
5. **Lie l'issue** dans la description : `Closes #12` la fermera automatiquement au merge.

**Une PR = un sujet.** Une petite PR est relue plus vite qu'une grosse.

### Le titre de la PR

Il devient le **message du commit sur `main`** et la **ligne du CHANGELOG**. Il doit suivre
[Conventional Commits](https://www.conventionalcommits.org/fr/v1.0.0/) et tenir en **72 caractères** :

```
<type>(<portée optionnelle>): <description en minuscules, sans point final>
```

| Type | Usage | Effet sur la version |
|---|---|---|
| `feat` | nouvelle fonctionnalité | mineure (`0.1.0` → `0.2.0`) |
| `fix` | correction de bug | correctif (`0.1.0` → `0.1.1`) |
| `perf` | amélioration des performances | correctif |
| `refactor` | réorganisation sans changement de comportement | correctif |
| `docs` | documentation uniquement | aucun |
| `build` | dépendances, `Cargo.toml`, packaging | correctif |
| `test` | ajout ou correction de tests | aucun |
| `ci` | GitHub Actions, hooks | aucun |
| `style` | mise en forme | aucun |
| `chore` | maintenance diverse | aucun |

- **Portées courantes** : `player`, `ui`, `api`, `audio`, `auth`, `tray`, `media-keys`, `ci`, `release`.
- **Changement incompatible** : ajoute `!` (`feat!: …`) ou un pied `BREAKING CHANGE: …` dans la description.

Exemples : `feat(player): ajouter le fondu enchaîné`, `fix(api): corriger la pagination des playlists`,
`docs: expliquer l'installation sous Fedora`.

### Labels automatiques

À l'ouverture et à chaque modification, la PR reçoit :

- un label de **type** d'après son titre (`feat` → `type: fonctionnalité`, `fix` → `type: bug`,
  `ci`/`chore`/`build`… → `type: maintenance`, `!` → `breaking change`) ;
- un label de **domaine** d'après les fichiers modifiés (règles dans [`.github/labeler.yml`](.github/labeler.yml)) :

| Fichiers | Label |
|---|---|
| `src/ui/`, `src/app.rs` | `domaine: interface` |
| `src/player/` | `domaine: lecteur` |
| `src/stream.rs` | `domaine: audio` |
| `src/api/`, `src/auth.rs`, `vendor/ytmapi-rs/` | `domaine: api` |
| `src/platform/` | `domaine: système` |
| `.github/workflows/`, `.github/actions/`, `.githooks/` | `domaine: ci` |
| `assets/`, config de release | `domaine: packaging` |
| `Cargo.toml`, `Cargo.lock`, `deny.toml` | `domaine: dépendances` |
| uniquement des `.md` | `type: documentation` |

> Les PR venant d'un **fork** ne peuvent pas être étiquetées automatiquement (GitHub ne donne
> pas le droit d'écriture) : un mainteneur ajoute les labels à la main.

---

## 5. Ce que vérifie la CI

Sur chaque PR, deux vérifications sont **obligatoires** avant le merge :

| Vérification | Contenu | Durée |
|---|---|---|
| **Titre de la PR** | Conventional Commits, ≤ 72 caractères. Se relance seule quand tu modifies le titre. | quelques secondes |
| **CI OK** | résume les jobs ci-dessous | — |

Jobs de la CI :

1. **Vérifications** : fichiers interdits, détection des fichiers modifiés.
2. **Format et lint** : `cargo fmt --check`, `cargo clippy -D warnings` (Linux).
3. **Tests** : clippy et `cargo test` sur **Windows, Ubuntu et macOS**.
4. **MSRV** : `cargo check` avec la version minimale de Rust (`rust-version` de `Cargo.toml`).
5. **Dépendances** : `cargo deny check` (failles RustSec, licences, sources) selon
   [`deny.toml`](deny.toml). En local : `cargo deny check` (après `cargo install cargo-deny`).

Si ta PR ne touche **aucun fichier de code** (doc, modèles, labels…), les étapes 2 à 5 sont
sautées : la CI passe en une trentaine de secondes.

La vérification des dépendances tourne aussi **chaque lundi** (workflow « Dépendances »,
`.github/workflows/deps.yml`) pour repérer les failles publiées entre deux pushs ; on peut la
lancer à la main depuis Actions → Dépendances → Run workflow. Son échec ne bloque pas la CI
de `main` : il signale qu'une dépendance est à mettre à jour.

Les erreurs de compilation et de clippy s'affichent en **annotations** directement dans l'onglet
« Files changed » de la PR.

> Les workflows d'une PR ouverte depuis un fork peuvent nécessiter l'approbation d'un mainteneur
> avant de tourner : c'est une protection de GitHub, pas une erreur.

---

## 6. Relecture, merge et releases

- La branche `main` est **protégée** : tout passe par une PR, aucun push direct.
- Les conversations de relecture doivent être **résolues** avant le merge.
- Le merge se fait en **squash** : tous les commits de la PR deviennent un seul commit sur `main`,
  nommé d'après le titre de la PR.

### Versions et releases

Les releases sont **automatiques** grâce à [release-please](https://github.com/googleapis/release-please) :

1. À chaque merge sur `main`, release-please met à jour une **PR de release** (`chore: release vX.Y.Z`)
   qui contient le nouveau numéro de version et le CHANGELOG.
2. Le mainteneur merge cette PR quand il veut publier : le tag, la
   [release GitHub](https://github.com/RedSnoww12/my-music/releases) et les paquets
   (Windows, Linux, macOS) sont créés automatiquement.

👉 **Ne modifie jamais** toi-même la version dans `Cargo.toml` ni le `CHANGELOG.md` : release-please
s'en charge à partir des titres de PR.

---

## 7. Règles de code

- **Format et lint** : `cargo fmt` et `cargo clippy -D warnings` doivent passer (`make check`).
- **Légèreté avant tout** : My Music existe pour consommer peu de RAM et de CPU. Évite les
  dépendances lourdes, les redessins permanents de l'interface et les allocations inutiles.
  Justifie toute nouvelle crate dans la PR.
- **Code spécifique à un système** : dans `src/platform/`, derrière des `#[cfg(target_os = "…")]`.
  La CI compile les 3 systèmes : pense à elle si tu ne peux pas tester partout.
- **Pas de `unsafe`** sans un commentaire qui explique pourquoi c'est sûr.
- **Erreurs** : `anyhow` avec un contexte lisible (`.context("…")`), pas de `unwrap()` sur une
  donnée qui vient du réseau ou de l'utilisateur.
- **Tests** : ajoute un test unitaire pour toute logique pure (file d'attente, parsing…). Les tests
  qui utilisent le réseau sont marqués `#[ignore]`.
- **Données personnelles** : n'affiche jamais de cookies, de jetons ou d'identifiants dans les logs.
- **Langue** : l'interface, la doc et les commentaires sont en français.
- **Captures du README** : si ton changement modifie un écran montré dans `assets/screenshots/`,
  refais la capture (fenêtre 1280 × 800, JPEG qualité 90, < 500 Ko, **aucune donnée personnelle**).

---

Une question sur ce guide ? Pose-la dans les [Discussions (Q&A)](https://github.com/RedSnoww12/my-music/discussions/new?category=q-a). Merci ! 🦀
