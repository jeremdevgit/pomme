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
    "flac", "mp3", "mp2", "mp1", "m4a", "m4b", "mp4", "aac", "alac", "wav", "wave", "aif", "aiff", "aifc", "ogg", "oga", "mka", "webm", "caf",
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
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub folders: Vec<String>,
    pub tracks: Vec<LocalTrack>,
    /// fichiers glissés dans la fenêtre : lus sans être ajoutés à la bibliothèque
    #[serde(skip)]
    pub extra: Vec<LocalTrack>,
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
        self.tracks.iter().chain(self.extra.iter()).find(|t| t.id == id)
    }

    /// Analyse les dossiers ; `progress` reçoit le nombre de fichiers traités.
    pub fn scan(&mut self, progress: &dyn Fn(usize)) {
        let known: HashMap<String, LocalTrack> = self.tracks.drain(..).map(|t| (t.path.clone(), t)).collect();
        let mut files = Vec::new();
        for f in &self.folders {
            walk(Path::new(f), &mut files, 0);
        }
        files.sort();
        files.dedup();
        let mut out = Vec::with_capacity(files.len());
        for (n, path) in files.iter().enumerate() {
            let p = path.to_string_lossy().to_string();
            let mtime = std::fs::metadata(path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            match known.get(&p) {
                Some(t) if t.mtime == mtime => {
                    // une pochette a pu être ajoutée au dossier depuis la dernière analyse
                    let mut t = t.clone();
                    if !t.art {
                        t.art = folder_cover(path).is_some();
                    }
                    out.push(t);
                }
                _ => {
                    // étiquettes malformées : le fichier est ignoré, l'analyse continue
                    let read = std::panic::catch_unwind(|| read_track(path, mtime)).ok().flatten();
                    if let Some(t) = read {
                        out.push(t);
                    }
                }
            }
            if n % 50 == 0 {
                progress(n);
            }
        }
        out.sort_by(|a, b| {
            (a.album_artist.to_lowercase(), a.album.to_lowercase(), a.disc, a.track)
                .cmp(&(b.album_artist.to_lowercase(), b.album.to_lowercase(), b.disc, b.track))
        });
        self.tracks = out;
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 12 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() => walk(&p, out, depth + 1),
            Ok(t) if t.is_file() => {
                let ok = p
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()));
                if ok {
                    out.push(p);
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
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let get = |f: &dyn Fn(&lofty::tag::Tag) -> Option<String>| tag.and_then(f).unwrap_or_default();
    let p = path.to_string_lossy().to_string();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let format = match tagged.file_type() {
        lofty::file::FileType::Flac => "FLAC".to_string(),
        lofty::file::FileType::Mpeg => "MP3".to_string(),
        lofty::file::FileType::Wav => "WAV".to_string(),
        lofty::file::FileType::Aiff => "AIFF".to_string(),
        lofty::file::FileType::Vorbis => "Vorbis".to_string(),
        lofty::file::FileType::Mp4 => {
            // ALAC ou AAC selon le débit : un ALAC dépasse largement 400 kb/s
            if props.audio_bitrate().unwrap_or(0) > 400 { "ALAC".into() } else { "AAC".into() }
        }
        _ => ext.to_uppercase(),
    };
    let lossless = matches!(format.as_str(), "FLAC" | "ALAC" | "WAV" | "AIFF" | "CAF");
    let gain = tag
        .and_then(|t| t.get_string(lofty::tag::ItemKey::ReplayGainTrackGain))
        .and_then(|s| s.trim().trim_end_matches("dB").trim().replace(',', ".").parse::<f32>().ok())
        .unwrap_or(0.0);
    let artist = get(&|t| t.artist().map(|s| s.to_string()));
    Some(LocalTrack {
        id: id_of(&p),
        title: Some(get(&|t| t.title().map(|s| s.to_string()))).filter(|s| !s.is_empty()).unwrap_or(stem),
        album_artist: Some(get(&|t| t.get_string(lofty::tag::ItemKey::AlbumArtist).map(|s| s.to_string())))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| artist.clone()),
        artist,
        // fichier sans étiquette d'album : le nom de son dossier (sinon tout finit dans « Sans album »)
        album: Some(get(&|t| t.album().map(|s| s.to_string())))
            .filter(|s| !s.is_empty())
            .or_else(|| path.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().to_string()))
            .unwrap_or_default(),
        genre: get(&|t| t.genre().map(|s| s.to_string())),
        year: tag.and_then(|t| t.date()).map(|d| d.year as u32).unwrap_or(0),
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
        path: p,
    })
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
    std::panic::catch_unwind(|| read_track(path, 0)).ok().flatten()
}

/// Pochette intégrée (ou fichier cover/folder.jpg du dossier).
pub fn artwork(path: &str) -> Option<(Vec<u8>, &'static str)> {
    if let Ok(tagged) = lofty::read_from_path(path) {
        if let Some(pic) = tagged.primary_tag().or_else(|| tagged.first_tag()).and_then(|t| t.pictures().first().cloned()) {
            let mime = match pic.mime_type() {
                Some(lofty::picture::MimeType::Png) => "image/png",
                _ => "image/jpeg",
            };
            return Some((pic.data().to_vec(), mime));
        }
    }
    let cover = folder_cover(Path::new(path))?;
    let png = cover.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    std::fs::read(&cover).ok().map(|b| (b, if png { "image/png" } else { "image/jpeg" }))
}

/// Image de pochette posée dans le dossier du morceau (noms usuels ; Windows
/// ne distingue pas les majuscules).
fn folder_cover(track: &Path) -> Option<PathBuf> {
    let dir = track.parent()?;
    ["cover.jpg", "cover.jpeg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png", "albumart.jpg"]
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
    let is_mp3 = Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("mp3"));
    if is_mp3 {
        return mp3_tag_lyrics(path);
    }
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    tag.get_string(lofty::tag::ItemKey::Lyrics).map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

/// Contenu d'un fichier .lrc (taille bornée, BOM et UTF-16 gérés) ; `None` si absent ou vide.
fn read_lrc_file(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(crate::lrc::MAX_BYTES).read_to_end(&mut bytes).ok()?;
    Some(crate::lrc::decode(&bytes)).filter(|s| !s.trim().is_empty())
}

/// Paroles de l'étiquette ID3v2 d'un MP3 (lecture unique) : SYLT en millisecondes
/// converti en LRC (de préférence le type « paroles »), sinon USLT.
fn mp3_tag_lyrics(path: &str) -> Option<String> {
    use lofty::config::ParseOptions;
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
                if let Ok(sylt) = SynchronizedTextFrame::parse(&b.data, b.flags()) {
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
    let best = synced.iter().find(|s| s.content_type == SyncTextContentType::Lyrics).or(synced.first());
    best.map(|s| crate::lrc::from_sync_ms(&s.content)).or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::config::WriteOptions;
    use lofty::id3::v2::{BinaryFrame, FrameId, Id3v2Tag, SyncTextContentType, SynchronizedTextFrame, TimestampFormat};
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
        std::fs::write(song.with_extension("lrc"), b"\xEF\xBB\xBF[00:01.00]Bonjour\r\n[00:02.50]Monde").unwrap();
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

    fn sylt_frame(kind: SyncTextContentType, content: Vec<(u32, String)>) -> lofty::id3::v2::Frame<'static> {
        let f = SynchronizedTextFrame::new(TextEncoding::UTF8, *b"fra", TimestampFormat::MS, kind, None, content);
        lofty::id3::v2::Frame::Binary(BinaryFrame::new(FrameId::new("SYLT").unwrap(), f.as_bytes(WriteOptions::default()).unwrap()))
    }

    #[test]
    fn sylt_syllabique_et_preference_du_type_paroles() {
        let d = temp("syl");
        let song = d.join("c.mp3");
        let other = vec![(500, "Chords".to_string())];
        let syl: Vec<(u32, String)> = [(1000, "Ha"), (1300, "ppy"), (2000, "\nto"), (2300, " you")].iter().map(|(t, s)| (*t, s.to_string())).collect();
        let mut tag = Id3v2Tag::new();
        tag.insert(sylt_frame(SyncTextContentType::Chord, other));
        tag.insert(sylt_frame(SyncTextContentType::Lyrics, syl));
        fake_mp3(&song, Some(tag));
        let t = local_lyrics(&song.to_string_lossy()).unwrap();
        assert_eq!(t, "[00:01.00]Happy\n[00:02.00]to you\n");
        let _ = std::fs::remove_dir_all(&d);
    }
}
