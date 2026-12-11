# Security

**English** · [Français](#sécurité)

## Reporting a vulnerability

Please **do not** open a public issue for a security flaw.
Use GitHub's private reporting: the repository's **Security** tab → **Report a vulnerability**.
Describe the problem, the version affected, the steps to reproduce it and, if possible, a suggested fix.
You will get an answer as soon as possible; the fix will ship in a new release, crediting you if you agree.

## Supported versions

Only the latest release (*Releases* page) receives fixes.

## What the software guarantees

- No telemetry, no Pomme account; per-user install, without administrator rights.
- Automatic updates (can be turned off) only contact GitHub (api.github.com, github.com, objects.githubusercontent.com, release-assets.githubusercontent.com). An update is installed only if its installer carries a valid minisign signature made with the key embedded in the program, and if its version is strictly newer; otherwise it is refused.
- Only Pomme's own interface pages can send commands to the program; navigation is limited to those pages and to Apple's sign-in.

## Out of scope

- The security of the Apple Music service and of Apple sign-in is Apple's responsibility.
- The executable isn't signed with a paid certificate (SmartScreen warning): check the SHA-256 hash published with each release.

---

# Sécurité

[English](#security) · **Français**

## Signaler une vulnérabilité

Merci de **ne pas** ouvrir de ticket public pour une faille de sécurité.
Utilise le signalement privé de GitHub : onglet **Security** du dépôt → **Report a vulnerability**.
Décris le problème, la version concernée, les étapes pour le reproduire et, si possible, une piste de correction.
Tu recevras une réponse dès que possible ; la correction sera publiée dans une nouvelle version, avec ton accord pour être cité.

## Versions suivies

Seule la dernière version publiée (page *Releases*) reçoit des correctifs.

## Ce que garantit le logiciel

- Aucune télémétrie, aucun compte Pomme ; installation pour l'utilisateur, sans droits administrateur.
- Les mises à jour automatiques (désactivables) ne contactent que GitHub (api.github.com, github.com, objects.githubusercontent.com, release-assets.githubusercontent.com). Une mise à jour n'est installée que si son installateur porte une signature minisign valide, faite avec la clé intégrée au programme, et si sa version est strictement plus récente ; sinon elle est refusée.
- Seules les pages de l'interface de Pomme peuvent envoyer des commandes au programme ; la navigation est limitée à ces pages et à la connexion Apple.

## Hors périmètre

- La sécurité du service Apple Music et de la connexion Apple relève d'Apple.
- L'exécutable n'est pas signé par un certificat payant (avertissement SmartScreen) : vérifie l'empreinte SHA-256 publiée avec chaque version.
