# Lagon

Client Spotify de bureau pour Windows, rapide et entièrement personnalisable. Il faut un compte Spotify Premium.

**[Télécharger la dernière version](https://github.com/julgaga/lagon/releases/latest/download/Lagon-setup.exe)** · [Toutes les versions](https://github.com/julgaga/lagon/releases)

- Vinyle ou cassette animés, visualiseur, ambiance tirée de la pochette
- Paroles synchronisées, et les tiennes à caler avec Espace
- Égaliseur avec préréglages et mode DJ au clavier
- Page Amis : messages, stickers, partage de titres et de playlists (à activer)
- Écoute à plusieurs en temps réel, chacun avec son compte Premium
- Onglet Artistes : abonnements Spotify et nouveautés
- 15 langues, anglais par défaut
- Mini-lecteur, palette rapide, raccourcis globaux, statut Discord
- Couleurs, verre, disposition et CSS au choix

Lagon se met à jour tout seul et se désinstalle depuis les Paramètres de Windows. Projet personnel, sans lien avec Spotify.

## Le code

Tauri 2 (Rust), et interface Leptos (Rust compilé en WebAssembly).

- `src-tauri/src/auth.rs` : connexion OAuth PKCE, session dans le coffre-fort de Windows
- `src-tauri/src/spotify.rs` : appels à l'API Spotify
- `src-tauri/src/lyrics.rs` : paroles LRCLIB
- `src-tauri/src/desktop.rs` : mini-lecteur, plein écran, raccourcis globaux, mises à jour
- `src-tauri/src/discord.rs` : statut Discord
- `src-tauri/src/equalizer.js`, `ui/src/eq.rs` : égaliseur, visualiseur et fondu (dans le cadre du lecteur ; filtres dans le cadre du lecteur Spotify, page de réglage)
- `ui/src/state.rs` : lecture, appareils, état global
- `ui/src/pages.rs`, `player.rs`, `theme.rs`, `lrc.rs` : pages, lecteur, thèmes, format des paroles
- `ui/src/words.rs` : paroles ajoutées à la main et calées avec Espace, gardées sur l'ordinateur
- `relais/` : serveur des amis (IDs, demandes, messages, écoutes à plusieurs) ; `src-tauri/src/social.rs` lui parle
- `ui/src/social.rs`, `friends.rs`, `stickers.rs` : état des amis, page Amis et partage, stickers animés
- `ui/src/together.rs`, `relais/src/salons.rs` : écoute à plusieurs et synchronisation
- `ui/src/artists.rs` : artistes suivis et nouveautés
- `ui/src/i18n.rs`, `language.rs`, `ui/lang/` : textes dans les 15 langues, choix de la langue
- `ui/src/dj.rs` : mode DJ de l'égaliseur
- `ui/src/search.rs` : recherche au fil de la frappe
- `ui/src/peek.rs` : aperçu d'une playlist ou d'un album, joint aussi aux messages
- `ui/src/tour.rs` : visite guidée du premier lancement
- `ui/src/palette.rs`, `picker.rs`, `mini.rs`, `color.rs` : palette rapide, ajout aux playlists, mini-lecteur, couleurs tirées de la pochette
- `ui/style.css` : tout le style ; `ui/bridge.js` : lecteur Spotify et effet de verre
- `ui/demo.js` : fausses données, utilisées seulement dans un navigateur

## Voir l'interface sans compte

    . ~/.local/opt/toolchain/env.sh
    cd ui && trunk serve

## Compiler le .exe depuis le serveur Debian

    . ~/.local/opt/toolchain/env.sh
    (cd ui && trunk build --release)
    cd src-tauri && cargo build --release --features custom-protocol --target x86_64-pc-windows-gnu

`WebView2Loader.dll` doit rester à côté du `.exe`.

## Faire l'installeur ou publier une version

    ./publier.sh 0.3.1 "Ce qui change" --essai   # construit dist/, ne publie rien
    ./publier.sh 0.3.1 "Ce qui change"           # publie aussi sur GitHub

Les mises à jour automatiques lisent les versions du dépôt `julgaga/lagon`. Il doit exister et être public.

La clé `~/.config/lagon/update.key` signe les mises à jour. Garde-en une copie : sans elle, les applis déjà installées refuseront toute nouvelle version. Ne la mets jamais dans le dépôt.

Dans Wine, l'installeur s'arrête avec le code 2 tant que WebView2 n'y est pas déclaré dans le registre.

`src-tauri/discord-app-id.txt` contient l'Application ID Discord de Lagon, intégré à l'appli à la compilation.

## Le relais des amis

    . ~/.local/opt/toolchain/env.sh
    cd relais && cargo build --release && python3 -I essai.py target/release/lagon-relais
    systemctl --user stop lagon-relais && cp target/release/lagon-relais ~/lagon-relais/ && systemctl --user start lagon-relais

Il écoute sur 127.0.0.1:8752 et garde sa base dans `~/.local/share/lagon-relais` (avec une copie de secours, `lagon-secours.db`). Tailscale Funnel le publie sous `/lagon`. Pour l'essayer dans un navigateur : `?relais=nom` dans l'adresse de la démo, avec un relais servi sous `/relais`.

## Raccourcis

Dans l'appli : Espace lecture, ← → 10 s, N suivant, P précédent, L paroles, Ctrl+K palette, Ctrl+F recherche, F11 plein écran.

Partout dans Windows (modifiables dans Apparence) : Ctrl+Alt+Espace lecture, N suivant, B précédent, Page haut/bas volume, J j'aime, M mini-lecteur.

## Licence et confidentialité

Code sous licence MIT (`LICENSE`), police Inter sous licence SIL OFL (`ui/fonts/LICENSE.txt`). Projet personnel, sans lien avec Spotify.

Ce que Lagon envoie, et à qui : [CONFIDENTIALITE.md](CONFIDENTIALITE.md).

## Code signing policy

Status: application to SignPath Foundation in preparation. Releases are **not signed yet**. Once accepted: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Committers, reviewers and approvers: [julgaga](https://github.com/julgaga)
- Privacy policy: [CONFIDENTIALITE.md](CONFIDENTIALITE.md)

## In English

Lagon is a customizable Spotify desktop client for Windows, written in Rust (Tauri and Leptos). It needs a Spotify Premium account and is not affiliated with Spotify. The interface is in French. License: MIT.
