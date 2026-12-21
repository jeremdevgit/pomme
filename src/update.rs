// SPDX-License-Identifier: GPL-3.0-or-later — Copyright (C) 2026 jeremdevgit — voir LICENSE
//! Mise à jour automatique signée.
//!
//! Une mise à jour n'est installée que si son installateur porte une signature minisign valide,
//! vérifiée avec la clé publique embarquée ci-dessous, et si sa version est strictement
//! supérieure à celle qui tourne. Seule connexion ajoutée : GitHub (api.github.com, github.com,
//! objects.githubusercontent.com). Le texte des nouveautés vient du réseau : il est affiché
//! en texte brut uniquement.

use base64::Engine as _;
use semver::Version;
use serde_json::Value;

/// Dépôt interrogé (`releases/latest`).
pub const REPO: &str = "jeremdevgit/pomme";
/// Clé publique minisign (ligne `pomme=` de cles-publiques-maj.txt), base64 du fichier `.pub`.
pub const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IERGNDBFN0MxNDQxOTMzQkYKUldTL014bEV3ZWRBMzFZN1A5REE3endRRTE1M2JpR2ZGNllFSUdkdUdUeXVrZGRGTXRaWit6MWkK";
/// Nom exact de l'installateur publié ; la signature est `<nom>.sig`.
pub const ASSET: &str = "Pomme-Setup.exe";
/// Taille maximale acceptée pour l'installateur.
pub const MAX_SIZE: u64 = 200 * 1024 * 1024;
const MAX_SIG: u64 = 8 * 1024;
const MAX_NOTES: usize = 1500;

/// Une version plus récente, prête à être téléchargée.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub notes: String,
    pub exe_url: String,
    pub sig_url: String,
    pub size: u64,
}

#[derive(Debug, PartialEq)]
pub enum UpdateError {
    /// réponse inattendue, asset manquant ou hors limites
    Invalid(&'static str),
    /// signature absente ou fausse
    Signature,
    Network,
}

/// `v1.2.3` ou `1.2.3` ; les préversions (`1.2.3-beta`) sont refusées.
pub fn parse_version(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.trim().trim_start_matches(['v', 'V'])).ok()?;
    v.pre.is_empty().then_some(v)
}

/// Strictement supérieure : jamais de retour arrière ni de réinstallation de la même version.
pub fn is_newer(current: &Version, candidate: &Version) -> bool {
    candidate > current
}

fn clean_notes(body: &str) -> String {
    let t: String = body
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .collect();
    let t = t.trim();
    if t.chars().count() > MAX_NOTES {
        let mut s: String = t.chars().take(MAX_NOTES).collect();
        s.push('…');
        s
    } else {
        t.to_string()
    }
}

/// Analyse la réponse de `releases/latest`. `Ok(None)` : déjà à jour.
pub fn pick_release(json: &Value, current: &Version) -> Result<Option<Release>, UpdateError> {
    if json["draft"].as_bool().unwrap_or(false) || json["prerelease"].as_bool().unwrap_or(false) {
        return Ok(None);
    }
    let version = json["tag_name"]
        .as_str()
        .and_then(parse_version)
        .ok_or(UpdateError::Invalid("version"))?;
    if !is_newer(current, &version) {
        return Ok(None);
    }
    let prefix = format!("https://github.com/{REPO}/releases/download/");
    let sig_name = format!("{ASSET}.sig");
    let assets = json["assets"]
        .as_array()
        .ok_or(UpdateError::Invalid("assets"))?;
    // nom exact : aucun autre fichier de la version n'est jamais retenu
    let find = |name: &str| {
        assets.iter().find(|a| {
            a["name"].as_str() == Some(name)
                && a["state"].as_str().is_none_or(|s| s == "uploaded")
                && a["browser_download_url"]
                    .as_str()
                    .is_some_and(|u| u.starts_with(&prefix) && !u.contains(['?', '#']))
        })
    };
    let exe = find(ASSET).ok_or(UpdateError::Invalid("installateur"))?;
    let sig = find(&sig_name).ok_or(UpdateError::Signature)?;
    let size = exe["size"].as_u64().ok_or(UpdateError::Invalid("taille"))?;
    if size == 0 || size > MAX_SIZE {
        return Err(UpdateError::Invalid("taille"));
    }
    Ok(Some(Release {
        version,
        notes: clean_notes(json["body"].as_str().unwrap_or("")),
        exe_url: exe["browser_download_url"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        sig_url: sig["browser_download_url"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        size,
    }))
}

/// Vérifie `data` avec la signature `sig_b64` (base64 d'un fichier minisign, comme produit par
/// `tauri signer sign`) et la clé publique `key_b64` (base64 d'un fichier `.pub`).
pub fn verify_with(
    key_b64: &str,
    data: &[u8],
    sig_b64: &str,
    version: &Version,
) -> Result<(), UpdateError> {
    let b64 = base64::engine::general_purpose::STANDARD;
    let text = |s: &str| {
        b64.decode(s.trim())
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
    };
    let key = text(key_b64)
        .and_then(|t| minisign_verify::PublicKey::decode(&t).ok())
        .ok_or(UpdateError::Signature)?;
    let sig = text(sig_b64)
        .and_then(|t| minisign_verify::Signature::decode(&t).ok())
        .ok_or(UpdateError::Signature)?;
    // `false` : seules les signatures « préhachées » (format `ED`, celui de `tauri signer sign` et de
    // toutes les versions publiées) sont acceptées ; l'ancien format non haché est refusé
    key.verify(data, &sig, false)
        .map_err(|_| UpdateError::Signature)?;
    // le commentaire signé lie le fichier à la version annoncée (`tauri signer sign --app-version`) :
    // un ancien installateur, même correctement signé, ne peut pas être présenté comme une nouvelle version
    let wanted = format!("version:{version}");
    if sig.trusted_comment().split('\t').any(|f| f == wanted) {
        Ok(())
    } else {
        Err(UpdateError::Signature)
    }
}

pub fn verify(data: &[u8], sig_b64: &str, version: &Version) -> Result<(), UpdateError> {
    verify_with(PUBLIC_KEY, data, sig_b64, version)
}

// ── échec d'une mise à jour : indicateur lu au lancement suivant ─────────

fn failure_flag(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("update-failed")
}

/// Écrit par l'installateur silencieux quand il n'a pas pu remplacer Pomme.
pub fn write_failure(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(failure_flag(dir), b"1");
}

/// Vrai (une seule fois) si la dernière mise à jour a échoué.
pub fn take_failure(dir: &std::path::Path) -> bool {
    std::fs::remove_file(failure_flag(dir)).is_ok()
}

/// Au lancement : prévient l'interface d'une mise à jour qui n'a pas pu être installée.
pub fn report_failure() {
    if take_failure(&crate::data_dir()) {
        ui(
            serde_json::json!({ "type": "update", "state": "failed", "url": format!("https://github.com/{REPO}/releases/latest") }),
        );
    }
}

// ── réseau, téléchargement, installation (Windows) ──────────────────────

use std::io::Read;
use std::sync::Mutex;
use std::time::Duration;

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(crate::net::tls())
        .timeout_global(Some(timeout))
        .https_only(true)
        .user_agent(concat!("Pomme/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Version trouvée par la dernière vérification : seule celle-ci peut être installée
/// (l'interface ne fournit jamais d'adresse).
static PENDING: Mutex<Option<Release>> = Mutex::new(None);
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn ui(v: Value) {
    crate::post(crate::UserEvent::ToUi(v));
}

fn fetch_latest() -> Result<Value, UpdateError> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let res = agent(Duration::from_secs(15))
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|_| UpdateError::Network)?;
    let s = res
        .into_body()
        .read_to_string()
        .map_err(|_| UpdateError::Network)?;
    serde_json::from_str(&s).map_err(|_| UpdateError::Invalid("json"))
}

/// Vérification en arrière-plan. `manual` : l'utilisateur a cliqué « Rechercher maintenant »
/// (seul cas où « à jour » et les erreurs sont signalés).
pub fn check(manual: bool) {
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let current = Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0));
        let r = fetch_latest().and_then(|j| pick_release(&j, &current));
        match r {
            Ok(Some(rel)) => {
                ui(
                    serde_json::json!({ "type": "update", "state": "available", "version": rel.version.to_string(), "notes": rel.notes }),
                );
                *PENDING.lock().unwrap() = Some(rel);
            }
            Ok(None) if manual => ui(serde_json::json!({ "type": "update", "state": "uptodate" })),
            Err(e) if manual => ui(
                serde_json::json!({ "type": "update", "state": "error", "reason": if e == UpdateError::Network { "network" } else { "invalid" } }),
            ),
            _ => {}
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// Boucle de vérification : 10 s après le lancement, puis toutes les 24 h.
pub fn schedule(enabled: &'static std::sync::atomic::AtomicBool) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(10));
        // installateur d'une mise à jour précédente
        let _ = std::fs::remove_dir_all(crate::data_dir().join("update"));
        loop {
            if enabled.load(std::sync::atomic::Ordering::Relaxed) {
                check(false);
            }
            std::thread::sleep(Duration::from_secs(24 * 3600));
        }
    });
}

fn download(
    url: &str,
    max: u64,
    out: &mut dyn std::io::Write,
    progress: &dyn Fn(u64),
) -> Result<(), UpdateError> {
    let res = agent(Duration::from_secs(1800))
        .get(url)
        .call()
        .map_err(|_| UpdateError::Network)?;
    let mut r = res.into_body().into_with_config().limit(max).reader();
    let (mut buf, mut done) = (vec![0u8; 64 * 1024], 0u64);
    loop {
        let n = r.read(&mut buf).map_err(|_| UpdateError::Network)?;
        if n == 0 {
            return Ok(());
        }
        out.write_all(&buf[..n]).map_err(|_| UpdateError::Network)?;
        done += n as u64;
        progress(done);
    }
}

/// Télécharge, vérifie, puis lance l'installateur silencieux (qui relance Pomme) et ferme l'app.
pub fn install() {
    let Some(rel) = PENDING.lock().unwrap().clone() else {
        return;
    };
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        // une vérification ou un téléchargement est en cours : l'interface le dit au lieu de ne rien faire
        ui(serde_json::json!({ "type": "update", "state": "busy" }));
        return;
    }
    std::thread::spawn(move || {
        let r = run_install(&rel);
        if let Err(e) = r {
            ui(
                serde_json::json!({ "type": "update", "state": "error", "reason": if e == UpdateError::Signature { "signature" } else if e == UpdateError::Network { "network" } else { "invalid" } }),
            );
        }
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

fn run_install(rel: &Release) -> Result<(), UpdateError> {
    // dossier privé de l'utilisateur : le fichier vérifié est celui qui sera lancé
    let dir = crate::data_dir().join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|_| UpdateError::Invalid("dossier"))?;
    let exe = dir.join(ASSET);
    let mut sig = Vec::new();
    download(&rel.sig_url, MAX_SIG, &mut sig, &|_| {})?;
    let sig = String::from_utf8(sig).map_err(|_| UpdateError::Signature)?;
    {
        let mut f = std::fs::File::create(&exe).map_err(|_| UpdateError::Invalid("fichier"))?;
        let last = std::cell::Cell::new(101u64);
        download(&rel.exe_url, rel.size.min(MAX_SIZE), &mut f, &|n| {
            let pct = (n * 100 / rel.size.max(1)).min(100);
            if pct != last.get() {
                last.set(pct);
                ui(serde_json::json!({ "type": "update", "state": "progress", "percent": pct }));
            }
        })?;
    }
    let data = std::fs::read(&exe).map_err(|_| UpdateError::Invalid("fichier"))?;
    if data.len() as u64 != rel.size || verify(&data, &sig, &rel.version).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(UpdateError::Signature);
    }
    ui(serde_json::json!({ "type": "update", "state": "installing" }));
    launch(&exe)
}

#[cfg(windows)]
fn launch(exe: &std::path::Path) -> Result<(), UpdateError> {
    use std::os::windows::process::CommandExt;
    // dossier actuel de l'application : les réglages, la bibliothèque et la session restent en place
    let app_dir = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.to_path_buf()));
    let mut c = std::process::Command::new(exe);
    c.args(["/S", "--relance"]);
    if let Some(d) = app_dir {
        c.arg("--dir").arg(d);
    }
    // DETACHED_PROCESS | CREATE_NO_WINDOW : l'installateur survit à la fermeture de Pomme
    c.creation_flags(0x0000_0008 | 0x0800_0000)
        .spawn()
        .map_err(|_| UpdateError::Invalid("lancement"))?;
    crate::post(crate::UserEvent::Tray("quit"));
    Ok(())
}

#[cfg(not(windows))]
fn launch(_exe: &std::path::Path) -> Result<(), UpdateError> {
    Err(UpdateError::Invalid("plateforme"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    fn release(tag: &str) -> Value {
        let base = format!("https://github.com/{REPO}/releases/download/{tag}/");
        json!({
            "tag_name": tag, "body": "Nouveautés", "draft": false, "prerelease": false,
            "assets": [
                { "name": "SHA256SUMS.txt", "size": 100, "state": "uploaded", "browser_download_url": format!("{base}SHA256SUMS.txt") },
                { "name": "Pomme-Setup.exe", "size": 5_000_000, "state": "uploaded", "browser_download_url": format!("{base}Pomme-Setup.exe") },
                { "name": "Pomme-Setup.exe.sig", "size": 300, "state": "uploaded", "browser_download_url": format!("{base}Pomme-Setup.exe.sig") },
            ]
        })
    }

    #[test]
    fn compare_les_versions() {
        assert_eq!(parse_version("v0.6.0"), Some(v("0.6.0")));
        assert_eq!(parse_version("0.6.0"), Some(v("0.6.0")));
        assert_eq!(parse_version("0.6"), None);
        assert_eq!(parse_version("v1.0.0-beta.1"), None);
        assert_eq!(parse_version("n'importe quoi"), None);
        assert!(is_newer(&v("0.5.1"), &v("0.6.0")));
        assert!(
            is_newer(&v("0.9.0"), &v("0.10.0")),
            "comparaison numérique, pas alphabétique"
        );
        assert!(!is_newer(&v("0.5.1"), &v("0.5.1")));
        assert!(!is_newer(&v("0.5.1"), &v("0.5.0")), "pas de retour arrière");
    }

    #[test]
    fn choisit_le_bon_asset() {
        let r = pick_release(&release("v0.6.0"), &v("0.5.1"))
            .unwrap()
            .unwrap();
        assert_eq!(r.version, v("0.6.0"));
        assert!(r.exe_url.ends_with("/Pomme-Setup.exe"));
        assert!(r.sig_url.ends_with("/Pomme-Setup.exe.sig"));
        assert_eq!(r.size, 5_000_000);
        assert_eq!(pick_release(&release("v0.5.1"), &v("0.5.1")), Ok(None));
        assert_eq!(pick_release(&release("v0.5.0"), &v("0.5.1")), Ok(None));
    }

    #[test]
    fn refuse_les_assets_douteux() {
        let cur = v("0.5.1");
        // signature absente
        let mut j = release("v0.6.0");
        j["assets"]
            .as_array_mut()
            .unwrap()
            .retain(|a| a["name"] != "Pomme-Setup.exe.sig");
        assert_eq!(pick_release(&j, &cur), Err(UpdateError::Signature));
        // installateur absent ou nom approchant
        let mut j = release("v0.6.0");
        j["assets"][1]["name"] = json!("Pomme-Setup.exe.zip");
        assert!(pick_release(&j, &cur).is_err());
        // adresse hors du dépôt
        let mut j = release("v0.6.0");
        j["assets"][1]["browser_download_url"] = json!("https://evil.example/Pomme-Setup.exe");
        assert!(pick_release(&j, &cur).is_err());
        // taille démesurée ou nulle
        let mut j = release("v0.6.0");
        j["assets"][1]["size"] = json!(MAX_SIZE + 1);
        assert!(pick_release(&j, &cur).is_err());
        j["assets"][1]["size"] = json!(0);
        assert!(pick_release(&j, &cur).is_err());
        // brouillon, préversion, tag invalide
        let mut j = release("v0.6.0");
        j["prerelease"] = json!(true);
        assert_eq!(pick_release(&j, &cur), Ok(None));
        assert!(pick_release(&release("latest"), &cur).is_err());
        assert!(pick_release(&json!({}), &cur).is_err());
    }

    #[test]
    fn tronque_les_nouveautes() {
        let mut j = release("v0.6.0");
        j["body"] = json!(format!("{}\u{0}\u{7}fin", "é".repeat(5000)));
        let r = pick_release(&j, &v("0.5.1")).unwrap().unwrap();
        assert_eq!(r.notes.chars().count(), MAX_NOTES + 1);
        assert!(!r.notes.contains('\u{0}'));
    }

    fn signed_as(data: &[u8], comment: &str) -> (String, String) {
        let b64 = base64::engine::general_purpose::STANDARD;
        let kp = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
            .unwrap();
        let pk = b64.encode(kp.pk.to_box().unwrap().to_string());
        let sig = minisign::sign(
            Some(&kp.pk),
            &kp.sk,
            Cursor::new(data),
            Some(comment),
            Some("untrusted"),
        )
        .unwrap();
        (pk, b64.encode(sig.to_string()))
    }

    /// Signature comme `tauri signer sign --app-version 0.6.0` la produit.
    fn signed(data: &[u8]) -> (String, String) {
        signed_as(data, "timestamp:1\tfile:Pomme-Setup.exe\tversion:0.6.0")
    }

    #[test]
    fn accepte_une_signature_valide_et_refuse_le_reste() {
        let data = b"installateur de test";
        let ver = v("0.6.0");
        let (pk, sig) = signed(data);
        assert_eq!(verify_with(&pk, data, &sig, &ver), Ok(()));
        // contenu modifié
        assert_eq!(
            verify_with(&pk, b"installateur altere", &sig, &ver),
            Err(UpdateError::Signature)
        );
        // signature absente, vide ou illisible
        assert_eq!(
            verify_with(&pk, data, "", &ver),
            Err(UpdateError::Signature)
        );
        assert_eq!(
            verify_with(&pk, data, "pas du base64 !", &ver),
            Err(UpdateError::Signature)
        );
        assert_eq!(
            verify_with(&pk, data, "aGVsbG8=", &ver),
            Err(UpdateError::Signature)
        );
        // signature d'une autre clé
        let (_, other) = signed(data);
        assert_eq!(
            verify_with(&pk, data, &other, &ver),
            Err(UpdateError::Signature)
        );
        // clé publique illisible
        assert_eq!(
            verify_with("xxx", data, &sig, &ver),
            Err(UpdateError::Signature)
        );
    }

    #[test]
    fn refuse_une_signature_valide_liee_a_une_autre_version() {
        let data = b"installateur de test";
        // valide, mais signée pour la 0.5.9 : rejouer un ancien installateur sous un nouveau numéro est refusé
        let (pk, old) = signed_as(data, "timestamp:1\tfile:Pomme-Setup.exe\tversion:0.5.9");
        assert_eq!(
            verify_with(&pk, data, &old, &v("0.6.0")),
            Err(UpdateError::Signature)
        );
        // aucune version dans le commentaire signé
        let (pk, none) = signed_as(data, "timestamp:1\tfile:Pomme-Setup.exe");
        assert_eq!(
            verify_with(&pk, data, &none, &v("0.6.0")),
            Err(UpdateError::Signature)
        );
        // correspondance exacte : 0.6.0 ne valide ni 0.6.1 ni 10.6.0
        let (pk, ok) = signed_as(data, "version:0.6.0");
        assert_eq!(verify_with(&pk, data, &ok, &v("0.6.0")), Ok(()));
        assert_eq!(
            verify_with(&pk, data, &ok, &v("0.6.1")),
            Err(UpdateError::Signature)
        );
        let (pk, long) = signed_as(data, "version:10.6.0");
        assert_eq!(
            verify_with(&pk, data, &long, &v("0.6.0")),
            Err(UpdateError::Signature)
        );
    }

    #[test]
    fn indicateur_d_echec_lu_une_seule_fois() {
        let d = std::env::temp_dir().join(format!("pomme-flag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(!take_failure(&d), "rien d'écrit : pas d'échec");
        write_failure(&d);
        assert!(take_failure(&d));
        assert!(!take_failure(&d), "affiché une seule fois");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Signature réellement publiée avec Pomme 0.6.0 (fichier `Pomme-Setup.exe.sig` de la version).
    const SIG_0_6_0: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTL014bEV3ZWRBMzVJSGtOOVloR2xZWWdUUEc4Y3NkV01HbXNRKzliOUdvU21XMUl2d1RNRUZ1ZklpR0EwMVpjcmNzeVZEK1p5Y1MyZ3NaZ1ZOc0hzUFlNYS9qcnNNOWdnPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3MDc5NzM1CWZpbGU6UG9tbWUtU2V0dXAuZXhlCXZlcnNpb246MC42LjAKSHlNdzhLa3dhYkNrV3grTmEzZXE5ZlhlVVFHNWVhZm12Tm9TWnRwaHRlVnFTRG5lKzdyTEorM3RqYVNFZE5JNkRZNkpjc2hzRXdhTXdXZHphV3hJRHc9PQo=";

    #[test]
    fn le_format_publie_reste_lisible_avec_la_cle_embarquee() {
        // format des fichiers .sig publiés inchangé : décodés, même clé (identifiant), algorithme
        // préhaché accepté en mode strict ; seul le contenu (absent ici) fait échouer la vérification
        let b64 = base64::engine::general_purpose::STANDARD;
        let text = |s: &str| String::from_utf8(b64.decode(s).unwrap()).unwrap();
        let key = minisign_verify::PublicKey::decode(&text(PUBLIC_KEY)).unwrap();
        let sig = minisign_verify::Signature::decode(&text(SIG_0_6_0)).unwrap();
        assert!(sig
            .trusted_comment()
            .split('\t')
            .any(|f| f == "version:0.6.0"));
        assert!(matches!(
            key.verify(b"pas l'installateur", &sig, false),
            Err(minisign_verify::Error::InvalidSignature)
        ));
        assert_eq!(
            verify(b"pas l'installateur", SIG_0_6_0, &v("0.6.0")),
            Err(UpdateError::Signature)
        );
    }

    #[test]
    fn la_cle_embarquee_est_lisible() {
        let b64 = base64::engine::general_purpose::STANDARD;
        let t = String::from_utf8(b64.decode(PUBLIC_KEY).unwrap()).unwrap();
        assert!(minisign_verify::PublicKey::decode(&t).is_ok());
        // une signature qui n'est pas celle de cette clé est refusée
        let (_, sig) = signed(b"x");
        assert_eq!(verify(b"x", &sig, &v("0.6.0")), Err(UpdateError::Signature));
    }
}
