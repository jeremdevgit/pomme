# Historique des versions

## 0.7.0 — 2026-12-21 — Changement de page plus rapide, fenêtre sans écran blanc, nouveaux réglages

- Changement de page plus rapide : les collections Apple Music (morceaux, albums, artistes, playlists) sont gardées entières en mémoire (3 min pour la bibliothèque, 30 min pour le catalogue) ; auparavant leurs pages remplissaient le cache des réponses (150 entrées) et une grande bibliothèque était redemandée à chaque visite. Les grandes grilles d'albums et d'artistes s'affichent par lots (les 240 premières cartes tout de suite) et les cartes hors de l'écran ne sont plus mises en page ; listes locales converties une fois par bibliothèque ; indicateur de chargement seulement si la page tarde ; « Retour » rétablit la position de défilement.
- Déplacement de la fenêtre : plus d'écran blanc. La vue n'est plus redimensionnée à chaque pixel du déplacement (wry signale déjà la nouvelle position au moteur web), le fond de la fenêtre est peint de la couleur de l'interface et le moteur web ne jette plus son image quand il croit, à tort, la fenêtre masquée.
- Nouveaux réglages : taille de l'interface (automatique ou de 80 à 150 %), fenêtre rouverte à la même place et à la même taille (seulement si l'écran est toujours branché), mini-lecteur au premier plan ou non, réduire la fenêtre dans la zone de notification.
- Clavier : liens de navigation, cartes, puces et interrupteurs des réglages atteignables avec Tab et activés par Entrée ou Espace ; Espace sur un bouton n'active plus aussi lecture/pause ; le focus reste sur le réglage modifié.
- Corrections : un morceau retiré de la bibliothèque ne reste plus connu de l'interface ; ajouter un album ou un morceau à la bibliothèque rafraîchit les listes.
- Mises à jour signées : seules les signatures minisign « préhachées » (le format de toutes les versions publiées) sont acceptées ; clé publique et format des fichiers `.sig` inchangés.
- Dépendances : minisign-verify 0.3, lofty 0.26, cidermill-airplay 0.6, getrandom 0.4.4, rubato 5.1.1 et mises à jour mineures.

### English

- Faster page changes: Apple Music collections (songs, albums, artists, playlists) are kept whole in memory (3 min for the library, 30 min for the catalog); their pages used to fill the response cache (150 entries) so a large library was fetched again on every visit. Large album and artist grids render in batches (the first 240 cards right away) and off-screen cards are no longer laid out; local lists are converted once per library; the loading spinner only appears if a page is slow; "Back" restores the scroll position.
- Moving the window: no more white screen. The view is no longer resized on every pixel of the move (wry already tells the web engine about the new position), the window background is painted in the interface color, and the web engine no longer drops its frame when it wrongly believes the window is hidden.
- New settings: interface size (automatic or 80 to 150%), window reopened at the same place and size (only if that screen is still connected), mini player on top or not, minimize to the notification area.
- Keyboard: navigation links, cards, chips and settings switches can be reached with Tab and activated with Enter or Space; Space on a button no longer also toggles play/pause; focus stays on the setting you changed.
- Fixes: a song removed from the library is no longer remembered by the interface; adding an album or a song to the library refreshes the lists.
- Signed updates: only "prehashed" minisign signatures (the format of every published release) are accepted; public key and `.sig` file format unchanged.
- Dependencies: minisign-verify 0.3, lofty 0.26, cidermill-airplay 0.6, getrandom 0.4.4, rubato 5.1.1 and minor updates.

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
