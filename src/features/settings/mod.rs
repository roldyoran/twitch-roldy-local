//! Ajustes persistentes y rutas de datos.
//!
//! Esquema v1, sin migraciones: cualquier versión distinta o JSON corrupto
//! vuelve a los valores por defecto. La escritura es atómica (temporal +
//! `rename`, que en Windows reemplaza el destino).
//!
//! El esquema ya incluye los cuatro módulos de la web
//! (`twitch-roldy-ext.vercel.app`) con sus valores por defecto, para que las
//! fases de Chat y Pets no cambien el formato: una sola vez, todo el esquema.
//! La diferencia local: el canal vive una sola vez en la raíz (una conexión
//! compartida), no por módulo.

pub mod view;

pub use view::SettingsView;

use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Versión del esquema de `settings.json`. Solo existe la 1.
pub const SCHEMA_VERSION: u32 = 1;

/// Canal por defecto; el mismo de la web.
pub const DEFAULT_CHANNEL: &str = "roldyoran";

/// Familias que ofrece la web y que el esquema acepta tal cual.
pub const FONT_FAMILIES: &[&str] = &[
    "arial", "inter", "system", "serif", "rounded", "mono", "fira", "cascadia", "plex", "pixel",
];

/// Nombre de fuente del sistema para un identificador de la web. Si la fuente
/// con ese nombre no está instalada, GPUI/DirectWrite resuelve el fallback.
pub fn font_system_name(id: &str) -> &'static str {
    match id {
        "arial" => "Arial",
        "inter" => "Inter",
        "serif" => "Georgia",
        "mono" => "Consolas",
        "fira" => "Fira Code",
        "cascadia" => "Cascadia Code",
        "plex" => "IBM Plex Mono",
        "pixel" => "Press Start 2P",
        // "system", "rounded" y cualquier valor desconocido.
        _ => "Segoe UI",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub schema_version: u32,
    /// Canal único de Twitch (sin `@` ni `#`), compartido por Counter,
    /// Chat y Pets igual que comparten la conexión en local.
    pub channel: String,
    pub countdown: CountdownSettings,
    pub counter: CounterSettings,
    pub chat: ChatSettings,
    pub pets: PetsSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            channel: DEFAULT_CHANNEL.to_string(),
            countdown: CountdownSettings::default(),
            counter: CounterSettings::default(),
            chat: ChatSettings::default(),
            pets: PetsSettings::default(),
        }
    }
}

/// Cuenta atrás (web: `twitch-roldy-countdown-config`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CountdownSettings {
    pub minutes: u32,
    pub label: String,
    pub end_text: String,
    pub font_family: String,
    pub show_label: bool,
    pub font_size: u32,
    pub text_color: String,
    pub show_background: bool,
    pub bg_color: String,
    pub bg_opacity: f32,
    pub border_radius: u32,
    pub show_border: bool,
    pub show_blur: bool,
    pub show_shadow: bool,
}

impl Default for CountdownSettings {
    fn default() -> Self {
        Self {
            minutes: 10,
            label: "Empezamos en".to_string(),
            end_text: "Hola!".to_string(),
            font_family: "inter".to_string(),
            show_label: true,
            font_size: 64,
            text_color: "#ffffff".to_string(),
            show_background: true,
            bg_color: "#000000".to_string(),
            bg_opacity: 0.75,
            border_radius: 6,
            show_border: false,
            show_blur: false,
            show_shadow: false,
        }
    }
}

/// Contador de espectadores (web: `twitch-roldy-counter-config`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CounterSettings {
    pub font_family: String,
    pub font_size: u32,
    pub text_color: String,
    pub outline_color: String,
    pub show_outline: bool,
    pub show_background: bool,
    pub bg_color: String,
    pub bg_opacity: f32,
    pub border_radius: u32,
    pub show_border: bool,
    pub show_blur: bool,
    pub show_icon: bool,
    pub icon_color: String,
    pub icon_size: u32,
    pub refresh_sec: u32,
}

impl Default for CounterSettings {
    fn default() -> Self {
        Self {
            font_family: "arial".to_string(),
            font_size: 40,
            text_color: "#000000".to_string(),
            outline_color: "#ffffff".to_string(),
            show_outline: true,
            show_background: true,
            bg_color: "#000000".to_string(),
            bg_opacity: 0.75,
            border_radius: 30,
            show_border: false,
            show_blur: false,
            show_icon: true,
            icon_color: "#9c27b0".to_string(),
            icon_size: 48,
            refresh_sec: 30,
        }
    }
}

/// Chat (web, fase 2): el esquema ya lo guarda; la vista llega con el
/// WebSocket del hilo dueño.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChatSettings {
    pub theme: String,
    pub font_family: String,
    pub font_size: u32,
    pub text_color: String,
    pub bg_color: String,
    pub username_color_mode: String,
    pub custom_username_color: String,
    pub show_background: bool,
    pub bg_opacity: f32,
    pub border_radius: u32,
    pub show_border: bool,
    pub show_badges: bool,
    pub show_emotes: bool,
    pub emote_scale: f32,
    pub show_timestamps: bool,
    pub timestamp_position: String,
    pub show_system_messages: bool,
    pub animation: String,
    pub animation_duration: f32,
    pub max_messages: u32,
    pub width: u32,
    pub message_timeout: u32,
    pub compact: bool,
    pub stroke: bool,
    pub lite: bool,
}

impl Default for ChatSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            font_family: "inter".to_string(),
            font_size: 16,
            text_color: "#ffffff".to_string(),
            bg_color: "#0a0a0a".to_string(),
            username_color_mode: "twitch".to_string(),
            custom_username_color: "#38b6ff".to_string(),
            show_background: true,
            bg_opacity: 0.65,
            border_radius: 6,
            show_border: false,
            show_badges: true,
            show_emotes: true,
            emote_scale: 0.85,
            show_timestamps: true,
            timestamp_position: "right".to_string(),
            show_system_messages: true,
            animation: "pop".to_string(),
            animation_duration: 0.35,
            max_messages: 16,
            width: 380,
            message_timeout: 0,
            compact: true,
            stroke: false,
            lite: false,
        }
    }
}

/// Mascotas (web, fase 3): el esquema ya lo guarda; la vista llega con los
/// sprites animados y los comandos de reserva.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PetsSettings {
    pub max_pets: u32,
    pub sprite_scale: f32,
    pub show_names: bool,
    pub name_size: u32,
    pub name_color_mode: String,
    pub custom_name_color: String,
    pub name_font: String,
    pub name_stroke: bool,
    pub show_name_background: bool,
    pub name_bg_opacity: f32,
    pub mascot_id: u32,
    pub mascot_name: String,
    pub allow_reserve: bool,
    pub reserve_command: String,
    pub release_command: String,
    pub release_after_min: u32,
    pub allowed_gens: Vec<u32>,
    pub exclude_legendaries: bool,
    pub walk_speed: f32,
}

impl Default for PetsSettings {
    fn default() -> Self {
        Self {
            max_pets: 24,
            sprite_scale: 1.0,
            show_names: true,
            name_size: 11,
            name_color_mode: "twitch".to_string(),
            custom_name_color: "#38b6ff".to_string(),
            name_font: "pixel".to_string(),
            name_stroke: true,
            show_name_background: false,
            name_bg_opacity: 0.6,
            mascot_id: 25,
            mascot_name: "Pikachu".to_string(),
            allow_reserve: true,
            reserve_command: "!reservar".to_string(),
            release_command: "!liberar".to_string(),
            release_after_min: 0,
            allowed_gens: (1..=8).collect(),
            exclude_legendaries: false,
            walk_speed: 0.6,
        }
    }
}

impl Settings {
    /// Lee los ajustes; cualquier problema devuelve los valores por defecto.
    pub fn load(paths: &Paths) -> Self {
        let Ok(text) = fs::read_to_string(&paths.settings) else {
            return Self::default();
        };
        let Ok(settings) = serde_json::from_str::<Self>(&text) else {
            return Self::default();
        };
        if settings.schema_version != SCHEMA_VERSION {
            return Self::default();
        }
        let mut settings = settings;
        settings.sanitize();
        settings
    }

    /// Escribe `settings.json` de forma atómica.
    pub fn save(&self, paths: &Paths) -> Result<()> {
        paths.ensure()?;
        let json = serde_json::to_vec_pretty(self)?;
        let tmp = paths.settings.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &paths.settings)?;
        Ok(())
    }

    /// Corrige valores fuera de rango para que ningún módulo quede inválido.
    /// Los rangos son los de la web cuando se conocen; si no, un margen
    /// razonable alrededor del valor por defecto.
    fn sanitize(&mut self) {
        // Un canal guardado pero inválido hoy no debe romper el arranque:
        // se conserva saneado o vuelve al defecto.
        self.channel =
            normalize_channel(&self.channel).unwrap_or_else(|| DEFAULT_CHANNEL.to_string());

        let cd = &mut self.countdown;
        cd.minutes = cd.minutes.clamp(1, 180);
        cd.label = truncate(&cd.label, 40);
        cd.end_text = truncate(&cd.end_text, 40);
        cd.font_size = cd.font_size.clamp(12, 200);
        sanitize_color(&mut cd.text_color, "#ffffff");
        sanitize_color(&mut cd.bg_color, "#000000");
        cd.bg_opacity = sanitize_factor(cd.bg_opacity, 0.75);
        cd.border_radius = cd.border_radius.min(48);

        let ct = &mut self.counter;
        ct.font_size = ct.font_size.clamp(16, 80);
        sanitize_color(&mut ct.text_color, "#000000");
        sanitize_color(&mut ct.outline_color, "#ffffff");
        sanitize_color(&mut ct.bg_color, "#000000");
        sanitize_color(&mut ct.icon_color, "#9C27B0");
        ct.bg_opacity = sanitize_factor(ct.bg_opacity, 0.75);
        ct.border_radius = ct.border_radius.min(48);
        ct.icon_size = ct.icon_size.clamp(24, 96);
        ct.refresh_sec = ct.refresh_sec.clamp(10, 120);

        // Rangos exactos de la web (`parseChatConfig`); la fase 1 dejó un
        // margen más amplio porque el chat todavía no se dibujaba.
        let ch = &mut self.chat;
        ch.font_size = ch.font_size.clamp(12, 32);
        sanitize_color(&mut ch.text_color, "#ffffff");
        sanitize_color(&mut ch.bg_color, "#0a0a0a");
        sanitize_color(&mut ch.custom_username_color, "#38b6ff");
        ch.bg_opacity = sanitize_factor(ch.bg_opacity, 0.65);
        ch.border_radius = ch.border_radius.min(24);
        ch.emote_scale = if ch.emote_scale.is_finite() {
            ch.emote_scale.clamp(0.75, 2.0)
        } else {
            0.85
        };
        ch.animation_duration = if ch.animation_duration.is_finite() {
            ch.animation_duration.clamp(0.1, 2.0)
        } else {
            0.35
        };
        ch.max_messages = ch.max_messages.clamp(10, 200);
        ch.width = ch.width.clamp(280, 800);
        ch.message_timeout = ch.message_timeout.min(300);

        let pt = &mut self.pets;
        pt.max_pets = pt.max_pets.clamp(1, 64);
        pt.sprite_scale = if pt.sprite_scale.is_finite() {
            pt.sprite_scale.clamp(0.25, 4.0)
        } else {
            1.0
        };
        pt.name_size = pt.name_size.clamp(8, 32);
        sanitize_color(&mut pt.custom_name_color, "#38b6ff");
        pt.name_bg_opacity = sanitize_factor(pt.name_bg_opacity, 0.6);
        pt.walk_speed = if pt.walk_speed.is_finite() {
            pt.walk_speed.clamp(0.0, 2.0)
        } else {
            0.6
        };
        pt.allowed_gens.retain(|g| (1..=8).contains(g));
        pt.allowed_gens.sort_unstable();
        pt.allowed_gens.dedup();
        if pt.allowed_gens.is_empty() {
            pt.allowed_gens = (1..=8).collect();
        }
    }
}

/// Acepta `#RRGGBB`, `RRGGBB` o la forma corta `#RGB`/`RGB` (igual que la
/// web) y devuelve el RGB. `None` con texto incompleto o no hexadecimal.
pub fn parse_hex_color(text: &str) -> Option<(u8, u8, u8)> {
    let trimmed = text.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed).trim();
    let expanded;
    let hex = if hex.len() == 3 {
        expanded = hex.chars().flat_map(|c| [c, c]).collect::<String>();
        &expanded
    } else {
        hex
    };
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((r, g, b))
}

/// RGB a `#RRGGBB` en mayúsculas, la forma guardada en el esquema.
pub fn hex_string((r, g, b): (u8, u8, u8)) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Deja el color en `#RRGGBB`; si no parsea, pone el defecto dado.
fn sanitize_color(value: &mut String, fallback: &str) {
    match parse_hex_color(value) {
        Some(rgb) => *value = hex_string(rgb),
        None => *value = fallback.to_string(),
    }
}

/// Factor 0..=1 asentado: no finitos vuelven al defecto.
fn sanitize_factor(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

/// Canal válido según la web: 1–25 caracteres, letras, dígitos o `_`.
pub fn is_valid_channel(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 25
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Normaliza el canal escrito por el usuario (acepta `#` o `@` delante,
/// recorta y pasa a minúsculas). `None` si el resultado no es válido.
pub fn normalize_channel(text: &str) -> Option<String> {
    let trimmed = text.trim();
    let bare = trimmed
        .strip_prefix('#')
        .or_else(|| trimmed.strip_prefix('@'))
        .unwrap_or(trimmed)
        .trim();
    if is_valid_channel(bare) {
        Some(bare.to_ascii_lowercase())
    } else {
        None
    }
}

/// Rutas de datos: `%APPDATA%\twitch-roldy-local` o equivalente XDG/HOME.
/// La caché de imágenes del chat (fase 2) vive en `cache/` bajo la misma
/// carpeta: `cache/badges.json`, `cache/badges/*.png` y `cache/emotes/*.png`.
#[derive(Clone, Debug)]
pub struct Paths {
    pub dir: PathBuf,
    pub settings: PathBuf,
    pub cache: PathBuf,
}

impl Paths {
    pub fn discover() -> Self {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));

        let dir = base.join("twitch-roldy-local");
        Self {
            settings: dir.join("settings.json"),
            cache: dir.join("cache"),
            dir,
        }
    }

    pub fn ensure(&self) -> Result<()> {
        fs::create_dir_all(&self.dir)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canal_valido_como_en_la_web() {
        assert!(is_valid_channel("roldyoran"));
        assert!(is_valid_channel("a"));
        assert!(is_valid_channel("user_123"));
        assert!(!is_valid_channel(""));
        assert!(!is_valid_channel("con espacio"));
        assert!(!is_valid_channel("guion-medio"));
        assert!(!is_valid_channel(&"x".repeat(26)));
    }

    #[test]
    fn normaliza_canal_con_prefijo_y_mayusculas() {
        assert_eq!(
            normalize_channel("#RoldyOran"),
            Some("roldyoran".to_string())
        );
        assert_eq!(normalize_channel("  @Neo_1 "), Some("neo_1".to_string()));
        assert_eq!(normalize_channel("no válido"), None);
        assert_eq!(normalize_channel(""), None);
    }

    #[test]
    fn hexadecimal_varias_formas() {
        assert_eq!(parse_hex_color("#9C27B0"), Some((0x9C, 0x27, 0xB0)));
        assert_eq!(parse_hex_color("9c27b0"), Some((0x9C, 0x27, 0xB0)));
        assert_eq!(parse_hex_color("#fff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_color("#12"), None);
        assert_eq!(parse_hex_color("zzzzzz"), None);
        assert_eq!(parse_hex_color(""), None);
        assert_eq!(hex_string((0x9C, 0x27, 0xB0)), "#9C27B0");
    }

    #[test]
    fn defectos_son_los_de_la_web() {
        let s = Settings::default();
        assert_eq!(s.channel, "roldyoran");
        assert_eq!(s.countdown.minutes, 10);
        assert_eq!(s.countdown.font_size, 64);
        assert_eq!(s.counter.font_size, 40);
        assert_eq!(s.counter.refresh_sec, 30);
        assert_eq!(s.counter.icon_color, "#9c27b0");
        assert_eq!(s.chat.max_messages, 16);
        assert_eq!(s.chat.width, 380);
        assert_eq!(s.pets.mascot_id, 25);
        assert_eq!(s.pets.allowed_gens, (1..=8).collect::<Vec<u32>>());
    }

    #[test]
    fn sanitize_acota_y_repara() {
        let mut s = Settings {
            channel: "no válido".to_string(),
            countdown: CountdownSettings {
                minutes: 999,
                bg_opacity: 2.0,
                text_color: "basura".to_string(),
                ..Default::default()
            },
            counter: CounterSettings {
                refresh_sec: 5,
                icon_color: "9c27b0".to_string(),
                ..Default::default()
            },
            chat: ChatSettings {
                max_messages: 0,
                ..Default::default()
            },
            pets: PetsSettings {
                allowed_gens: vec![9, 3, 3, 1],
                ..Default::default()
            },
            ..Default::default()
        };
        s.sanitize();
        assert_eq!(s.channel, DEFAULT_CHANNEL);
        assert_eq!(s.countdown.minutes, 180);
        assert_eq!(s.countdown.bg_opacity, 1.0);
        assert_eq!(s.countdown.text_color, "#ffffff");
        assert_eq!(s.counter.refresh_sec, 10);
        assert_eq!(s.counter.icon_color, "#9C27B0");
        assert_eq!(s.chat.max_messages, 10);
        assert_eq!(s.pets.allowed_gens, vec![1, 3]);
        assert_eq!(font_system_name("pixel"), "Press Start 2P");
        assert_eq!(font_system_name("desconocida"), "Segoe UI");
    }
}
