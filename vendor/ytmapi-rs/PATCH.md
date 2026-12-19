# Copie locale de ytmapi-rs 0.4.0

Source : https://crates.io/crates/ytmapi-rs (licence MIT, auteur nick42d).

Modifications pour my-youtube (marquées `[my-youtube]` dans le code) :

- `src/lib.rs` : `set_on_behalf_of_user()` pour choisir la chaîne de marque active.
- `src/auth.rs` : le contexte des requêtes contient `context.user.onBehalfOfUser`
  quand une chaîne de marque est active (même méthode que la librairie Python
  ytmusicapi). Le champ `user` vide était aussi mal placé (dans `client`).
- `src/parse/artist.rs` : la section « Singles » (aujourd'hui « Singles & EPs »)
  de la page d'un artiste est lue comme les albums ; elle était ignorée.
- `src/auth/browser.rs` : `SAPISID` lu par nom exact (la lecture échouait quand
  c'était le dernier cookie), avec `__Secure-3PAPISID` en secours.
- `src/parse/playlist.rs` : `set_video_id` sur les titres et vidéos d'une playlist
  (pour les retirer), et un retrait refusé par YouTube renvoie une erreur.

À proposer en amont, puis supprimer cette copie quand une version officielle
le gère.
