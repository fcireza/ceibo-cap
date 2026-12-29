//! Ajustes persistidos en JSON (espejo de `Prefs` en Source/macOS/Sources/ceibo/Prefs.swift; valores en Source/contract/ceibo-contract.json).

use crate::quality::{AudioQuality, QualityPreset, VideoCodec, VideoResolution, FPS_VALUES};
use serde::de::{DeserializeOwned, Deserializer};
use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Apariencia de la ventana y del menú; `Auto` sigue al sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    Light,
    #[default]
    Auto,
    Dark,
}

pub const BIG_GB_VALUES: [u32; 3] = [2, 5, 10];

/// Un valor inválido o de tipo incorrecto cae al default solo en ese campo.
fn lenient<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    let v = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(v).unwrap_or_default())
}

fn t() -> bool {
    true
}
fn default_fps() -> u32 {
    30
}
fn default_target() -> String {
    "screen".into()
}
fn default_big_gb() -> u32 {
    5
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    #[serde(deserialize_with = "lenient")]
    pub resolution: VideoResolution,
    #[serde(deserialize_with = "lenient_fps")]
    pub fps: u32,
    #[serde(deserialize_with = "lenient")]
    pub codec: VideoCodec,
    #[serde(deserialize_with = "lenient")]
    pub audio: AudioQuality,
    #[serde(deserialize_with = "lenient_true")]
    pub system_audio: bool,
    #[serde(deserialize_with = "lenient")]
    pub mic: bool,
    #[serde(deserialize_with = "lenient_target")]
    pub last_target: String,
    #[serde(deserialize_with = "lenient_true")]
    pub notify_saved: bool,
    #[serde(deserialize_with = "lenient")]
    pub notify_start: bool,
    #[serde(deserialize_with = "lenient_true")]
    pub notify_disk: bool,
    #[serde(deserialize_with = "lenient_true")]
    pub notify_big: bool,
    #[serde(deserialize_with = "lenient_big_gb")]
    pub notify_big_gb: u32,
    #[serde(deserialize_with = "lenient")]
    pub launch_at_login: bool,
    #[serde(deserialize_with = "lenient")]
    pub appearance: Appearance,
    /// Actualizar solo. Activado, la app descarga y verifica la versión nueva y la instala al
    /// cerrarse; apagado, solo busca al abrirse y avisa (se instala desde «Actualizar a X»).
    #[serde(deserialize_with = "lenient")]
    pub auto_update: bool,
    /// Al guardar una grabación, abre la carpeta (Explorer/gestor de archivos) con el archivo.
    #[serde(deserialize_with = "lenient_true")]
    pub reveal_on_stop: bool,
    /// Atajo global en palabras («Ctrl+Alt+R»); inválido cae al predeterminado.
    #[serde(deserialize_with = "lenient_shortcut")]
    pub shortcut: String,
    /// Carpeta de las grabaciones elegida en «Guardar en»; vacía = la carpeta por defecto
    /// (`paths::recordings_dir`). Se resuelve al usarla con `paths::resolve_save_dir`: si no está
    /// disponible se usa la por defecto y se avisa. Un valor que no es texto cae a vacía.
    #[serde(deserialize_with = "lenient")]
    pub save_dir: String,
    /// Funciones experimentales no verificadas en máquinas reales (apagado por defecto). Solo
    /// Windows y Linux (`platforms` del contrato); un valor que no es booleano cae a apagado.
    #[serde(deserialize_with = "lenient")]
    pub experimental: bool,
    /// Última versión nueva ya avisada, para no repetir el aviso.
    #[serde(deserialize_with = "lenient")]
    pub notified_version: String,
}

fn lenient_true<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_bool().unwrap_or_else(t))
}

fn lenient_fps<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let n: u32 = lenient::<D, Option<u32>>(d)?.unwrap_or_else(default_fps);
    Ok(if FPS_VALUES.contains(&n) {
        n
    } else {
        default_fps()
    })
}

fn lenient_big_gb<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
    let n: u32 = lenient::<D, Option<u32>>(d)?.unwrap_or_else(default_big_gb);
    Ok(if BIG_GB_VALUES.contains(&n) {
        n
    } else {
        default_big_gb()
    })
}

/// Atajo predeterminado de Windows y Linux (`settings.shortcut.defaultByOs` del contrato).
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+R";

fn lenient_shortcut<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s: Option<String> = lenient(d)?;
    Ok(s.and_then(|s| crate::shortcut::parse_shortcut(&s).ok())
        .map_or_else(|| DEFAULT_SHORTCUT.to_string(), |p| p.to_string()))
}

fn lenient_target<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s: Option<String> = lenient(d)?;
    Ok(s.unwrap_or_else(default_target))
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resolution: VideoResolution::Original,
            fps: default_fps(),
            codec: VideoCodec::H264,
            audio: AudioQuality::High,
            system_audio: true,
            mic: false,
            last_target: default_target(),
            notify_saved: true,
            notify_start: false,
            notify_disk: true,
            notify_big: true,
            notify_big_gb: default_big_gb(),
            launch_at_login: false,
            appearance: Appearance::Auto,
            auto_update: false,
            reveal_on_stop: true,
            shortcut: DEFAULT_SHORTCUT.into(),
            save_dir: String::new(),
            experimental: false,
            notified_version: String::new(),
        }
    }
}

impl Settings {
    pub fn apply_preset(&mut self, preset: QualityPreset) {
        self.resolution = preset.resolution();
        self.fps = preset.fps();
        self.codec = preset.codec();
        self.audio = preset.audio();
    }

    /// El preset que coincide con los valores actuales, `None` si está personalizado.
    pub fn preset(&self) -> Option<QualityPreset> {
        QualityPreset::matching(self.resolution, self.fps, self.codec, self.audio)
    }

    /// Carga los ajustes; archivo ausente o dañado devuelve los valores por defecto.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Guarda en JSON con sangría, creando la carpeta si falta. Escribe un temporal al lado y lo
    /// renombra, así nunca queda un archivo a medias.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        // El renombrado va sobre el destino de un enlace simbólico (exista o no) para no pisarlo.
        let target = std::fs::canonicalize(path)
            .or_else(|_| {
                std::fs::read_link(path)
                    .map(|to| path.parent().unwrap_or_else(|| Path::new("")).join(to))
            })
            .unwrap_or_else(|_| path.to_path_buf());
        // Renombrar pisaría un archivo que el usuario protegió como de solo lectura.
        if std::fs::metadata(&target).is_ok_and(|m| m.permissions().readonly()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if let Some(dir) = target.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        // El contador separa los guardados simultáneos de hilos de este mismo proceso.
        static SAVES: AtomicU32 = AtomicU32::new(0);
        let mut tmp = target.clone().into_os_string();
        tmp.push(format!(
            ".{}-{}.tmp",
            std::process::id(),
            SAVES.fetch_add(1, Ordering::Relaxed)
        ));
        let tmp = PathBuf::from(tmp);
        let saved = write_synced(&tmp, json.as_bytes(), &target)
            .and_then(|()| std::fs::rename(&tmp, &target));
        if saved.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        saved
    }
}

/// Escribe y sincroniza `tmp`, con los permisos que ya tenga `target`.
fn write_synced(tmp: &Path, data: &[u8], target: &Path) -> io::Result<()> {
    let mut file = std::fs::File::create(tmp)?;
    if let Ok(meta) = std::fs::metadata(target) {
        file.set_permissions(meta.permissions())?;
    }
    file.write_all(data)?;
    file.sync_all()
}

/// `<config_dir>/ceibo/settings.json`
pub fn default_settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("ceibo").join("settings.json"))
}

/// Ruta de ajustes efectiva: `CEIBO_SETTINGS_PATH` si existe; si no, la del sistema.
/// La comparten el CLI y la app para leer y escribir el mismo archivo.
pub fn resolve_settings_path() -> Option<PathBuf> {
    std::env::var_os("CEIBO_SETTINGS_PATH")
        .map(PathBuf::from)
        .or_else(default_settings_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().expect("tempdir")
    }

    #[test]
    fn defaults_match_swift() {
        let s = Settings::default();
        assert_eq!(s.resolution, VideoResolution::Original);
        assert_eq!(s.fps, 30);
        assert_eq!(s.codec, VideoCodec::H264);
        assert_eq!(s.audio, AudioQuality::High);
        assert!(s.system_audio && !s.mic);
        assert_eq!(s.last_target, "screen");
        assert!(s.notify_saved && !s.notify_start && s.notify_disk && s.notify_big);
        assert_eq!(s.notify_big_gb, 5);
        assert!(!s.launch_at_login);
        assert_eq!(
            serde_json::to_value(s.reveal_on_stop).expect("json"),
            crate::contract()["settings"]["revealOnStop"]["default"]
        );
        assert!(s.reveal_on_stop);
        assert_eq!(s.preset(), Some(QualityPreset::High));
    }

    #[test]
    fn json_uses_camel_case_keys() {
        let json = serde_json::to_string(&Settings::default()).expect("json");
        for k in [
            "systemAudio",
            "lastTarget",
            "notifySaved",
            "notifyBigGb",
            "launchAtLogin",
            "revealOnStop",
            "shortcut",
            "saveDir",
        ] {
            assert!(json.contains(k), "falta {k}: {json}");
        }
    }

    #[test]
    fn save_then_load_roundtrips_and_creates_dirs() {
        let dir = tmp();
        let path = dir.path().join("a").join("settings.json");
        let mut s = Settings::default();
        s.apply_preset(QualityPreset::Small);
        s.mic = true;
        s.last_target = "firefox".into();
        s.notify_big_gb = 10;
        s.save(&path).expect("save");
        assert!(std::fs::read_to_string(&path).expect("read").contains('\n'));
        assert_eq!(Settings::load(&path), s);
    }

    fn names(dir: &Path) -> Vec<std::ffi::OsString> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .expect("dir")
            .map(|e| e.expect("entry").file_name())
            .collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    #[test]
    fn save_replaces_the_file_instead_of_rewriting_it() {
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::write(&path, "anterior").expect("write");
        // El enlace duro sigue apuntando al archivo anterior si se guarda con renombrado.
        let old = dir.path().join("old");
        std::fs::hard_link(&path, &old).expect("link");
        Settings::default().save(&path).expect("save");
        assert_eq!(std::fs::read_to_string(&old).expect("old"), "anterior");
        assert_eq!(Settings::load(&path), Settings::default());
        assert_eq!(names(dir.path()), ["old", "s.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_save_keeps_the_previous_content() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::write(&path, "anterior").expect("write");
        let mode = |m| std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(m));
        mode(0o500).expect("ro");
        let result = Settings::default().save(&path);
        mode(0o700).expect("rw");
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "anterior");
        assert_eq!(names(dir.path()), ["s.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_read_only_settings_file_is_not_overwritten() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::write(&path, "anterior").expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o400)).expect("mode");
        let err = Settings::default().save(&path).expect_err("solo lectura");
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "anterior");
        assert_eq!(names(dir.path()), ["s.json"]);
    }

    #[test]
    fn a_failed_rename_leaves_no_temporary_file() {
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::create_dir(&path).expect("dir");
        assert!(Settings::default().save(&path).is_err());
        assert_eq!(names(dir.path()), ["s.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn save_keeps_symlinks_and_permissions() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = tmp();
        let real = dir.path().join("real.json");
        let link = dir.path().join("s.json");
        symlink("real.json", &link).expect("symlink");
        let is_link = || std::fs::symlink_metadata(&link).expect("meta").is_symlink();
        // Primero con el destino sin crear y después ya existente.
        Settings::default().save(&link).expect("save");
        assert!(is_link());
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).expect("mode");
        Settings::default().save(&link).expect("save");
        assert!(is_link());
        assert_eq!(Settings::load(&real), Settings::default());
        let mode = std::fs::metadata(&real).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tmp();
        assert_eq!(
            Settings::load(&dir.path().join("no.json")),
            Settings::default()
        );
    }

    #[test]
    fn corrupt_file_gives_defaults() {
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::write(&path, "{ esto no es json").expect("write");
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn invalid_values_fall_back_field_by_field() {
        let dir = tmp();
        let path = dir.path().join("s.json");
        std::fs::write(
            &path,
            r#"{"resolution":"4k","fps":24,"codec":"hevc","audio":5,"mic":"si",
                "systemAudio":false,"notifyBigGb":3,"lastTarget":7,"notifyStart":true}"#,
        )
        .expect("write");
        let s = Settings::load(&path);
        assert_eq!(s.resolution, VideoResolution::Original);
        assert_eq!(s.fps, 30);
        assert_eq!(s.codec, VideoCodec::Hevc);
        assert_eq!(s.audio, AudioQuality::High);
        assert!(!s.mic);
        assert!(!s.system_audio);
        assert_eq!(s.notify_big_gb, 5);
        assert_eq!(s.last_target, "screen");
        assert!(s.notify_start);
        assert!(s.notify_saved);
    }

    #[test]
    fn apply_preset_sets_the_four_values() {
        let mut s = Settings::default();
        s.apply_preset(QualityPreset::Small);
        assert_eq!(
            (s.resolution, s.fps, s.codec, s.audio),
            (
                VideoResolution::P720,
                15,
                VideoCodec::Hevc,
                AudioQuality::Medium
            )
        );
        assert_eq!(s.preset(), Some(QualityPreset::Small));
        s.fps = 60;
        assert_eq!(s.preset(), None);
    }

    #[test]
    fn default_path_ends_with_ceibo_settings() {
        if let Some(p) = default_settings_path() {
            assert!(p.ends_with("ceibo/settings.json"));
        }
    }

    #[test]
    fn appearance_defaults_to_auto_and_survives_bad_values() {
        assert_eq!(Settings::default().appearance, Appearance::Auto);
        let d = tmp();
        let path = d.path().join("s.json");
        std::fs::write(&path, r#"{"appearance":"dark"}"#).expect("write");
        assert_eq!(Settings::load(&path).appearance, Appearance::Dark);
        std::fs::write(&path, r#"{"appearance":"neon","mic":true}"#).expect("write");
        let s = Settings::load(&path);
        assert_eq!(s.appearance, Appearance::Auto);
        assert!(s.mic);
    }

    #[test]
    fn reveal_on_stop_is_lenient_and_roundtrips() {
        let d = tmp();
        let path = d.path().join("s.json");
        std::fs::write(&path, r#"{"revealOnStop":"x","mic":true}"#).expect("write");
        let s = Settings::load(&path);
        assert!(s.reveal_on_stop && s.mic);
        std::fs::write(&path, r#"{"revealOnStop":false}"#).expect("write");
        assert!(!Settings::load(&path).reveal_on_stop);
    }

    #[test]
    fn shortcut_is_lenient_and_stored_canonical() {
        assert_eq!(Settings::default().shortcut, "Ctrl+Alt+R");
        let d = tmp();
        let path = d.path().join("s.json");
        for (json, want) in [
            (r#"{"shortcut":"shift+ctrl+k"}"#, "Ctrl+Shift+K"),
            (r#"{"shortcut":"K"}"#, "Ctrl+Alt+R"),
            (r#"{"shortcut":7}"#, "Ctrl+Alt+R"),
            (r#"{"mic":true}"#, "Ctrl+Alt+R"),
        ] {
            std::fs::write(&path, json).expect("write");
            assert_eq!(Settings::load(&path).shortcut, want, "{json}");
        }
    }

    #[test]
    fn update_settings_default_off_and_survive_bad_values() {
        let s = Settings::default();
        assert!(!s.auto_update);
        assert_eq!(s.notified_version, "");
        let d = tmp();
        let path = d.path().join("s.json");
        std::fs::write(
            &path,
            r#"{"autoUpdate":"si","notifiedVersion":7,"mic":true}"#,
        )
        .expect("write");
        let s = Settings::load(&path);
        assert!(!s.auto_update);
        assert_eq!(s.notified_version, "");
        assert!(s.mic);
    }

    #[test]
    fn experimental_defaults_off_roundtrips_and_garbage_is_off() {
        assert!(!Settings::default().experimental);
        assert_eq!(
            serde_json::to_value(Settings::default().experimental).expect("json"),
            crate::contract()["settings"]["experimental"]["default"]
        );
        let d = tmp();
        let path = d.path().join("s.json");
        let s = Settings {
            experimental: true,
            ..Settings::default()
        };
        s.save(&path).expect("save");
        assert!(std::fs::read_to_string(&path)
            .expect("read")
            .contains("\"experimental\": true"));
        assert!(Settings::load(&path).experimental);
        for json in [
            r#"{"experimental":"si","mic":true}"#,
            r#"{"experimental":1,"mic":true}"#,
            r#"{"experimental":null,"mic":true}"#,
            r#"{"mic":true}"#,
        ] {
            std::fs::write(&path, json).expect("write");
            let s = Settings::load(&path);
            assert!(!s.experimental, "{json}");
            assert!(s.mic, "{json}");
        }
    }

    #[test]
    fn save_dir_defaults_to_empty_and_is_lenient() {
        assert_eq!(Settings::default().save_dir, "");
        let d = tmp();
        let path = d.path().join("s.json");
        for (json, want) in [
            (r#"{"saveDir":"/media/a/Videos"}"#, "/media/a/Videos"),
            (r#"{"saveDir":""}"#, ""),
            (r#"{"saveDir":7,"mic":true}"#, ""),
            (r#"{"saveDir":null}"#, ""),
        ] {
            std::fs::write(&path, json).expect("write");
            assert_eq!(Settings::load(&path).save_dir, want, "{json}");
        }
        std::fs::write(&path, r#"{"saveDir":7,"mic":true}"#).expect("write");
        assert!(
            Settings::load(&path).mic,
            "un saveDir inválido no afecta a los demás"
        );
    }

    #[test]
    fn an_old_file_without_save_dir_loads_exactly_as_before() {
        // El archivo que escribía la versión anterior (sin `saveDir`) y otro con una clave
        // desconocida: cargan igual que antes, con la carpeta por defecto.
        let d = tmp();
        let path = d.path().join("s.json");
        let old = r#"{
  "resolution": "p1080",
  "fps": 60,
  "codec": "hevc",
  "audio": "low",
  "systemAudio": false,
  "mic": true,
  "lastTarget": "0x1",
  "notifySaved": false,
  "notifyStart": true,
  "notifyDisk": false,
  "notifyBig": false,
  "notifyBigGb": 10,
  "launchAtLogin": true,
  "appearance": "dark",
  "autoUpdate": true,
  "revealOnStop": false,
  "shortcut": "Ctrl+Shift+K",
  "notifiedVersion": "1.2.3",
  "claveFutura": 1
}"#;
        std::fs::write(&path, old).expect("write");
        let s = Settings::load(&path);
        let want = Settings {
            resolution: VideoResolution::P1080,
            fps: 60,
            codec: VideoCodec::Hevc,
            audio: AudioQuality::Low,
            system_audio: false,
            mic: true,
            last_target: "0x1".into(),
            notify_saved: false,
            notify_start: true,
            notify_disk: false,
            notify_big: false,
            notify_big_gb: 10,
            launch_at_login: true,
            appearance: Appearance::Dark,
            auto_update: true,
            reveal_on_stop: false,
            shortcut: "Ctrl+Shift+K".into(),
            save_dir: String::new(),
            experimental: false,
            notified_version: "1.2.3".into(),
        };
        assert_eq!(s, want);
        // Guardar de nuevo agrega `saveDir` vacío y vuelve a cargar lo mismo.
        s.save(&path).expect("save");
        assert!(std::fs::read_to_string(&path)
            .expect("read")
            .contains("\"saveDir\": \"\""));
        assert_eq!(Settings::load(&path), want);
    }

    #[test]
    fn contract_defaults_and_keys_match() {
        let c = crate::contract();
        let actual = serde_json::to_value(Settings::default()).expect("json");
        let expected = c["settings"].as_object().expect("settings");
        for (k, e) in expected {
            if k == "shortcut" {
                // Por sistema: Windows y Linux comparten el texto «Ctrl+Alt+R».
                assert_eq!(actual[k], e["defaultByOs"]["windows"], "default de {k}");
                assert_eq!(actual[k], e["defaultByOs"]["linux"], "default de {k}");
                continue;
            }
            assert_eq!(&actual[k], &e["default"], "default de {k}");
        }
        for k in actual.as_object().expect("obj").keys() {
            assert!(
                expected.contains_key(k) || k == "notifiedVersion",
                "{k} falta en el contrato"
            );
        }
        let appearance = &c["appearance"];
        let values: Vec<&str> = appearance["values"]
            .as_array()
            .expect("values")
            .iter()
            .map(|v| v.as_str().expect("s"))
            .collect();
        for (a, v) in [Appearance::Light, Appearance::Auto, Appearance::Dark]
            .into_iter()
            .zip(&values)
        {
            assert_eq!(serde_json::to_value(a).expect("json"), *v);
        }
        assert_eq!(values.len(), 3);
        assert_eq!(appearance["default"], "auto");
        assert_eq!(c["alerts"]["bigFileGb"]["default"], default_big_gb());
        let opts: Vec<u32> = c["alerts"]["bigFileGb"]["options"]
            .as_array()
            .expect("o")
            .iter()
            .map(|v| v.as_u64().expect("n") as u32)
            .collect();
        assert_eq!(opts, BIG_GB_VALUES);
    }
}
