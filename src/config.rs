// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Réglages natifs (fenêtre, démarrage, accélération graphique). Les réglages
//! de l'interface (volume, égaliseur…) sont gardés par l'interface elle-même.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// rendu par la carte graphique (plus de mémoire, défilement plus doux sur les grands écrans)
    pub gpu: bool,
    /// fermer la fenêtre garde Pomme dans la zone de notification
    pub close_to_tray: bool,
    pub autostart: bool,
    /// statut « Écoute » sur Discord
    pub discord: bool,
    /// identifiant de l'application Discord qui porte le nom et l'icône affichés
    pub discord_id: String,
    /// recherche automatique des mises à jour (au lancement puis toutes les 24 h)
    pub auto_update: bool,
    /// taille de l'interface en % (0 : automatique selon l'écran)
    pub ui_scale: u32,
    /// la fenêtre rouvre à la même place et à la même taille
    pub remember_window: bool,
    /// dernière position et taille de la fenêtre ; illisible (fichier abîmé) : ignorée seule,
    /// les autres réglages sont gardés
    #[serde(default, deserialize_with = "lenient_geom")]
    pub window: Option<WindowGeom>,
    /// mini-lecteur au premier plan
    pub mini_on_top: bool,
    /// réduire la fenêtre la range dans la zone de notification
    pub minimize_to_tray: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeom {
    /// coin supérieur gauche, en pixels de l'écran (sert à retrouver l'écran)
    pub x: i32,
    pub y: i32,
    /// taille en unités logiques (pixels à 100 %) : indépendante de l'échelle de l'écran, elle
    /// ne grandit ni ne rétrécit quand la fenêtre change d'écran ou à chaque lancement
    pub w: f64,
    pub h: f64,
    pub maximized: bool,
}

impl WindowGeom {
    /// Taille de la zone cliente en pixels physiques, rapportée à l'échelle de son écran.
    pub fn from_physical(
        x: i32,
        y: i32,
        w: u32,
        h: u32,
        scale: f64,
        maximized: bool,
    ) -> WindowGeom {
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        WindowGeom {
            x,
            y,
            w: w as f64 / scale,
            h: h as f64 / scale,
            maximized,
        }
    }

    /// Taille en pixels physiques sur un écran à l'échelle `scale` (arrondi comme tao).
    /// (tao fait cette conversion lui-même au rétablissement : utilisée par les tests.)
    #[cfg(test)]
    pub fn physical_size(&self, scale: f64) -> (u32, u32) {
        (
            (self.w * scale).round() as u32,
            (self.h * scale).round() as u32,
        )
    }
}

fn lenient_geom<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<WindowGeom>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).ok())
}

/// Tailles d'interface proposées (en %) ; 0 = automatique.
pub const UI_SCALES: [u32; 7] = [0, 80, 90, 100, 110, 125, 150];

/// Taille d'interface acceptée : une valeur inconnue revient à l'automatique.
pub fn valid_scale(v: u32) -> u32 {
    if UI_SCALES.contains(&v) {
        v
    } else {
        0
    }
}

/// Une fenêtre mémorisée n'est rétablie que si sa barre de titre tombe sur un écran
/// actuellement branché (écran débranché, résolution changée) et si sa taille est plausible.
pub fn geom_visible(g: &WindowGeom, screens: &[(i32, i32, u32, u32)]) -> bool {
    if !(g.w.is_finite() && g.h.is_finite())
        || g.w < 320.0
        || g.h < 300.0
        || g.w > 20_000.0
        || g.h > 20_000.0
    {
        return false;
    }
    // bande de 120 × 32 px en haut de la fenêtre, là où on l'attrape
    let (bx, by, bw, bh) = (g.x as i64 + 40, g.y as i64, 120i64, 32i64);
    screens.iter().any(|&(x, y, w, h)| {
        let (x, y, w, h) = (x as i64, y as i64, w as i64, h as i64);
        bx < x + w && bx + bw > x && by < y + h && by + bh > y
    })
}

/// Aucune application Discord par défaut : le statut demande un identifiant choisi par l'utilisateur.
pub const DISCORD_ID: &str = "";

impl Default for Config {
    fn default() -> Self {
        Config {
            gpu: true,
            close_to_tray: true,
            autostart: false,
            discord: false,
            discord_id: DISCORD_ID.into(),
            auto_update: true,
            ui_scale: 0,
            remember_window: true,
            window: None,
            mini_on_top: true,
            minimize_to_tray: false,
        }
    }
}

pub fn dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(if std::env::var_os("POMME_TEST").is_some() {
            "PommeTest"
        } else {
            "Pomme"
        })
}

impl Config {
    fn path() -> PathBuf {
        dir().join("config.json")
    }

    pub fn load() -> Config {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
            .map(|mut c| {
                // identifiant vide : application Discord de Pomme
                if c.discord_id.trim().is_empty() {
                    c.discord_id = DISCORD_ID.into();
                }
                c.ui_scale = valid_scale(c.ui_scale);
                c
            })
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        if let Ok(j) = serde_json::to_vec_pretty(self) {
            let p = Self::path();
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, j).is_ok() {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Lancement avec Windows, réduit dans la zone de notification.
pub fn set_autostart(on: bool) {
    use windows_sys::Win32::System::Registry::HKEY_CURRENT_USER;
    match (on, std::env::current_exe()) {
        (true, Ok(exe)) => {
            crate::sys::reg_set_str(
                HKEY_CURRENT_USER,
                RUN_KEY,
                "Pomme",
                &format!("\"{}\" --minimized", exe.display()),
            );
        }
        _ => crate::sys::reg_delete_value(HKEY_CURRENT_USER, RUN_KEY, "Pomme"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ancienne_configuration_lue_avec_les_nouveaux_reglages_par_defaut() {
        // config.json d'une 0.6.0 : les réglages ajoutés prennent leur valeur par défaut
        let c: Config = serde_json::from_str(r#"{"gpu":false,"close_to_tray":true,"autostart":true,"discord":false,"discord_id":"","auto_update":true}"#).unwrap();
        assert!(!c.gpu && c.autostart);
        assert_eq!(c.ui_scale, 0);
        assert!(c.remember_window && c.mini_on_top && !c.minimize_to_tray);
        assert_eq!(c.window, None);
    }

    #[test]
    fn taille_d_interface_bornee() {
        assert_eq!(valid_scale(125), 125);
        assert_eq!(valid_scale(0), 0);
        assert_eq!(valid_scale(5000), 0);
        assert_eq!(valid_scale(99), 0);
    }

    #[test]
    fn fenetre_retablie_seulement_sur_un_ecran_present() {
        let screens = [(0, 0, 1920, 1080), (1920, 0, 2560, 1440)];
        let g = |x, y, w: u32, h: u32| WindowGeom {
            x,
            y,
            w: w as f64,
            h: h as f64,
            maximized: false,
        };
        assert!(geom_visible(&g(100, 100, 1240, 800), &screens));
        assert!(
            geom_visible(&g(2500, 200, 1240, 800), &screens),
            "second écran"
        );
        assert!(
            !geom_visible(&g(5000, 100, 1240, 800), &screens),
            "écran débranché"
        );
        assert!(
            !geom_visible(&g(100, -500, 1240, 800), &screens),
            "barre de titre hors écran"
        );
        assert!(
            !geom_visible(&g(100, 100, 10, 10), &screens),
            "taille absurde"
        );
        assert!(!geom_visible(&g(100, 100, 1240, 800), &[]));
    }

    #[test]
    fn taille_stable_d_un_lancement_a_l_autre_quelle_que_soit_l_echelle() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            let (mut pw, mut ph) = (1551u32, 999u32);
            let first = WindowGeom::from_physical(0, 0, pw, ph, scale, false);
            // enregistrée puis rétablie dix fois : aucune dérive
            for _ in 0..10 {
                let g = WindowGeom::from_physical(0, 0, pw, ph, scale, false);
                (pw, ph) = g.physical_size(scale);
            }
            assert_eq!((pw, ph), (1551, 999), "échelle {scale}");
            assert_eq!(WindowGeom::from_physical(0, 0, pw, ph, scale, false), first);
        }
        // même taille logique sur deux écrans d'échelles différentes : 1240 × 800 à 100 % et à 150 %
        let g = WindowGeom::from_physical(0, 0, 1860, 1200, 1.5, false);
        assert_eq!((g.w, g.h), (1240.0, 800.0));
        assert_eq!(g.physical_size(1.0), (1240, 800));
        assert_eq!(g.physical_size(1.5), (1860, 1200));
        // échelle absurde : traitée comme 100 %
        assert_eq!(
            WindowGeom::from_physical(0, 0, 800, 600, 0.0, false).w,
            800.0
        );
    }

    #[test]
    fn position_illisible_ignoree_sans_perdre_les_autres_reglages() {
        for bad in [r#""abc""#, r#"{"x":"a"}"#, "42", r#"{"x":1}"#] {
            let j = format!(r#"{{"gpu":false,"autostart":true,"ui_scale":125,"window":{bad}}}"#);
            let c: Config = serde_json::from_str(&j).unwrap();
            assert!(!c.gpu && c.autostart, "{bad}");
            assert_eq!(c.ui_scale, 125);
            assert_eq!(c.window, None);
        }
        let ok: Config = serde_json::from_str(
            r#"{"window":{"x":-8,"y":10,"w":1240.0,"h":800.0,"maximized":true}}"#,
        )
        .unwrap();
        assert_eq!(
            ok.window.map(|g| (g.x, g.w, g.maximized)),
            Some((-8, 1240.0, true))
        );
        assert_eq!(
            serde_json::from_str::<Config>(r#"{"window":null}"#)
                .unwrap()
                .window,
            None
        );
    }
}
