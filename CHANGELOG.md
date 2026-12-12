# Historique des versions

## 0.6.0 — 2026-12-12 — Mise à jour automatique, fondu enchaîné, file d'attente

- Mise à jour automatique signée : vérification 10 s après le lancement puis toutes les 24 h (désactivable dans les réglages, bouton « Rechercher maintenant »), bandeau « Version X disponible » avec les nouveautés en texte brut, téléchargement avec progression, vérification de la signature minisign (clé publique intégrée), puis installation silencieuse et relance de Pomme en gardant bibliothèque, réglages et session. Une version non strictement plus récente, un installateur sans signature ou à signature invalide, un nom de fichier inattendu ou une taille supérieure à 200 Mo sont refusés. La signature est liée au numéro de version annoncé (un ancien installateur ne peut pas être rejoué comme nouvelle version). Si l'installation échoue, l'ancienne version est relancée et un bandeau l'explique au lancement suivant, avec un lien vers la version. Seule connexion ajoutée : GitHub.
- Dernière installation manuelle : la version qui contient ce système (cette version-ci) doit être installée à la main ; les suivantes se mettront à jour toutes seules.
- Bibliothèque : analyse incrémentale sur la taille et la date (index ancien migré sans relecture), lecture des étiquettes en parallèle, fichiers illisibles mémorisés et non relus tant qu'ils ne changent pas, dossiers réseau ou lecteurs déconnectés conservés (« injoignable »), envoi à l'interface par lots de 2 500 titres, surveillance des dossiers (ajouts, modifications et suppressions appliqués sans nouvelle analyse), miniatures de pochettes en cache disque borné à 150 Mo (dans le profil local, clé liée à l'image source), lots de la surveillance traités dans l'ordre et mis de côté pendant une analyse complète.
- File d'attente modifiable (glisser-déposer, retrait, « lire ensuite »), « Lire ensuite » / « Lire plus tard » pour les fichiers locaux ; Apple Music et fichiers locaux ne se mélangent pas dans une file.
- Fondu enchaîné réglable de 0 à 12 s entre fichiers locaux (désactivé par défaut, lecture sans coupure inchangée).
- « Récemment écoutés » (local, désactivable et effaçable), recherche commune Apple Music + fichiers locaux classée ensemble, fenêtre des raccourcis clavier (touche `?`, `Q` pour la file).
- Couleurs d'ambiance tirées de la pochette (teintes franches, cache, fondu par opacité), fond du bandeau de mise à jour et des notifications sur une variable de thème.

### English

- Signed automatic updates: a check 10 s after launch and then every 24 h (can be turned off in settings, with a "Check now" button), a "Version X available" banner with the release notes as plain text, download with progress, minisign signature verification (embedded public key), then a silent install and restart of Pomme keeping your library, settings and session. A version that is not strictly newer, an installer with a missing or invalid signature, an unexpected file name or a size above 200 MB are all refused. The signature is bound to the announced version number (an old installer can't be replayed as a new version). If the install fails, the old version is relaunched and a banner explains it on the next launch, with a link to the release. The only added connection is GitHub.
- Last manual install: the version that contains this system (this one) has to be installed by hand; later ones will update themselves.
- Library: incremental scan on size and date (old index migrated without re-reading), parallel tag reading, unreadable files remembered and not re-read until they change, network folders or disconnected drives kept ("unreachable"), delivery to the interface in batches of 2,500 songs, folder watching (additions, changes and removals applied without a new scan), cover thumbnails in a disk cache capped at 150 MB (in the local profile, keyed on the source image), watcher batches handled in order and parked during a full scan.
- Editable queue (drag and drop, remove, "play next"), "Play next" / "Play later" for local files; Apple Music and local files never share one queue.
- Adjustable crossfade from 0 to 12 s between local files (off by default, gapless playback unchanged).
- "Recently played" (local, can be turned off and cleared), combined Apple Music + local search ranked together, keyboard shortcuts window (`?` key, `Q` for the queue).
- Ambient colors taken from the cover (vivid hues, cache, opacity fade), update banner and toast background on a theme variable.

## 0.5.1 — 2026-12-11 — Sécurité / Security

- `serde_json` 1.0.157 : corrige RUSTSEC-2026-0649, RUSTSEC-2026-0650 et RUSTSEC-2026-0659 (lecture de JSON non fiable). `serde` 1.0.230 (la 1.0.229 a été retirée). Aucune nouvelle fonctionnalité.
- `serde_json` 1.0.157: fixes RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659 (untrusted JSON parsing). `serde` 1.0.230 (1.0.229 was yanked). No new features.

## 0.5.0 — 2026-12-03 — Paroles synchronisées des fichiers locaux

- Dépendances mises à jour : cookie 0.18.3 (RUSTSEC-2026-0594), url 2.5.9, ureq 3, lofty 0.25, symphonia 0.6, tray-icon 0.28, mdns-sd 0.22, wry 0.58, tao 0.38, wasapi 0.28, cidermill-airplay 0.2, windows-sys 0.101, rubato 5.1. `windows` reste en 0.62, version imposée par webview2-com et wry.
- Paroles locales synchronisées : lecture d'un fichier `.lrc` du même nom à côté du morceau (UTF-8 avec ou sans BOM, UTF-16), sinon des paroles synchronisées de l'étiquette ID3 (SYLT) des MP3, sinon des paroles de l'étiquette, puis LRCLIB. L'analyse LRC gère plusieurs horodatages par ligne, `[offset:]`, les lignes vides et les mots horodatés ; un fichier d'une seule ligne horodatée est désormais synchronisé.

### English

- Dependency updates: cookie 0.18.3 (RUSTSEC-2026-0594), url 2.5.9, ureq 3, lofty 0.25, symphonia 0.6, tray-icon 0.28, mdns-sd 0.22, wry 0.58, tao 0.38, wasapi 0.28, cidermill-airplay 0.2, windows-sys 0.101, rubato 5.1. `windows` stays at 0.62, the version required by webview2-com and wry.
- Synced lyrics for local files: reads a same-named `.lrc` file next to the song (UTF-8 with or without BOM, UTF-16), then the synced lyrics (ID3 SYLT) of MP3 tags, then the tag's plain lyrics, then LRCLIB. The LRC parser handles several timestamps per line, `[offset:]`, blank lines and word timestamps; a file with a single timestamped line is now treated as synced.

## 0.4.0 — 2026-11-08 — Lecture et diffusion réseau expérimentale

- Paroles plein écran : remplissage blanc net des mots, 30 mises à jour maximum par seconde, taille réglable et mouvements réduits.
- Volume 0–100 au clavier, curseurs synchronisés dans le lecteur et en plein écran.
- Playlists : recherche par titre, artiste ou album et tri temporaire sans modifier les morceaux enregistrés.
- MusicKit : commandes de lecture mises en file, reprise après une interruption transitoire et erreur visible si elle persiste.
- Trois thèmes avec reflets statiques pour garder le défilement léger.
- Diffusion AirPlay / Chromecast intégrée, sur demande et expérimentale : découverte locale, capture limitée à Pomme, tampon borné. Requiert Windows 11 ; association AirPlay temporaire uniquement ; dépend du support WAV du Chromecast et de la capture des contenus protégés par Windows. La compatibilité réelle avec les appareils reste à confirmer.

### English

- Clearer and smoother full-screen lyrics, configurable lyric size and reduced motion.
- Numeric volume 0–100, including full screen.
- Playlist title, artist and album filters with non-destructive sorting.
- Serialized MusicKit playback and retries for transient play/pause interruptions.
- Three lightweight visual themes.
- Experimental, opt-in built-in AirPlay / Chromecast streaming on Windows 11; device compatibility and protected-content capture require hardware testing.

## 0.3.1 — 2026-11-07 — Sécurité

- Chargement des traductions à chemins constants, sorties COM contrôlées et Tokio 1.54.1. CI épinglée et publication isolée. Éditeur documenté.

### English

- Use constant translation paths, check COM outputs and update Tokio to 1.54.1; pin CI actions and isolate publication permissions. Document publisher identity.


## Maintenance CI — 2026-11-07

- Actions GitHub épinglées à des SHA ; compilation en lecture seule, publication isolée avec droits limités et étiquette passée par variable d'environnement.
- Pin GitHub Actions to commit SHAs; read-only build job and isolated publishing permissions, with release tag passed through an environment variable.
- Application 0.3.0 inchangée. / Application 0.3.0 is unchanged.

## 0.3.0 — 2026-11-06

**English**

- **8 languages**: English, French, Spanish, German, Italian, Portuguese, Chinese and Japanese. Windows' language is picked automatically; *Settings › Language* lets you switch, and the choice is remembered.
- The notification area menu and the folder picker follow the chosen language; the installer, its shortcuts and the entry in *Settings › Apps* use Windows' language.
- Error messages from the audio engine and the installer are translated, with the technical detail kept.
- Only the translations for the chosen language are loaded.

**Français**

- **8 langues** : français, anglais, espagnol, allemand, italien, portugais, chinois et japonais. La langue de Windows est choisie automatiquement ; *Réglages › Langue* permet d'en changer, et le choix est retenu.
- Le menu de la zone de notification et le choix de dossier suivent la langue choisie ; l'installateur, ses raccourcis et l'inscription dans *Paramètres › Applications* sont dans la langue de Windows.
- Messages d'erreur du moteur audio et de l'installateur traduits, détail technique conservé.
- Seules les traductions de la langue choisie sont chargées.

## 0.2.0 — 2026-11-05 — Publication open source

- Code publié sous licence GNU GPL v3 ou ultérieure.
- **Installateur** : la version déjà installée est indiquée et remplacée proprement (fichiers de l'ancienne version retirés, inscription Windows réécrite) ; bibliothèque, réglages et connexion Apple Music conservés.
- Crédit « jeremdevgit » dans l'application, l'installateur, *Paramètres › Applications* et les propriétés du fichier.
- Réglages : nouvelle section **Mes autres logiciels**, avec le lien de téléchargement officiel de chacun.
- Versions construites par GitHub Actions, avec contrôle automatique du binaire.

## 0.1.0

- Première version : Apple Music et musique locale, paroles, égaliseur, mini-lecteur, statut Discord, installateur intégré.
