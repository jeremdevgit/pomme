// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Paroles : fichier .lrc ou étiquette pour les morceaux locaux, sinon LRCLIB
//! (base de paroles synchronisées libre et gratuite, https://lrclib.net).

use serde_json::{json, Value};
use std::time::Duration;

pub struct LyricsRequest {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub local_path: Option<String>,
    pub key: String,
}

/// Configuration TLS commune : fournisseur cryptographique ring, choisi explicitement.
#[allow(deprecated)] // rustls déprécie ring faute de post-quantique ; c'était déjà le fournisseur de ureq 3.5
pub fn tls() -> ureq::tls::TlsConfig {
    ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .build()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(tls())
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent(concat!(
            "Pomme/",
            env!("CARGO_PKG_VERSION"),
            " (lecteur de musique libre)"
        ))
        .build()
        .into()
}

/// Texte LRC : au moins un horodatage `[m:ss]`, `[m:ss.xx]` ou `[m:ss:xx]` (même règle que
/// `parseLRC` dans ui/app.js ; `[ar:…]`, `[offset:…]` ou `[2:Refrain]` ne comptent pas).
fn is_synced(s: &str) -> bool {
    s.split('[').skip(1).any(|r| {
        let Some((inner, _)) = r.split_once(']') else {
            return false;
        };
        let Some((min, rest)) = inner.split_once(':') else {
            return false;
        };
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
        let (sec, frac) = match rest.find(['.', ':']) {
            Some(i) => (&rest[..i], Some(&rest[i + 1..])),
            None => (rest, None),
        };
        digits(min) && (1..=2).contains(&sec.len()) && digits(sec) && frac.is_none_or(digits)
    })
}

#[cfg(test)]
mod tests {
    use super::is_synced;

    #[test]
    fn detecte_les_paroles_horodatees() {
        assert!(is_synced("[00:01.00]a"));
        assert!(is_synced("[ar:X]\n[offset:200]\n[01:02:50]b"));
        assert!(is_synced("\u{feff}[00:01]a"));
        assert!(!is_synced("[ar:X]\n[ti:Y]\nparoles simples"));
        assert!(!is_synced(""));
        assert!(!is_synced("Couplet [1: refrain]"));
        assert!(!is_synced("[2:Chorus]\nparoles simples"));
        assert!(!is_synced("[00:xx]a\n[1:234]b\n[1:02.]c"));
        assert!(is_synced("[00:01.123]a"));
        assert!(is_synced("[ar:X]\n[2:Chorus]\n[00:01]a"));
    }
}

/// `{ synced, plain, source }` (synced = texte LRC horodaté)
pub fn lyrics(r: &LyricsRequest) -> Value {
    if let Some(p) = &r.local_path {
        if let Some(text) = crate::library::local_lyrics(p) {
            let synced = is_synced(&text);
            return json!({
                "synced": if synced { Some(&text) } else { None },
                "plain": if synced { None } else { Some(&text) },
                "source": "fichier",
            });
        }
    }
    if r.title.is_empty() || r.title.len() > 300 || r.artist.len() > 300 {
        return Value::Null;
    }
    let a = agent();
    let mut req = a
        .get("https://lrclib.net/api/get")
        .query("track_name", &r.title)
        .query("artist_name", &r.artist);
    if !r.album.is_empty() {
        req = req.query("album_name", &r.album);
    }
    if r.duration > 0.0 {
        req = req.query("duration", format!("{}", r.duration.round() as u64));
    }
    let found = req.call().ok().and_then(|res| {
        res.into_body()
            .read_to_string()
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
    });
    let found = found
        .filter(|v| v["syncedLyrics"].is_string() || v["plainLyrics"].is_string())
        .or_else(|| {
            // recherche plus souple (titre et artiste seulement)
            a.get("https://lrclib.net/api/search")
                .query("track_name", &r.title)
                .query("artist_name", &r.artist)
                .call()
                .ok()
                .and_then(|res| {
                    res.into_body()
                        .read_to_string()
                        .ok()
                        .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
                })
                .and_then(|list| {
                    list.iter()
                        .find(|v| v["syncedLyrics"].is_string())
                        .or(list.first())
                        .cloned()
                })
        });
    match found {
        Some(v) => json!({
            "synced": v["syncedLyrics"],
            "plain": v["plainLyrics"],
            "source": "LRCLIB",
        }),
        None => Value::Null,
    }
}
