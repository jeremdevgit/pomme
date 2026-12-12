// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Surveillance des dossiers de musique : les ajouts, modifications et suppressions signalés par
//! Windows sont regroupés (attente d'un calme de 1,5 s, un copier-coller de 500 fichiers donne une
//! seule mise à jour) puis appliqués à la bibliothèque sans reparcourir les dossiers.
//! Un dossier réseau ou un lecteur retiré qui ne se laisse pas surveiller est simplement ignoré :
//! « Réanalyser » et l'analyse au lancement le couvrent.

use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

const QUIET: Duration = Duration::from_millis(1500);
/// Au-delà, on laisse tomber le détail : une analyse complète sera plus simple (rien n'est perdu).
const MAX_BATCH: usize = 20_000;

static STATE: Mutex<Option<(RecommendedWatcher, Sender<PathBuf>)>> = Mutex::new(None);

/// Ce que le système a signalé n'intéresse la bibliothèque que s'il s'agit d'un contenu modifié,
/// créé, déplacé ou supprimé (pas d'une simple lecture).
pub fn relevant(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_) | EventKind::Other)
}

/// Regroupe les chemins reçus : s'arrête après `quiet` sans nouvelle entrée, ou à `max` chemins.
/// Le booléen vaut vrai si le lot a été coupé : des modifications ont pu être perdues, une analyse
/// incrémentale complète doit suivre.
pub fn collect(
    first: PathBuf,
    rx: &std::sync::mpsc::Receiver<PathBuf>,
    quiet: Duration,
    max: usize,
) -> (Vec<PathBuf>, bool) {
    let mut set = HashSet::new();
    set.insert(first);
    let mut truncated = false;
    while let Ok(p) = rx.recv_timeout(quiet) {
        set.insert(p);
        if set.len() >= max {
            truncated = true;
            break;
        }
    }
    let mut v: Vec<PathBuf> = set.into_iter().collect();
    v.sort();
    (v, truncated)
}

/// (Re)lance la surveillance des dossiers donnés ; les anciens sont abandonnés.
pub fn set(folders: &[String]) {
    let (tx, rx) = channel::<PathBuf>();
    let tx2 = tx.clone();
    let handler = move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            if relevant(&ev.kind) {
                for p in ev.paths {
                    let _ = tx2.send(p);
                }
            }
        }
    };
    let Ok(mut w) = RecommendedWatcher::new(handler, Config::default()) else {
        return;
    };
    let mut any = false;
    for f in folders {
        // dossier injoignable : ignoré
        any |= w
            .watch(std::path::Path::new(f), RecursiveMode::Recursive)
            .is_ok();
    }
    let mut st = STATE.lock().unwrap();
    // l'ancien observateur (et son canal) sont libérés ici : le fil de regroupement de l'ancien s'arrête
    *st = None;
    if !any {
        return;
    }
    std::thread::Builder::new()
        .name("pomme-watch".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                let (batch, truncated) = collect(first, &rx, QUIET, MAX_BATCH);
                if truncated {
                    // très gros lot (copie de toute une collection) : analyse incrémentale complète
                    crate::post(crate::UserEvent::LibraryRescan);
                } else {
                    crate::post(crate::UserEvent::LibraryChanged(batch));
                }
            }
        })
        .ok();
    *st = Some((w, tx));
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{AccessKind, CreateKind, ModifyKind, RemoveKind};

    #[test]
    fn ignore_les_simples_lectures() {
        assert!(!relevant(&EventKind::Access(AccessKind::Read)));
        assert!(relevant(&EventKind::Create(CreateKind::File)));
        assert!(relevant(&EventKind::Modify(ModifyKind::Any)));
        assert!(relevant(&EventKind::Remove(RemoveKind::Folder)));
    }

    #[test]
    fn regroupe_les_rafales_sans_doublon() {
        let (tx, rx) = channel();
        for i in 0..500 {
            tx.send(PathBuf::from(format!("/m/{}.mp3", i % 100)))
                .unwrap();
        }
        let (v, cut) = collect(
            PathBuf::from("/m/first.mp3"),
            &rx,
            Duration::from_millis(20),
            20_000,
        );
        assert_eq!(v.len(), 101);
        assert!(!cut);
        // plafond : le lot est coupé net
        for i in 0..50 {
            tx.send(PathBuf::from(format!("/n/{i}.mp3"))).unwrap();
        }
        let (v, cut) = collect(
            PathBuf::from("/n/first.mp3"),
            &rx,
            Duration::from_millis(20),
            10,
        );
        assert_eq!(v.len(), 10);
        assert!(cut, "lot coupé : une analyse complète doit suivre");
    }
}
