// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Paroles synchronisées des fichiers locaux : décodage du texte d'un fichier
//! `.lrc` (UTF-8 avec ou sans BOM, UTF-16) et conversion des paroles
//! synchronisées d'une étiquette ID3v2 (SYLT) en texte LRC. L'analyse des
//! lignes horodatées elle-même est faite côté interface (`parseLRC`).

/// Taille maximale lue pour un fichier de paroles.
pub const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Texte d'un fichier `.lrc` : retire le BOM, lit l'UTF-16 (avec BOM) et
/// remplace les octets invalides plutôt que de refuser le fichier.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |b: &[u8], le: bool| {
        let units: Vec<u16> = b
            .chunks_exact(2)
            .map(|c| {
                if le {
                    u16::from_le_bytes([c[0], c[1]])
                } else {
                    u16::from_be_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// `[mm:ss.cc]` pour un instant en millisecondes.
fn stamp(ms: u32) -> String {
    let cs = ms / 10;
    format!("[{:02}:{:02}.{:02}]", cs / 6000, cs / 100 % 60, cs % 100)
}

/// Texte LRC d'une liste (millisecondes, texte) issue d'une étiquette SYLT.
/// Les entrées sont souvent des syllabes (karaoké) : une nouvelle ligne ne
/// commence que lorsque le texte débute par `\n` ou `\r` (norme ID3) ; sinon
/// il est ajouté à la ligne en cours. Triées par instant (tri stable).
pub fn from_sync_ms(content: &[(u32, String)]) -> String {
    let mut rows: Vec<&(u32, String)> = content.iter().collect();
    rows.sort_by_key(|r| r.0);
    let mut lines: Vec<(u32, String)> = Vec::new();
    for (t, s) in rows {
        let new_line = s.starts_with(['\n', '\r']);
        let text = s.replace(['\r', '\n'], " ");
        match lines.last_mut() {
            Some(last) if !new_line => last.1.push_str(&text),
            _ => lines.push((*t, text)),
        }
    }
    lines
        .iter()
        .map(|(t, s)| format!("{}{}\n", stamp(*t), s.trim()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_retire_le_bom_utf8() {
        assert_eq!(decode(b"\xEF\xBB\xBF[00:01.00]a"), "[00:01.00]a");
    }

    #[test]
    fn decode_sans_bom_et_unicode() {
        assert_eq!(
            decode("[00:01.00]été 日本語 🎵".as_bytes()),
            "[00:01.00]été 日本語 🎵"
        );
    }

    #[test]
    fn decode_utf16_avec_bom() {
        let mut le = vec![0xFF, 0xFE];
        le.extend("[00:01.00]é".encode_utf16().flat_map(|u| u.to_le_bytes()));
        assert_eq!(decode(&le), "[00:01.00]é");
        let mut be = vec![0xFE, 0xFF];
        be.extend("[00:01.00]é".encode_utf16().flat_map(|u| u.to_be_bytes()));
        assert_eq!(decode(&be), "[00:01.00]é");
    }

    #[test]
    fn decode_donnees_corrompues_sans_panique() {
        assert!(decode(&[0xFF, 0xFF, 0x00]).len() > 0);
        assert_eq!(decode(&[]), "");
        assert!(decode(b"\xEF\xBB\xBF\xFF\xFE").contains('\u{FFFD}'));
        assert_eq!(decode(&[0xFF, 0xFE, 0x41]), "");
    }

    #[test]
    fn horodatage() {
        assert_eq!(stamp(0), "[00:00.00]");
        assert_eq!(stamp(61_230), "[01:01.23]");
        assert_eq!(stamp(6_000_000), "[100:00.00]");
        assert_eq!(stamp(u32::MAX), "[71582:47.29]");
    }

    #[test]
    fn sylt_vers_lrc_trie_et_nettoye() {
        let c = vec![
            (5000, "\ndeux ".to_string()),
            (1500, "un".to_string()),
            (9000, "\n".to_string()),
        ];
        assert_eq!(
            from_sync_ms(&c),
            "[00:01.50]un\n[00:05.00]deux\n[00:09.00]\n"
        );
        assert_eq!(from_sync_ms(&[]), "");
    }

    #[test]
    fn sylt_syllabique_regroupe_en_lignes() {
        let c: Vec<(u32, String)> = [
            (1000, "Ha"),
            (1300, "ppy "),
            (1600, "birth"),
            (1900, "day"),
            (3000, "\nTo "),
            (3400, "you"),
            (5000, "\r\nEnd"),
        ]
        .iter()
        .map(|(t, s)| (*t, s.to_string()))
        .collect();
        assert_eq!(
            from_sync_ms(&c),
            "[00:01.00]Happy birthday\n[00:03.00]To you\n[00:05.00]End\n"
        );
    }
}
