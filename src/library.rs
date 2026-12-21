// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Bibliothèque de fichiers locaux : analyse des dossiers choisis, lecture des
//! étiquettes (titre, artiste, album, format), pochettes et paroles intégrées.
//! L'index est gardé dans un fichier JSON ; seuls les fichiers nouveaux ou
//! modifiés sont relus lors d'une nouvelle analyse.

use lofty::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const EXTENSIONS: &[&str] = &[
    "flac", "mp3", "mp2", "mp1", "m4a", "m4b", "mp4", "aac", "alac", "wav", "wave", "aif", "aiff",
    "aifc", "ogg", "oga", "mka", "webm", "caf",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalTrack {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: u32,
    pub track: u32,
    pub disc: u32,
    pub duration: f64,
    pub rate: u32,
    pub bits: u8,
    pub bitrate: u32,
    pub format: String,
    pub lossless: bool,
    /// correction ReplayGain du morceau (dB), 0 si absente
    pub gain: f32,
    pub art: bool,
    /// date de modification (secondes) pour ne relire que ce qui a changé
    pub mtime: u64,
    /// taille (octets) : avec la date, détecte un fichier modifié (0 = index d'une ancienne version)
    pub size: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<String>,
    pub tracks: Vec<LocalTrack>,
    /// fichiers glissés dans la fenêtre : lus sans être ajoutés à la bibliothèque
    #[serde(skip)]
    pub extra: Vec<LocalTrack>,
    /// fichiers illisibles (étiquettes ou audio corrompus) : `[taille, date]` au moment de l'échec,
    /// pour ne pas les relire à chaque analyse tant qu'ils ne changent pas
    pub bad: HashMap<String, [u64; 2]>,
    /// dossiers injoignables à la dernière analyse (disque réseau déconnecté, lecteur retiré) :
    /// leurs morceaux sont conservés
    #[serde(skip)]
    pub offline: Vec<String>,
}

/// Un fichier trouvé sur le disque.
#[derive(Clone, Debug, PartialEq)]
pub struct FileMeta {
    pub path: PathBuf,
    pub size: u64,
    pub mtime: u64,
}

/// Résultat de la comparaison entre l'index et le disque.
#[derive(Debug, Default)]
pub struct Plan {
    /// morceaux inchangés (conservés tels quels)
    pub reused: Vec<LocalTrack>,
    /// fichiers nouveaux ou modifiés, à relire
    pub to_read: Vec<FileMeta>,
}

fn under(path: &str, folder: &str) -> bool {
    Path::new(path).starts_with(folder)
}

/// Logique pure du scan incrémental : ne relire que ce dont la taille ou la date a changé.
/// Un fichier absent du disque disparaît, sauf s'il est dans un dossier injoignable
/// (`offline`) : un disque réseau déconnecté ne vide pas la bibliothèque.
pub fn plan(
    known: &mut HashMap<String, LocalTrack>,
    bad: &HashMap<String, [u64; 2]>,
    files: Vec<FileMeta>,
    offline: &[String],
) -> Plan {
    let mut out = Plan::default();
    for f in files {
        let key = f.path.to_string_lossy().to_string();
        match known.remove(&key) {
            // même date et même taille (ou index ancien sans taille : migration sans relecture)
            Some(mut t) if t.mtime == f.mtime && (t.size == f.size || t.size == 0) => {
                t.size = f.size;
                out.reused.push(t);
            }
            _ => {
                if bad.get(&key) == Some(&[f.size, f.mtime]) {
                    continue;
                }
                out.to_read.push(f);
            }
        }
    }
    // morceaux dont le fichier n'a pas été revu : conservés seulement si leur dossier est injoignable
    for (path, t) in known.drain() {
        if offline.iter().any(|f| under(&path, f)) {
            out.reused.push(t);
        }
    }
    out
}

/// Modification détectée par la surveillance des dossiers.
#[derive(Debug)]
pub enum Change {
    Upsert(Box<LocalTrack>),
    /// fichier supprimé, ou dossier supprimé (tout ce qu'il contenait)
    Remove(PathBuf),
}

fn is_audio(p: &Path) -> bool {
    p.extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()))
}

fn meta_of(path: &Path) -> Option<FileMeta> {
    let m = std::fs::metadata(path).ok()?;
    Some(FileMeta {
        path: path.to_path_buf(),
        size: m.len(),
        mtime: mtime_of(&m),
    })
}

fn mtime_of(m: &std::fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Transforme des chemins signalés par le système en modifications (lit les étiquettes, sans
/// verrou). Seuls les chemins situés dans les dossiers de la bibliothèque comptent.
pub fn read_changes(paths: &[PathBuf], folders: &[String]) -> Vec<Change> {
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<Change> = Vec::new();
    // un même fichier peut arriver deux fois (dossier parent signalé puis fichier neuf) :
    // une seule modification par chemin, la dernière lecture l'emporte
    let mut upserts: HashMap<String, usize> = HashMap::new();
    let mut push = |out: &mut Vec<Change>, t: LocalTrack| match upserts.get(&t.path) {
        Some(&i) => out[i] = Change::Upsert(Box::new(t)),
        None => {
            upserts.insert(t.path.clone(), out.len());
            out.push(Change::Upsert(Box::new(t)));
        }
    };
    for p in paths {
        if !seen.insert(p.clone()) || !folders.iter().any(|f| under(&p.to_string_lossy(), f)) {
            continue;
        }
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => {
                // dossier ajouté ou déplacé ici : son contenu est parcouru une fois
                let mut files = Vec::new();
                walk(p, &mut files, 0);
                for f in files {
                    if let Some(t) = read_guarded(&f) {
                        push(&mut out, t);
                    }
                }
            }
            Ok(_) if is_audio(p) => {
                if let Some(t) = meta_of(p).and_then(|f| read_guarded(&f)) {
                    push(&mut out, t);
                }
            }
            Ok(_) => {}
            Err(_) => out.push(Change::Remove(p.clone())),
        }
    }
    out
}

fn read_guarded(f: &FileMeta) -> Option<LocalTrack> {
    // étiquettes malformées : le fichier est ignoré, la lecture continue
    let mut t = std::panic::catch_unwind(|| read_track(&f.path, f.mtime))
        .ok()
        .flatten()?;
    t.size = f.size;
    Some(t)
}

fn data_dir() -> PathBuf {
    crate::config::dir()
}

fn index_path() -> PathBuf {
    data_dir().join("library.json")
}

impl Library {
    pub fn load() -> Library {
        std::fs::read(index_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = index_path();
        let _ = std::fs::create_dir_all(data_dir());
        if let Ok(j) = serde_json::to_vec(self) {
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, j).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }

    pub fn find(&self, id: &str) -> Option<&LocalTrack> {
        self.tracks
            .iter()
            .chain(self.extra.iter())
            .find(|t| t.id == id)
    }

    /// Analyse les dossiers ; `progress` reçoit le nombre de fichiers relus. Seuls les fichiers
    /// nouveaux ou dont la taille ou la date a changé sont relus (en parallèle) ; les dossiers
    /// injoignables gardent leurs morceaux.
    pub fn scan(&mut self, progress: &dyn Fn(usize)) -> ScanStats {
        let mut known: HashMap<String, LocalTrack> =
            self.tracks.drain(..).map(|t| (t.path.clone(), t)).collect();
        let mut files = Vec::new();
        self.offline.clear();
        for f in &self.folders {
            if std::fs::read_dir(f).is_err() {
                self.offline.push(f.clone());
                continue;
            }
            walk(Path::new(f), &mut files, 0);
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path);
        let present: Option<std::collections::HashSet<String>> =
            (!self.bad.is_empty()).then(|| {
                files
                    .iter()
                    .map(|f| f.path.to_string_lossy().to_string())
                    .collect()
            });
        let plan = plan(&mut known, &self.bad, files, &self.offline);
        let mut stats = ScanStats {
            reused: plan.reused.len(),
            ..Default::default()
        };
        let mut out = plan.reused;
        // l'index des fichiers illisibles ne garde que ceux qui existent encore
        if let Some(present) = present {
            self.bad
                .retain(|p, _| present.contains(p) || self.offline.iter().any(|f| under(p, f)));
        }
        for (f, t) in read_parallel(plan.to_read, progress) {
            stats.read += 1;
            match t {
                Some(t) => out.push(t),
                None => {
                    stats.failed += 1;
                    self.bad
                        .insert(f.path.to_string_lossy().to_string(), [f.size, f.mtime]);
                }
            }
        }
        out.sort_by_cached_key(sort_key);
        self.tracks = out;
        stats
    }

    /// Applique les modifications signalées par la surveillance des dossiers (sans reparcourir
    /// la bibliothèque). Renvoie vrai si la liste a changé.
    pub fn apply_changes(&mut self, changes: Vec<Change>) -> bool {
        let mut changed = false;
        let index_of = |tracks: &[LocalTrack]| -> HashMap<String, usize> {
            tracks
                .iter()
                .enumerate()
                .map(|(i, t)| (t.path.clone(), i))
                .collect()
        };
        let mut index = index_of(&self.tracks);
        for c in changes {
            match c {
                Change::Upsert(t) => {
                    let t = *t;
                    self.bad.remove(&t.path);
                    match index.get(&t.path) {
                        Some(&i) => self.tracks[i] = t,
                        None => {
                            // le nouveau titre entre dans l'index : un second signalement du même chemin le remplace
                            index.insert(t.path.clone(), self.tracks.len());
                            self.tracks.push(t);
                        }
                    }
                    changed = true;
                }
                Change::Remove(p) => {
                    let n = self.tracks.len();
                    self.tracks.retain(|t| !Path::new(&t.path).starts_with(&p));
                    if self.tracks.len() != n {
                        changed = true;
                        index = index_of(&self.tracks);
                    }
                }
            }
        }
        if changed {
            self.tracks.sort_by_cached_key(sort_key);
        }
        changed
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct ScanStats {
    pub reused: usize,
    pub read: usize,
    pub failed: usize,
}

fn sort_key(t: &LocalTrack) -> (String, String, u32, u32) {
    (
        t.album_artist.to_lowercase(),
        t.album.to_lowercase(),
        t.disc,
        t.track,
    )
}

/// Lecture des étiquettes sur plusieurs fils ; `progress` est appelé par le fil appelant.
fn read_parallel(
    files: Vec<FileMeta>,
    progress: &dyn Fn(usize),
) -> Vec<(FileMeta, Option<LocalTrack>)> {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    let total = files.len();
    if total == 0 {
        return Vec::new();
    }
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(1, 6)
        .min(total);
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let mut found: Vec<(usize, Option<LocalTrack>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut v = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= total {
                            return v;
                        }
                        v.push((i, read_guarded(&files[i])));
                        done.fetch_add(1, Relaxed);
                    }
                })
            })
            .collect();
        progress(0);
        while !hs.iter().all(|h| h.is_finished()) {
            std::thread::sleep(std::time::Duration::from_millis(100));
            progress(done.load(Relaxed));
        }
        hs.into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    });
    found.sort_by_key(|(i, _)| *i);
    // un fil perdu (cas improbable) laisserait des fichiers sans résultat : ils sont relus au prochain scan
    let mut files = files.into_iter().map(Some).collect::<Vec<_>>();
    found
        .into_iter()
        .filter_map(|(i, t)| files[i].take().map(|f| (f, t)))
        .collect()
}

fn walk(dir: &Path, out: &mut Vec<FileMeta>, depth: u32) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out, depth + 1),
            Ok(t) if t.is_file() && is_audio(&p) => {
                // sous Windows, la taille et la date viennent déjà de la lecture du dossier
                if let Ok(m) = e.metadata() {
                    out.push(FileMeta {
                        path: p,
                        size: m.len(),
                        mtime: mtime_of(&m),
                    });
                }
            }
            _ => {}
        }
    }
}

/// Identifiant court et stable dérivé du chemin.
fn id_of(path: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("{h:016x}")
}

fn read_track(path: &Path, mtime: u64) -> Option<LocalTrack> {
    let tagged = lofty::read_from_path(path).ok()?;
    let props = tagged.properties();
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let get = |f: &dyn Fn(&lofty::tag::Tag) -> Option<String>| tag.and_then(f).unwrap_or_default();
    let p = path.to_string_lossy().to_string();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let format = match tagged.file_type() {
        lofty::file::FileType::Flac => "FLAC".to_string(),
        lofty::file::FileType::Mpeg => "MP3".to_string(),
        lofty::file::FileType::Wav => "WAV".to_string(),
        lofty::file::FileType::Aiff => "AIFF".to_string(),
        lofty::file::FileType::Vorbis => "Vorbis".to_string(),
        lofty::file::FileType::Mp4 => {
            // ALAC ou AAC selon le débit : un ALAC dépasse largement 400 kb/s
            if props.audio_bitrate().unwrap_or(0) > 400 {
                "ALAC".into()
            } else {
                "AAC".into()
            }
        }
        _ => ext.to_uppercase(),
    };
    let lossless = matches!(format.as_str(), "FLAC" | "ALAC" | "WAV" | "AIFF" | "CAF");
    let gain = tag
        .and_then(|t| t.get_string(lofty::tag::ItemKey::ReplayGainTrackGain))
        .and_then(|s| {
            s.trim()
                .trim_end_matches("dB")
                .trim()
                .replace(',', ".")
                .parse::<f32>()
                .ok()
        })
        .unwrap_or(0.0);
    let artist = get(&|t| t.artist().map(|s| s.to_string()));
    Some(LocalTrack {
        id: id_of(&p),
        title: Some(get(&|t| t.title().map(|s| s.to_string())))
            .filter(|s| !s.is_empty())
            .unwrap_or(stem),
        album_artist: Some(get(&|t| {
            t.get_string(lofty::tag::ItemKey::AlbumArtist)
                .map(|s| s.to_string())
        }))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| artist.clone()),
        artist,
        // fichier sans étiquette d'album : le nom de son dossier (sinon tout finit dans « Sans album »)
        album: Some(get(&|t| t.album().map(|s| s.to_string())))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                path.parent()
                    .and_then(|d| d.file_name())
                    .map(|n| n.to_string_lossy().to_string())
            })
            .unwrap_or_default(),
        genre: get(&|t| t.genre().map(|s| s.to_string())),
        year: tag
            .and_then(|t| t.date())
            .map(|d| d.year as u32)
            .unwrap_or(0),
        track: tag.and_then(|t| t.track()).unwrap_or(0),
        disc: tag.and_then(|t| t.disk()).unwrap_or(0),
        duration: props.duration().as_secs_f64(),
        rate: props.sample_rate().unwrap_or(0),
        bits: props.bit_depth().unwrap_or(0),
        bitrate: props.audio_bitrate().unwrap_or(0),
        format,
        lossless,
        gain,
        art: tag.is_some_and(|t| !t.pictures().is_empty()) || folder_cover(path).is_some(),
        mtime,
        size: 0,
        path: p,
    })
}

// ── miniatures de pochettes : cache disque borné ────────────────────────

/// Côté (pixels) des miniatures : assez pour une grille de pochettes en 4K.
pub const THUMB: u32 = 256;
/// Taille maximale du cache disque des miniatures.
pub const COVER_CACHE_MAX: u64 = 150 * 1024 * 1024;

/// Dans le profil local (pas itinérant) : « Désinstaller et tout effacer » supprime tout ce dossier.
pub fn covers_dir() -> PathBuf {
    crate::data_dir().join("covers")
}

/// Miniatures déjà produites pour une pochette intégrée : (clé du fichier) puis (clé de l'album)
/// vers le nom du fichier de cache. Évite tout accès disque superflu et fait partager aux titres
/// d'un même album la miniature déjà faite.
type Hints = (HashMap<String, String>, HashMap<String, String>);
static EMBEDDED: std::sync::Mutex<Option<Hints>> = std::sync::Mutex::new(None);

fn own_key(t: &LocalTrack) -> String {
    id_of(&format!(
        "{}\u{1}{}\u{1}fichier\u{1}{}\u{1}{}\u{1}{}",
        t.album_artist, t.album, t.path, t.size, t.mtime
    ))
}

fn album_only_key(t: &LocalTrack) -> String {
    id_of(&format!("{}\u{1}{}", t.album_artist, t.album))
}

/// Clé de la miniature d'une image posée dans le dossier : taille et date de l'image en font
/// partie, une pochette remplacée ne laisse donc jamais l'ancienne miniature.
fn folder_key(t: &LocalTrack, cover: &Path, m: &std::fs::Metadata) -> String {
    id_of(&format!(
        "{}\u{1}{}\u{1}dossier\u{1}{}\u{1}{}\u{1}{}",
        t.album_artist,
        t.album,
        cover.display(),
        m.len(),
        mtime_of(m)
    ))
}

/// Réduit une image (JPEG ou PNG) à `THUMB` pixels, en JPEG. Dimensions et mémoire bornées :
/// une image corrompue ou démesurée donne `None`, jamais un plantage.
pub fn make_thumb(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(10_000);
    limits.max_image_height = Some(10_000);
    limits.max_alloc = Some(256 * 1024 * 1024);
    r.limits(limits);
    let img = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.decode()))
        .ok()?
        .ok()?;
    let rgb = img.thumbnail(THUMB, THUMB).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82)
        .encode_image(&rgb)
        .ok()?;
    Some(out)
}

/// Miniature d'un morceau : lue dans le cache `dir`, sinon créée puis enregistrée.
pub fn thumbnail_in(dir: &Path, t: &LocalTrack) -> Option<(Vec<u8>, &'static str)> {
    let read = |key: &str| {
        std::fs::read(dir.join(format!("{key}.jpg")))
            .ok()
            .filter(|b| !b.is_empty())
    };
    let own = own_key(t);
    let album = album_only_key(t);
    // pochette intégrée déjà miniaturisée (ce titre, ou un autre du même album) : aucun accès au dossier
    let known = {
        let g = EMBEDDED.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref()
            .and_then(|(f, a)| f.get(&own).or_else(|| a.get(&album)).cloned())
    };
    if let Some(b) = known.and_then(|k| read(&k)) {
        return Some((b, "image/jpeg"));
    }
    let folder =
        folder_cover(Path::new(&t.path)).and_then(|c| std::fs::metadata(&c).ok().map(|m| (c, m)));
    let (key, embedded) = match &folder {
        Some((c, m)) => (folder_key(t, c, m), false),
        None => (own.clone(), true),
    };
    let note = |key: &str| {
        if embedded {
            let mut g = EMBEDDED.lock().unwrap_or_else(|e| e.into_inner());
            let (f, a) = g.get_or_insert_with(Default::default);
            f.insert(own.clone(), key.to_string());
            a.insert(album.clone(), key.to_string());
        }
    };
    if let Some(b) = read(&key) {
        note(&key);
        return Some((b, "image/jpeg"));
    }
    let (bytes, _) = artwork(&t.path)?;
    match make_thumb(&bytes) {
        Some(jpg) => {
            let file = dir.join(format!("{key}.jpg"));
            let _ = std::fs::create_dir_all(dir);
            let tmp = file.with_extension("tmp");
            if std::fs::write(&tmp, &jpg).is_ok() && std::fs::rename(&tmp, &file).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
            note(&key);
            Some((jpg, "image/jpeg"))
        }
        // format non décodable : l'image d'origine est servie telle quelle (rare)
        None => artwork(&t.path),
    }
}

/// Supprime les miniatures les plus anciennes au-delà de `max` octets (on redescend à 80 %).
pub fn prune_cache(dir: &Path, max: u64) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| {
                (
                    m.modified().unwrap_or(std::time::UNIX_EPOCH),
                    m.len(),
                    e.path(),
                )
            })
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= max {
        return 0;
    }
    files.sort();
    let mut removed = 0;
    for (_, len, p) in files {
        if total <= max / 10 * 8 {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
            removed += 1;
        }
    }
    removed
}

/// Lecture d'un fichier isolé (glissé dans la fenêtre).
pub fn read_file(path: &Path) -> Option<LocalTrack> {
    let ok = path
        .extension()
        .and_then(|x| x.to_str())
        .is_some_and(|x| EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()));
    if !ok {
        return None;
    }
    std::panic::catch_unwind(|| read_track(path, 0))
        .ok()
        .flatten()
}

/// Pochette intégrée (ou fichier cover/folder.jpg du dossier).
pub fn artwork(path: &str) -> Option<(Vec<u8>, &'static str)> {
    if let Ok(tagged) = lofty::read_from_path(path) {
        if let Some(pic) = tagged
            .primary_tag()
            .or_else(|| tagged.first_tag())
            .and_then(|t| t.pictures().first().cloned())
        {
            let mime = match pic.mime_type() {
                Some(lofty::picture::MimeType::Png) => "image/png",
                _ => "image/jpeg",
            };
            return Some((pic.data().to_vec(), mime));
        }
    }
    let cover = folder_cover(Path::new(path))?;
    let png = cover
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    std::fs::read(&cover)
        .ok()
        .map(|b| (b, if png { "image/png" } else { "image/jpeg" }))
}

/// Image de pochette posée dans le dossier du morceau (noms usuels ; Windows
/// ne distingue pas les majuscules).
fn folder_cover(track: &Path) -> Option<PathBuf> {
    let dir = track.parent()?;
    [
        "cover.jpg",
        "cover.jpeg",
        "cover.png",
        "folder.jpg",
        "folder.png",
        "front.jpg",
        "front.png",
        "albumart.jpg",
    ]
    .iter()
    .map(|n| dir.join(n))
    .find(|p| p.is_file())
}

/// Paroles d'un fichier local : .lrc à côté du morceau, sinon paroles
/// synchronisées de l'étiquette (SYLT), sinon paroles de l'étiquette.
/// Un MP3 est lu une seule fois (SYLT et USLT).
pub fn local_lyrics(path: &str) -> Option<String> {
    let lrc = Path::new(path).with_extension("lrc");
    if let Some(text) = read_lrc_file(&lrc) {
        return Some(text);
    }
    let is_mp3 = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
    if is_mp3 {
        return mp3_tag_lyrics(path);
    }
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    tag.get_string(lofty::tag::ItemKey::Lyrics)
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
}

/// Contenu d'un fichier .lrc (taille bornée, BOM et UTF-16 gérés) ; `None` si absent ou vide.
fn read_lrc_file(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(crate::lrc::MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(crate::lrc::decode(&bytes)).filter(|s| !s.trim().is_empty())
}

/// Paroles de l'étiquette ID3v2 d'un MP3 (lecture unique) : SYLT en millisecondes
/// converti en LRC (de préférence le type « paroles »), sinon USLT.
fn mp3_tag_lyrics(path: &str) -> Option<String> {
    use lofty::config::{ParseOptions, ParsingMode};
    use lofty::id3::v2::{Frame, SyncTextContentType, SynchronizedTextFrame, TimestampFormat};
    use lofty::mpeg::MpegFile;
    let mut file = std::fs::File::open(path).ok()?;
    let mpeg = MpegFile::read_from(&mut file, ParseOptions::new()).ok()?;
    let tag = mpeg.id3v2()?;
    let mut synced: Vec<SynchronizedTextFrame> = Vec::new();
    let mut plain: Option<String> = None;
    for frame in tag {
        match frame {
            Frame::Binary(b) if frame.id_str() == "SYLT" => {
                if let Ok(sylt) =
                    SynchronizedTextFrame::parse(&b.data, ParsingMode::BestAttempt, b.flags())
                {
                    if sylt.timestamp_format == TimestampFormat::MS && !sylt.content.is_empty() {
                        synced.push(sylt);
                    }
                }
            }
            Frame::UnsynchronizedText(u) if plain.is_none() && !u.content.trim().is_empty() => {
                plain = Some(u.content.to_string());
            }
            _ => {}
        }
    }
    let best = synced
        .iter()
        .find(|s| s.content_type == SyncTextContentType::Lyrics)
        .or(synced.first());
    best.map(|s| crate::lrc::from_sync_ms(&s.content)).or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::config::WriteOptions;
    use lofty::id3::v2::{
        BinaryFrame, FrameId, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame, TimestampFormat,
    };
    use lofty::TextEncoding;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pomme-lrc-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Faux MP3 : quelques trames MPEG1 couche 3 silencieuses, 128 kb/s, 44,1 kHz.
    fn fake_mp3(path: &Path, tag: Option<Id3v2Tag>) {
        let mut data = Vec::new();
        for _ in 0..8 {
            let mut f = vec![0u8; 417];
            f[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
            data.extend(f);
        }
        std::fs::write(path, data).unwrap();
        if let Some(t) = tag {
            t.save_to_path(path, WriteOptions::default()).unwrap();
        }
    }

    #[test]
    fn lrc_a_cote_du_morceau_avec_bom() {
        let d = temp("bom");
        let song = d.join("été 日本.mp3");
        fake_mp3(&song, None);
        std::fs::write(
            song.with_extension("lrc"),
            b"\xEF\xBB\xBF[00:01.00]Bonjour\r\n[00:02.50]Monde",
        )
        .unwrap();
        let t = local_lyrics(&song.to_string_lossy()).unwrap();
        assert!(t.starts_with("[00:01.00]Bonjour"), "BOM retiré : {t:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lrc_vide_ou_absent_donne_aucune_parole() {
        let d = temp("vide");
        let song = d.join("a.mp3");
        fake_mp3(&song, None);
        assert_eq!(local_lyrics(&song.to_string_lossy()), None);
        std::fs::write(song.with_extension("lrc"), b"  \n").unwrap();
        assert_eq!(local_lyrics(&song.to_string_lossy()), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn paroles_synchronisees_de_l_etiquette_sylt() {
        let d = temp("sylt");
        let song = d.join("b.mp3");
        let frame = SynchronizedTextFrame::new(
            TextEncoding::UTF8,
            *b"fra",
            TimestampFormat::MS,
            SyncTextContentType::Lyrics,
            None,
            vec![(1000, "Un".into()), (2500, "\nDeux".into())],
        );
        let mut tag = Id3v2Tag::new();
        tag.insert(lofty::id3::v2::Frame::Binary(BinaryFrame::new(
            FrameId::new("SYLT").unwrap(),
            frame.as_bytes(WriteOptions::default()).unwrap(),
        )));
        fake_mp3(&song, Some(tag));
        let t = local_lyrics(&song.to_string_lossy()).unwrap();
        assert_eq!(t, "[00:01.00]Un\n[00:02.50]Deux\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    fn sylt_frame(
        kind: SyncTextContentType,
        content: Vec<(u32, String)>,
    ) -> lofty::id3::v2::Frame<'static> {
        let f = SynchronizedTextFrame::new(
            TextEncoding::UTF8,
            *b"fra",
            TimestampFormat::MS,
            kind,
            None,
            content,
        );
        lofty::id3::v2::Frame::Binary(BinaryFrame::new(
            FrameId::new("SYLT").unwrap(),
            f.as_bytes(WriteOptions::default()).unwrap(),
        ))
    }

    #[test]
    fn sylt_syllabique_et_preference_du_type_paroles() {
        let d = temp("syl");
        let song = d.join("c.mp3");
        let other = vec![(500, "Chords".to_string())];
        let syl: Vec<(u32, String)> = [(1000, "Ha"), (1300, "ppy"), (2000, "\nto"), (2300, " you")]
            .iter()
            .map(|(t, s)| (*t, s.to_string()))
            .collect();
        let mut tag = Id3v2Tag::new();
        tag.insert(sylt_frame(SyncTextContentType::Chord, other));
        tag.insert(sylt_frame(SyncTextContentType::Lyrics, syl));
        fake_mp3(&song, Some(tag));
        let t = local_lyrics(&song.to_string_lossy()).unwrap();
        assert_eq!(t, "[00:01.00]Happy\n[00:02.00]to you\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    // ── scan incrémental, surveillance, miniatures ─────────────────────

    fn meta(p: &str, size: u64, mtime: u64) -> FileMeta {
        FileMeta {
            path: PathBuf::from(p),
            size,
            mtime,
        }
    }
    fn track(p: &str, size: u64, mtime: u64) -> LocalTrack {
        LocalTrack {
            id: id_of(p),
            path: p.into(),
            title: p.into(),
            size,
            mtime,
            ..Default::default()
        }
    }
    fn known(v: Vec<LocalTrack>) -> HashMap<String, LocalTrack> {
        v.into_iter().map(|t| (t.path.clone(), t)).collect()
    }

    #[test]
    fn plan_ne_relit_que_ce_qui_a_change() {
        let mut k = known(vec![
            track("/m/a.mp3", 10, 5),
            track("/m/b.mp3", 10, 5),
            track("/m/c.mp3", 10, 5),
            track("/m/d.mp3", 10, 5),
        ]);
        let files = vec![
            meta("/m/a.mp3", 10, 5),
            meta("/m/b.mp3", 11, 5),
            meta("/m/c.mp3", 10, 6),
            meta("/m/new.mp3", 3, 1),
        ];
        let p = plan(&mut k, &HashMap::new(), files, &[]);
        assert_eq!(p.reused.len(), 1, "a.mp3 inchangé");
        let mut r: Vec<_> = p
            .to_read
            .iter()
            .map(|f| f.path.to_string_lossy().to_string())
            .collect();
        r.sort();
        assert_eq!(
            r,
            ["/m/b.mp3", "/m/c.mp3", "/m/new.mp3"],
            "taille changée, date changée, nouveau"
        );
        // d.mp3 a disparu du disque : retiré
        assert!(p.reused.iter().all(|t| t.path != "/m/d.mp3"));
    }

    #[test]
    fn plan_migre_un_index_sans_taille_sans_relecture() {
        let mut k = known(vec![track("/m/a.mp3", 0, 5)]);
        let p = plan(&mut k, &HashMap::new(), vec![meta("/m/a.mp3", 99, 5)], &[]);
        assert!(p.to_read.is_empty());
        assert_eq!(p.reused[0].size, 99);
    }

    #[test]
    fn plan_garde_les_morceaux_d_un_dossier_injoignable() {
        let mut k = known(vec![
            track("/reseau/a.mp3", 1, 1),
            track("/local/b.mp3", 1, 1),
        ]);
        let p = plan(&mut k, &HashMap::new(), vec![], &["/reseau".to_string()]);
        assert_eq!(p.reused.len(), 1);
        assert_eq!(p.reused[0].path, "/reseau/a.mp3");
    }

    #[test]
    fn plan_ignore_un_fichier_illisible_inchange_mais_le_relit_s_il_change() {
        let mut bad = HashMap::new();
        bad.insert("/m/x.mp3".to_string(), [7, 3]);
        let p = plan(&mut HashMap::new(), &bad, vec![meta("/m/x.mp3", 7, 3)], &[]);
        assert!(p.to_read.is_empty() && p.reused.is_empty());
        let p = plan(&mut HashMap::new(), &bad, vec![meta("/m/x.mp3", 8, 3)], &[]);
        assert_eq!(p.to_read.len(), 1);
    }

    fn lib_of(d: &Path) -> Library {
        Library {
            folders: vec![d.to_string_lossy().to_string()],
            ..Default::default()
        }
    }

    #[test]
    fn scan_complet_puis_incremental_avec_fichier_corrompu() {
        let d = temp("scan");
        for n in ["a", "b", "c"] {
            fake_mp3(&d.join(format!("{n}.mp3")), None);
        }
        std::fs::write(d.join("casse.mp3"), b"ceci n'est pas de l'audio").unwrap();
        std::fs::write(d.join("notes.txt"), b"ignore").unwrap();
        let mut lib = lib_of(&d);
        let s = lib.scan(&|_| {});
        assert_eq!(
            (s.read, s.failed, lib.tracks.len()),
            (4, 1, 3),
            "le fichier corrompu est ignoré sans bloquer"
        );
        let s = lib.scan(&|_| {});
        assert_eq!(
            (s.read, s.reused),
            (0, 3),
            "rien n'est relu, pas même le fichier corrompu"
        );
        // un fichier modifié (taille) et un fichier ajouté sont relus, un fichier supprimé disparaît
        let mut data = std::fs::read(d.join("a.mp3")).unwrap();
        data.extend(vec![0u8; 16]);
        std::fs::write(d.join("a.mp3"), data).unwrap();
        fake_mp3(&d.join("d.mp3"), None);
        std::fs::remove_file(d.join("b.mp3")).unwrap();
        let s = lib.scan(&|_| {});
        assert_eq!(s.read, 2);
        let names: Vec<_> = lib.tracks.iter().map(|t| t.title.clone()).collect();
        assert_eq!(names.len(), 3);
        assert!(!names.contains(&"b".to_string()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn dossier_deconnecte_garde_la_bibliotheque_et_la_retrouve() {
        let d = temp("offline");
        fake_mp3(&d.join("a.mp3"), None);
        let mut lib = lib_of(&d);
        lib.scan(&|_| {});
        assert_eq!(lib.tracks.len(), 1);
        let moved = d.with_extension("parti");
        std::fs::rename(&d, &moved).unwrap();
        lib.scan(&|_| {});
        assert_eq!(
            (lib.tracks.len(), lib.offline.len()),
            (1, 1),
            "dossier injoignable : morceaux conservés"
        );
        std::fs::rename(&moved, &d).unwrap();
        let s = lib.scan(&|_| {});
        assert_eq!((lib.tracks.len(), lib.offline.len(), s.read), (1, 0, 0));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bibliotheque_vide_ou_sans_dossier() {
        let mut lib = Library::default();
        assert_eq!(lib.scan(&|_| {}), ScanStats::default());
        let d = temp("vide-lib");
        let mut lib = lib_of(&d);
        lib.scan(&|_| {});
        assert!(lib.tracks.is_empty() && lib.offline.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn surveillance_ajout_modification_suppression() {
        let d = temp("watch");
        fake_mp3(&d.join("a.mp3"), None);
        let mut lib = lib_of(&d);
        lib.scan(&|_| {});
        let folders = lib.folders.clone();
        // ajout d'un fichier, d'un dossier entier, et chemin hors bibliothèque
        fake_mp3(&d.join("b.mp3"), None);
        std::fs::create_dir_all(d.join("sous")).unwrap();
        fake_mp3(&d.join("sous").join("c.mp3"), None);
        let ch = read_changes(
            &[
                d.join("b.mp3"),
                d.join("sous"),
                PathBuf::from("/ailleurs/z.mp3"),
                d.join("notes.txt"),
            ],
            &folders,
        );
        assert!(lib.apply_changes(ch));
        assert_eq!(lib.tracks.len(), 3);
        // doublon : pas de second exemplaire
        let ch = read_changes(&[d.join("b.mp3"), d.join("b.mp3")], &folders);
        lib.apply_changes(ch);
        assert_eq!(lib.tracks.len(), 3);
        // suppression d'un fichier puis d'un dossier
        std::fs::remove_file(d.join("a.mp3")).unwrap();
        std::fs::remove_dir_all(d.join("sous")).unwrap();
        let ch = read_changes(
            &[
                d.join("a.mp3"),
                d.join("sous").join("c.mp3"),
                d.join("sous"),
            ],
            &folders,
        );
        assert!(lib.apply_changes(ch));
        assert_eq!(lib.tracks.len(), 1);
        assert!(!lib.apply_changes(Vec::new()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cles_de_miniature_pochette_integree() {
        let mut a = LocalTrack {
            path: "/m/a.mp3".into(),
            album: "Al".into(),
            album_artist: "Ar".into(),
            size: 10,
            mtime: 1,
            ..Default::default()
        };
        let k1 = own_key(&a);
        a.size = 11;
        assert_ne!(k1, own_key(&a), "fichier modifié : nouvelle clé");
        let b = LocalTrack {
            path: "/m/b.mp3".into(),
            ..a.clone()
        };
        assert_ne!(own_key(&a), own_key(&b));
        assert_eq!(
            album_only_key(&a),
            album_only_key(&b),
            "même album : même clé d'album"
        );
    }

    #[test]
    fn meme_chemin_deux_fois_dans_un_lot_ne_plante_pas_et_ne_duplique_pas() {
        let d = temp("doublon");
        fake_mp3(&d.join("a.mp3"), None);
        let mut lib = lib_of(&d);
        lib.scan(&|_| {});
        let folders = lib.folders.clone();
        // dossier parent signalé avec son fichier neuf : cas courant à la copie d'un dossier sous Windows
        std::fs::create_dir_all(d.join("sous")).unwrap();
        fake_mp3(&d.join("sous").join("c.mp3"), None);
        let ch = read_changes(
            &[
                d.join("sous"),
                d.join("sous").join("c.mp3"),
                d.join("sous").join("c.mp3"),
            ],
            &folders,
        );
        assert_eq!(ch.len(), 1, "une seule modification par chemin");
        assert!(lib.apply_changes(ch));
        assert_eq!(lib.tracks.len(), 2);
        // même chemin deux fois dans la liste de modifications elle-même : dernier exemplaire retenu
        let t = lib
            .tracks
            .iter()
            .find(|t| t.path.ends_with("c.mp3"))
            .unwrap()
            .clone();
        let mut t2 = t.clone();
        t2.title = "second".into();
        let twice = vec![
            Change::Upsert(Box::new(LocalTrack {
                path: "/nouveau/z.mp3".into(),
                ..t.clone()
            })),
            Change::Upsert(Box::new(LocalTrack {
                path: "/nouveau/z.mp3".into(),
                ..t2
            })),
        ];
        assert!(lib.apply_changes(twice));
        assert_eq!(
            lib.tracks
                .iter()
                .filter(|t| t.path == "/nouveau/z.mp3")
                .count(),
            1
        );
        assert_eq!(
            lib.tracks
                .iter()
                .find(|t| t.path == "/nouveau/z.mp3")
                .unwrap()
                .title,
            "second"
        );
        // ajout puis suppression de ce même dossier dans un lot : l'index reste cohérent
        let mix = vec![
            Change::Upsert(Box::new(LocalTrack {
                path: "/tmp-x/a.mp3".into(),
                ..t.clone()
            })),
            Change::Remove("/tmp-x".into()),
            Change::Upsert(Box::new(LocalTrack {
                path: "/tmp-x/b.mp3".into(),
                ..t
            })),
        ];
        lib.apply_changes(mix);
        assert_eq!(
            lib.tracks
                .iter()
                .filter(|t| t.path.starts_with("/tmp-x"))
                .count(),
            1
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 90])
        });
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn miniature_reduite_mise_en_cache_et_bornee() {
        let d = temp("thumb");
        let song = d.join("a.mp3");
        fake_mp3(&song, None);
        std::fs::write(d.join("cover.png"), png(900, 600)).unwrap();
        let mut lib = lib_of(&d);
        lib.scan(&|_| {});
        let t = lib.tracks[0].clone();
        let cache = d.join("cache");
        let (jpg, mime) = thumbnail_in(&cache, &t).unwrap();
        assert_eq!(mime, "image/jpeg");
        let im = image::load_from_memory(&jpg).unwrap();
        assert!(
            im.width() <= THUMB && im.height() <= THUMB && im.width() > 0,
            "{}x{}",
            im.width(),
            im.height()
        );
        assert!(jpg.len() < std::fs::metadata(d.join("cover.png")).unwrap().len() as usize);
        // deuxième appel : servi depuis le disque (aucune nouvelle miniature)
        assert_eq!(thumbnail_in(&cache, &t).unwrap().0, jpg);
        let count = || std::fs::read_dir(&cache).unwrap().count();
        assert_eq!(count(), 1);
        // pochette remplacée dans le dossier : nouvelle clé, l'ancienne miniature n'est pas resservie
        std::fs::write(d.join("cover.png"), png(400, 400)).unwrap();
        let (new, _) = thumbnail_in(&cache, &t).unwrap();
        assert_ne!(new, jpg);
        assert_eq!(count(), 2);
        // élagage : sous la limite rien ne bouge, au-dessus les plus anciennes partent
        assert_eq!(prune_cache(&cache, 1 << 30), 0);
        for i in 0..10 {
            std::fs::write(cache.join(format!("x{i}.jpg")), vec![0u8; 1000]).unwrap();
        }
        assert!(prune_cache(&cache, 5000) > 0);
        let left: u64 = std::fs::read_dir(&cache)
            .unwrap()
            .flatten()
            .map(|e| e.metadata().unwrap().len())
            .sum();
        assert!(left <= 5000, "{left}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn miniature_d_une_image_corrompue_ou_demesuree() {
        assert!(make_thumb(b"pas une image").is_none());
        assert!(make_thumb(&[]).is_none());
        let mut p = png(8, 8);
        p.truncate(p.len() / 2);
        assert!(make_thumb(&p).is_none());
    }
}
