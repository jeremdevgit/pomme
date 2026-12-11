// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Fondu enchaîné entre deux morceaux locaux : calculs purs (durée réellement utilisée, gains à
//! puissance constante, mélange de blocs stéréo entrelacés). Le moteur audio s'en sert sans que
//! rien de ce fichier ne touche à la carte son, d'où des tests sans matériel.

/// Durée maximale réglable (secondes). 0 = désactivé (réglage par défaut : lecture sans trou, comme avant).
pub const MAX_SECS: f32 = 12.0;

/// Valeur reçue de l'interface ramenée dans 0..=12 (NaN et infinis donnent 0).
pub fn clamp_secs(s: f32) -> f32 {
    if s.is_finite() {
        s.clamp(0.0, MAX_SECS)
    } else {
        0.0
    }
}

/// Nombre de trames du fondu : jamais plus de la moitié du morceau (un morceau court ne disparaît
/// pas), 0 si le fondu est désactivé ou si la durée du morceau est inconnue.
pub fn effective_frames(secs: f32, rate: u32, duration_frames: u64) -> u64 {
    if clamp_secs(secs) <= 0.0 || rate == 0 || duration_frames == 0 {
        return 0;
    }
    ((clamp_secs(secs) as f64 * rate as f64) as u64).min(duration_frames / 2)
}

/// Trame à partir de laquelle le fondu commence.
pub fn start_frame(duration_frames: u64, fade_frames: u64) -> u64 {
    duration_frames.saturating_sub(fade_frames)
}

/// Gains (sortant, entrant) à la trame `i` d'un fondu de `n` trames : cos/sin, la puissance totale
/// reste constante (pas de creux de volume au milieu).
pub fn gains(i: u64, n: u64) -> (f32, f32) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let x = (i.min(n) as f64 / n as f64) * std::f64::consts::FRAC_PI_2;
    (x.cos() as f32, x.sin() as f32)
}

/// Mélange deux blocs stéréo entrelacés. `done` : trames déjà écoulées dans le fondu, `total` :
/// durée du fondu. Si `next` est plus court que `cur`, le reste est complété par du silence.
pub fn mix_chunk(cur: &[f32], next: &[f32], done: u64, total: u64) -> Vec<f32> {
    let frames = cur.len() / 2;
    let mut out = Vec::with_capacity(cur.len());
    for f in 0..frames {
        let (go, gi) = gains(done + f as u64, total);
        for c in 0..2 {
            let a = cur[f * 2 + c];
            let b = next.get(f * 2 + c).copied().unwrap_or(0.0);
            out.push(a * go + b * gi);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duree_bornee() {
        assert_eq!(clamp_secs(-3.0), 0.0);
        assert_eq!(clamp_secs(50.0), 12.0);
        assert_eq!(clamp_secs(f32::NAN), 0.0);
        assert_eq!(clamp_secs(f32::INFINITY), 0.0);
        assert_eq!(clamp_secs(4.5), 4.5);
    }

    #[test]
    fn desactive_par_defaut_ou_sans_duree() {
        assert_eq!(effective_frames(0.0, 48000, 10_000_000), 0);
        assert_eq!(effective_frames(5.0, 48000, 0), 0);
        assert_eq!(effective_frames(5.0, 0, 1000), 0);
    }

    #[test]
    fn un_morceau_court_garde_la_moitie_de_sa_duree() {
        // 4 s de musique à 48 kHz et 12 s de fondu : 2 s au plus
        assert_eq!(effective_frames(12.0, 48000, 4 * 48000), 2 * 48000);
        // morceau long : la durée demandée
        assert_eq!(effective_frames(6.0, 48000, 200 * 48000), 6 * 48000);
        assert_eq!(start_frame(200 * 48000, 6 * 48000), 194 * 48000);
        assert_eq!(start_frame(10, 50), 0);
    }

    #[test]
    fn puissance_constante_et_extremites() {
        assert_eq!(gains(0, 1000), (1.0, 0.0));
        let (o, i) = gains(1000, 1000);
        assert!(o.abs() < 1e-6 && (i - 1.0).abs() < 1e-6);
        let mut prev = (1.0f32, 0.0f32);
        for k in 0..=1000 {
            let (o, i) = gains(k, 1000);
            assert!(
                (o * o + i * i - 1.0).abs() < 1e-5,
                "puissance constante à {k}"
            );
            assert!(
                o <= prev.0 + 1e-6 && i >= prev.1 - 1e-6,
                "sortant décroît, entrant croît"
            );
            prev = (o, i);
        }
        assert_eq!(
            gains(5, 0),
            (0.0, 1.0),
            "fondu de longueur nulle : on passe directement au suivant"
        );
        assert_eq!(
            gains(5000, 1000),
            gains(1000, 1000),
            "au-delà du fondu les gains restent fixes"
        );
    }

    #[test]
    fn melange_de_blocs() {
        let cur = vec![1.0f32; 8]; // 4 trames
        let next = vec![0.5f32; 4]; // 2 trames seulement : complété par du silence
        let m = mix_chunk(&cur, &next, 0, 4);
        assert_eq!(m.len(), 8);
        assert!(
            (m[0] - 1.0).abs() < 1e-6,
            "premier échantillon : uniquement le morceau sortant"
        );
        assert!(m[6] < m[0], "le sortant s'éteint");
        // aucun dépassement quand les deux morceaux sont à pleine échelle
        let m = mix_chunk(&vec![1.0; 2000], &vec![1.0; 2000], 0, 1000);
        assert!(m.iter().all(|v| *v <= 1.4143));
        assert!(mix_chunk(&[], &[1.0, 1.0], 0, 10).is_empty());
    }
}
