//! Chat de Twitch: parser IRC puro, badges puros y los dos hilos dueños
//! (WebSocket y descarga de imágenes). Nada de red en la UI, igual que el
//! Counter: los hilos publican eventos por un canal acotado y el hilo de
//! imágenes nunca bloquea el socket (el PING/PONG lo responde el dueño del
//! WebSocket aunque esté descargando).
//!
//! Puerto de `src/twitch/{irc,badges,chatClient}.ts` de la web: mismos
//! defaults, mismos rangos de emotes (en unidades UTF-16, como vienen de
//! Twitch) y misma conexión anónima. La única conexión se comparte con
//! Pets en la fase 3, que consumirá los mismos eventos.

pub mod view;

pub use view::ChatOverlayView;
pub use view::box_view;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_channel::Sender;
use gpui_kit::{Image, ImageFormat};

use crate::features::settings::ChatSettings;

/// Color de nombre por defecto de la web cuando Twitch no manda `color`.
pub const DEFAULT_COLOR: &str = "#38b6ff";
/// WebSocket anónimo de Twitch (el mismo de la web).
pub const TWITCH_WS_URL: &str = "wss://irc-ws.chat.twitch.tv:443";
/// CDN de badges (imágenes sueltas por UUID).
pub const BADGE_CDN: &str = "https://static-cdn.jtvnw.net/badges/v1/";
/// Gist con el mapa global de badges que ya usa la web.
pub const BADGE_JSON_URL: &str = "https://gist.githubusercontent.com/zarmstrong/d4fc5f87e2a5258a28421f7fdb8037d6/raw/twitch-badges.json";

/// Badges semilla de la web: si el gist no responde, estos 13 siempre
/// resuelven (broadcaster, moderador, VIP, fundador…).
pub const FALLBACK_BADGES: &[(&str, &str)] = &[
    ("broadcaster", "5527c58c-fb7d-422d-b71b-f309dcb85cc1"),
    ("moderator", "3267646d-33f0-4b17-b3df-f923a41db1d0"),
    ("vip", "b817aba4-fad8-49e2-b88a-7cc744dfa6ec"),
    ("founder", "511b78a9-ab37-472f-9569-457753bbe7d3"),
    ("premium", "bbbe0db0-a598-423e-86d0-f9fb98ca1933"),
    ("turbo", "bd444ec6-8f34-4bf9-91f4-af1e3428d80f"),
    ("staff", "d97c37bd-a6f5-4c38-8f57-4e4bef88af34"),
    ("admin", "9ef7e029-4cdf-4d4d-a0d5-e2b3fb2583fe"),
    ("global_mod", "9384c43e-4ce7-4e94-b2a1-b93656896eba"),
    ("partner", "d12a2e27-16f6-41d0-ab77-b780518f00a3"),
    ("subscriber", "5d9f2208-5dd8-11e7-8513-2ff4adfae661"),
    ("bits", "73b5c3fb-24f9-4a82-a852-2f475b59411c"),
    ("sub-gifter", "a5ef6c17-2e5b-4d8f-9b80-2779fd722414"),
];

/// Opciones de tema de la web (`THEMES`): valor del esquema + rótulo.
pub const THEME_CHOICES: &[(&str, &str)] = &[
    ("dark", "Oscuro"),
    ("light", "Claro"),
    ("purple", "Morado"),
    ("transparent", "Transparente"),
];

/// Modos de color de usuario de la web (`USERNAME_MODES`).
pub const USERNAME_MODE_CHOICES: &[(&str, &str)] = &[
    ("twitch", "Twitch"),
    ("custom", "Personalizado"),
    ("white", "Blanco"),
];

/// Posiciones de la hora de la web (`TIMESTAMP_POSITIONS`).
pub const TIMESTAMP_POSITION_CHOICES: &[(&str, &str)] = &[
    ("inline", "Junto al nombre"),
    ("right", "A la derecha"),
    ("below", "Debajo"),
];

/// Fuentes de la web (`FONTS` de `twitch/config.ts`): valor + rótulo.
pub const FONT_CHOICES: &[(&str, &str)] = &[
    ("inter", "Public Sans"),
    ("system", "Sistema"),
    ("serif", "Serif"),
    ("rounded", "Redondeada"),
    ("mono", "JetBrains Mono"),
    ("fira", "Fira Code"),
    ("cascadia", "Cascadia Code"),
    ("plex", "IBM Plex Mono"),
    ("pixel", "Pixel"),
];

/// Animaciones de entrada de la web (`ANIMATIONS`). En GPUI todavía no se
/// replican (el ajuste se guarda por paridad); ver el README.
pub const ANIMATION_CHOICES: &[(&str, &str)] = &[
    ("slide", "Slide"),
    ("fade", "Fade"),
    ("pop", "Pop"),
    ("bounce", "Bounce"),
    ("blur", "Blur"),
    ("right", "Derecha"),
    ("left", "Izquierda"),
    ("none", "Ninguna"),
];

/// Siguiente valor de una lista cíclica de opciones (para los pasos −/+ de
/// fuente y animación, donde no hay desplegable). Un valor fuera de la
/// lista cae al primero.
pub fn cycle_choice(
    choices: &[(&'static str, &'static str)],
    current: &str,
    step: i32,
) -> &'static str {
    if choices.is_empty() {
        return "";
    }
    let index = choices.iter().position(|(value, _)| *value == current);
    let base = index.map_or(0, |i| i as i32);
    let next = (base + step).rem_euclid(choices.len() as i32) as usize;
    choices[next].0
}

/// Rótulo visible de un valor; si no está en la lista, se muestra tal cual.
pub fn choice_label<'a>(choices: &[(&'static str, &'static str)], current: &'a str) -> &'a str {
    choices
        .iter()
        .find(|(value, _)| *value == current)
        .map_or(current, |(_, label)| label)
}

/// Máximo de mensajes visible con el modo lite de la web (recorta a 16).
pub fn effective_max_messages(cfg: &ChatSettings) -> usize {
    let max = cfg.max_messages.max(1) as usize;
    if cfg.lite { max.min(16) } else { max }
}

// ── Parser IRC puro (puerto de `irc.ts`) ─────────────────────────────────

/// Normaliza el color de Twitch: vacío → defecto; sin `#` → se lo añade.
pub fn normalize_color(color: Option<&str>) -> String {
    let trimmed = color.map(str::trim).unwrap_or_default();
    if trimmed.is_empty() {
        DEFAULT_COLOR.to_string()
    } else if let Some(with_hash) = trimmed.strip_prefix('#') {
        format!("#{with_hash}")
    } else {
        format!("#{trimmed}")
    }
}

/// Parsea los tags `@clave=valor;…`. Los pares sin `=` se ignoran, igual
/// que en la web.
pub fn parse_irc_tags(raw_tags: &str) -> HashMap<String, String> {
    let mut tags = HashMap::new();
    if raw_tags.is_empty() {
        return tags;
    }
    for pair in raw_tags.split(';') {
        if let Some((key, value)) = pair.split_once('=')
            && !key.is_empty()
        {
            tags.insert(key.to_string(), value.to_string());
        }
    }
    tags
}

/// `true` si el mensaje viene de un moderador o del broadcaster (lo usa
/// Pets para comandos como `!reservar`).
pub fn is_moderator(tags: &HashMap<String, String>) -> bool {
    if tags.get("mod").map(String::as_str) == Some("1") {
        return true;
    }
    let badges = tags.get("badges").map_or("", String::as_str);
    badges
        .split(',')
        .any(|b| b.starts_with("broadcaster/") || b.starts_with("moderator/"))
}

/// Referencia a un badge suelto (`set_id/version` del tag `badges`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadgeRef {
    pub set_id: String,
    pub version: String,
}

impl BadgeRef {
    /// Clave estable `set/version` para la caché de imágenes.
    pub fn key(&self) -> String {
        format!("{}/{}", self.set_id, self.version)
    }
}

/// Parsea el tag `badges` (`moderator/1,subscriber/6`); los trozos sin
/// forma `set/version` se descartan, como en la web.
pub fn parse_badges(tag: &str) -> Vec<BadgeRef> {
    tag.split(',')
        .filter_map(|badge| badge.split_once('/'))
        .filter(|(set_id, version)| !set_id.is_empty() && !version.is_empty())
        .map(|(set_id, version)| BadgeRef {
            set_id: set_id.to_string(),
            version: version.to_string(),
        })
        .collect()
}

/// Mensaje `PRIVMSG` ya parseado (sin red ni reloj).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedPrivmsg {
    pub username: String,
    pub display_name: String,
    pub message: String,
    pub is_action: bool,
    pub color: String,
    pub emotes_tag: Option<String>,
    pub badges: Vec<BadgeRef>,
    pub msg_id: Option<String>,
    pub is_mod: bool,
}

fn split_tags(raw: &str) -> (HashMap<String, String>, &str) {
    if !raw.starts_with('@') {
        return (HashMap::new(), raw);
    }
    match raw.find(' ') {
        Some(idx) => (parse_irc_tags(&raw[1..idx]), &raw[idx + 1..]),
        None => (HashMap::new(), raw),
    }
}

/// Parsea una línea `PRIVMSG`; `None` si la línea no lo es (o si trae tags
/// sin espacio de cierre, igual que la web).
pub fn parse_privmsg(raw: &str) -> Option<ParsedPrivmsg> {
    if !raw.contains("PRIVMSG") {
        return None;
    }
    let (tags, remainder) = if raw.starts_with('@') {
        let space_idx = raw.find(' ')?;
        (parse_irc_tags(&raw[1..space_idx]), &raw[space_idx + 1..])
    } else {
        (HashMap::new(), raw)
    };

    let username = remainder
        .strip_prefix(':')
        .and_then(|rest| rest.split_once('!'))
        .map_or("unknown", |(user, _)| user)
        .to_string();

    let privmsg_idx = remainder.find("PRIVMSG")?;
    let colon_idx = remainder[privmsg_idx..].find(':').map(|i| privmsg_idx + i);
    let raw_message = colon_idx.map_or("", |i| &remainder[i + 1..]);

    let (message, is_action) = match raw_message
        .strip_prefix("\u{1}ACTION ")
        .and_then(|rest| rest.strip_suffix('\u{1}'))
    {
        Some(inner) => (inner.to_string(), true),
        None => (raw_message.to_string(), false),
    };

    let display_name = tags
        .get("display-name")
        .cloned()
        .unwrap_or_else(|| username.clone());
    let non_empty = |key: &str| tags.get(key).filter(|value| !value.is_empty()).cloned();

    Some(ParsedPrivmsg {
        is_mod: is_moderator(&tags),
        badges: tags
            .get("badges")
            .map_or_else(Vec::new, |t| parse_badges(t)),
        color: normalize_color(tags.get("color").map(String::as_str)),
        emotes_tag: non_empty("emotes"),
        msg_id: non_empty("id"),
        display_name,
        username,
        message,
        is_action,
    })
}

/// `CLEARCHAT #canal [:usuario]` con su `ban-duration` si lo trae.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearChat {
    pub channel: String,
    pub username: Option<String>,
    pub duration: Option<u64>,
}

/// Trozo `#canal` tras el comando IRC, y el resto tras dos puntos si lo hay.
fn channel_and_rest(rest: &str, command: &str) -> Option<(String, Option<String>)> {
    let after = rest.split(command).nth(1)?;
    let after = after.trim_start();
    let after = after.strip_prefix('#')?;
    let (channel, tail) = match after.find(char::is_whitespace) {
        Some(idx) => (&after[..idx], after[idx..].trim_start()),
        None => (after, ""),
    };
    if channel.is_empty() {
        return None;
    }
    let user = tail
        .strip_prefix(':')
        .map(str::trim)
        .filter(|user| !user.is_empty())
        .map(str::to_string);
    Some((channel.to_string(), user))
}

pub fn parse_clear_chat(raw: &str) -> Option<ClearChat> {
    if !raw.contains("CLEARCHAT") {
        return None;
    }
    let (tags, rest) = split_tags(raw);
    let (channel, username) = channel_and_rest(rest, "CLEARCHAT")?;
    let duration = tags
        .get("ban-duration")
        .and_then(|text| text.trim().parse::<f64>().ok())
        .filter(|value| value.is_finite() && *value >= 0.0)
        .map(|value| value as u64);
    Some(ClearChat {
        channel,
        username,
        duration,
    })
}

/// `CLEARMSG #canal` con el tag `target-msg-id` obligatorio.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearMsg {
    pub channel: String,
    pub target_msg_id: String,
}

pub fn parse_clear_msg(raw: &str) -> Option<ClearMsg> {
    if !raw.contains("CLEARMSG") {
        return None;
    }
    let (tags, rest) = split_tags(raw);
    let target_msg_id = tags.get("target-msg-id").filter(|id| !id.is_empty())?;
    let (channel, _) = channel_and_rest(rest, "CLEARMSG")?;
    Some(ClearMsg {
        channel,
        target_msg_id: target_msg_id.clone(),
    })
}

// ── Emotes por rangos (unidades UTF-16 → bytes) ───────────────────────────

/// Segmento visible de un mensaje: texto plano o emote de Twitch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Text(String),
    /// `alt` es el texto que el emote cubre (se ve hasta que la imagen
    /// baja de la caché, y siempre si `show_emotes` está apagado).
    Emote {
        id: String,
        alt: String,
    },
}

/// URL del emote en 3.0 oscuro, idéntica a la de la web.
pub fn emote_url(emote_id: &str) -> String {
    format!("https://static-cdn.jtvnw.net/emoticons/v2/{emote_id}/default/dark/3.0")
}

/// Un rango del tag `emotes`, en unidades UTF-16 con fin exclusivo
/// (la web suma 1 al fin inclusivo de Twitch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmoteReplacement {
    pub start: usize,
    pub end: usize,
    pub emote_id: String,
}

/// Parsea `25:0-4,11-15/1902:3-9`; los trozos malformados se ignoran.
pub fn parse_emote_replacements(emotes_tag: &str) -> Vec<EmoteReplacement> {
    let mut replacements = Vec::new();
    for item in emotes_tag.split('/') {
        let Some((emote_id, positions)) = item.split_once(':') else {
            continue;
        };
        if emote_id.is_empty() || positions.is_empty() {
            continue;
        }
        for range in positions.split(',') {
            let Some((start, end)) = range.split_once('-') else {
                continue;
            };
            let (Ok(start), Ok(end)) = (start.trim().parse::<usize>(), end.trim().parse::<usize>())
            else {
                continue;
            };
            replacements.push(EmoteReplacement {
                start,
                end: end.saturating_add(1),
                emote_id: emote_id.to_string(),
            });
        }
    }
    replacements.sort_by_key(|r| r.start);
    replacements
}

/// Fronteras UTF-16 → byte de cada carácter (los rangos de Twitch cuentan
/// unidades UTF-16, Rust indexa por bytes; sin esto, un emoji antes del
/// emote desplaza todo).
fn utf16_boundaries(text: &str) -> Vec<(usize, usize)> {
    let mut map = Vec::with_capacity(text.len() + 1);
    let mut utf16 = 0usize;
    map.push((0, 0));
    for (byte_idx, ch) in text.char_indices() {
        utf16 += ch.len_utf16();
        map.push((utf16, byte_idx + ch.len_utf8()));
    }
    map
}

fn utf16_to_byte(map: &[(usize, usize)], offset: usize) -> Option<usize> {
    map.iter().find(|(u, _)| *u == offset).map(|(_, b)| *b)
}

/// Trocea el texto en segmentos texto/emote. Con `show_emotes = false` (o
/// sin tag) devuelve el texto entero como un solo segmento, como la web
/// escapando sin reemplazar.
pub fn message_segments(
    message: &str,
    emotes_tag: Option<&str>,
    show_emotes: bool,
) -> Vec<Segment> {
    if !show_emotes {
        return vec![Segment::Text(message.to_string())];
    }
    let Some(tag) = emotes_tag else {
        return vec![Segment::Text(message.to_string())];
    };
    let replacements = parse_emote_replacements(tag);
    if replacements.is_empty() {
        return vec![Segment::Text(message.to_string())];
    }

    let boundaries = utf16_boundaries(message);
    let total_utf16 = boundaries.last().map_or(0, |(u, _)| *u);
    let mut segments = Vec::new();
    let mut last_utf16 = 0usize;
    let mut last_byte = 0usize;
    for item in &replacements {
        if item.start < last_utf16 || item.end > total_utf16 || item.start >= item.end {
            continue;
        }
        let (Some(start_byte), Some(end_byte)) = (
            utf16_to_byte(&boundaries, item.start),
            utf16_to_byte(&boundaries, item.end),
        ) else {
            continue;
        };
        if start_byte > last_byte {
            segments.push(Segment::Text(message[last_byte..start_byte].to_string()));
        }
        segments.push(Segment::Emote {
            alt: message[start_byte..end_byte].to_string(),
            id: item.emote_id.clone(),
        });
        last_utf16 = item.end;
        last_byte = end_byte;
    }
    if last_byte < message.len() {
        segments.push(Segment::Text(message[last_byte..].to_string()));
    }
    if segments.is_empty() {
        segments.push(Segment::Text(String::new()));
    }
    segments
}

// ── Badges puros (puerto de `badges.ts`) ──────────────────────────────────

/// `set_id → versión → URL`, con la versión `"*"` como comodín (igual que
/// la web). El interior va ordenado para que el comodín sea determinista.
pub type BadgeMap = HashMap<String, BTreeMap<String, String>>;

fn badge_cdn_url(uuid: &str) -> String {
    format!("{BADGE_CDN}{uuid}/2")
}

/// Siembra los 13 badges de reserva de la web.
pub fn seed_fallback(map: &mut BadgeMap) {
    for (set_id, uuid) in FALLBACK_BADGES {
        let mut versions = BTreeMap::new();
        versions.insert("*".to_string(), badge_cdn_url(uuid));
        map.insert((*set_id).to_string(), versions);
    }
}

/// Fusiona el JSON del gist (`sets[].set_id/versions[]`) en el mapa.
/// Devuelve `false` si la envoltura no es la esperada; los sets y
/// versiones parciales se toleran, como en la web.
pub fn merge_global_json(map: &mut BadgeMap, json: &str) -> bool {
    let Ok(payload) = serde_json::from_str::<serde_json::Value>(json) else {
        return false;
    };
    let Some(sets) = payload.get("sets").and_then(serde_json::Value::as_array) else {
        return false;
    };
    for set in sets {
        let Some(set_id) = set.get("set_id").and_then(serde_json::Value::as_str) else {
            continue;
        };
        if set_id.is_empty() {
            continue;
        }
        let mut versions: BTreeMap<String, String> = BTreeMap::new();
        if let Some(list) = set.get("versions").and_then(serde_json::Value::as_array) {
            for version in list {
                let id = match version.get("id") {
                    Some(serde_json::Value::String(text)) => text.clone(),
                    Some(serde_json::Value::Number(number)) => number.to_string(),
                    _ => continue,
                };
                let url = ["image_url_2x", "image_url_1x", "image_url_4x"]
                    .iter()
                    .find_map(|key| {
                        version
                            .get(*key)
                            .and_then(serde_json::Value::as_str)
                            .filter(|url| !url.is_empty())
                    });
                if let Some(url) = url {
                    versions.insert(id, url.to_string());
                }
            }
        }
        if versions.is_empty() {
            continue;
        }
        if let Some(first) = versions.get("1").cloned().or_else(|| {
            versions
                .iter()
                .find(|(key, _)| key.as_str() != "*")
                .map(|(_, url)| url.clone())
        }) {
            versions.insert("*".to_string(), first);
        }
        map.insert(set_id.to_string(), versions);
    }
    true
}

/// URL de un badge: versión exacta; si no, el tier numérico inferior (los
/// bits de 500 usan la imagen de 100); si no, el comodín `"*"`.
pub fn badge_image_url(map: &BadgeMap, set_id: &str, version: &str) -> Option<String> {
    let set = map.get(set_id)?;
    if let Some(url) = set.get(version) {
        return Some(url.clone());
    }
    if let Ok(wanted) = version.parse::<i64>() {
        let lower = set
            .keys()
            .filter_map(|key| key.parse::<i64>().ok())
            .filter(|tier| *tier <= wanted)
            .max();
        if let Some(tier) = lower
            && let Some(url) = set.get(&tier.to_string())
        {
            return Some(url.clone());
        }
    }
    set.get("*").cloned()
}

// ── Color de nombre (puerto de `resolveNameColor`) ────────────────────────

/// Nombre normalizado para el hash de color: minúsculas, `a-z0-9`, con
/// pliegue de acentos latinos comunes (sin crate de unicode: solo importa
/// que el color sea estable por usuario).
fn normalize_user_key(username: &str) -> String {
    username
        .to_lowercase()
        .chars()
        .filter_map(|ch| match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => Some('a'),
            'è' | 'é' | 'ê' | 'ë' => Some('e'),
            'ì' | 'í' | 'î' | 'ï' => Some('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => Some('o'),
            'ù' | 'ú' | 'û' | 'ü' => Some('u'),
            'ý' | 'ÿ' => Some('y'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            _ if ch.is_ascii_alphanumeric() => Some(ch),
            _ => None,
        })
        .collect()
}

fn hash_hue(username: &str) -> f32 {
    // FNV-1a de 32 bits, como `hashHue` de la web (con `Math.imul`).
    let mut hash: i32 = 2_166_136_261u32 as i32;
    for ch in normalize_user_key(username).chars() {
        hash ^= ch as i32;
        hash = hash.wrapping_mul(16_777_619);
    }
    hash.rem_euclid(360) as f32
}

fn hsl_to_hex(h: f32, s: f32, l: f32) -> String {
    let channel = |n: f32| {
        let k = ((n + h / 30.0) % 12.0 + 12.0) % 12.0;
        let a = (s / 100.0) * (l / 100.0).min(1.0 - l / 100.0);
        let v = (l / 100.0 - a * ((k - 3.0).min(9.0 - k)).max(-1.0)).clamp(0.0, 1.0);
        (v * 255.0).round() as u32
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(0.0),
        channel(8.0),
        channel(4.0)
    )
}

/// Color HSL muy claro y saturado, estable por usuario (modo `random`).
pub fn saturated_color_for(username: &str) -> String {
    hsl_to_hex(hash_hue(username), 100.0, 80.0)
}

/// Resuelve el color del nombre según el modo del esquema, igual que la
/// web en chat y mascotas.
pub fn resolve_name_color(
    mode: &str,
    user_color: &str,
    username: &str,
    custom_color: &str,
) -> String {
    match mode {
        "random" => saturated_color_for(username),
        "custom" => custom_color.to_string(),
        "white" => "#ffffff".to_string(),
        _ => {
            if user_color.is_empty() {
                "#ffffff".to_string()
            } else {
                user_color.to_string()
            }
        }
    }
}

// ── Tiempo (solo para la marca HH:MM y la expiración) ─────────────────────

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `HH:MM` en UTC desde milisegundos Unix (respaldo no-Windows y tests).
pub fn hhmm_utc(ms: i64) -> String {
    let day_secs = ms.div_euclid(1000).rem_euclid(86_400);
    format!("{:02}:{:02}", day_secs / 3600, (day_secs % 3600) / 60)
}

/// Hora actual `HH:MM`: local en Windows (vía el shim Win32), UTC si no.
pub fn timestamp_now() -> String {
    match crate::win32::local_hhmm() {
        Some((hour, minute)) => format!("{hour:02}:{minute:02}"),
        None => hhmm_utc(now_ms()),
    }
}

// ── Mensajes que guarda la app ────────────────────────────────────────────

/// Mensaje de chat listo para dibujar (lo construye el hilo dueño).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    /// Id local creciente (orden y clave de animación futura).
    pub id: u64,
    pub username: String,
    pub display_name: String,
    pub color: String,
    pub text: String,
    pub is_action: bool,
    pub msg_id: Option<String>,
    pub badges: Vec<BadgeRef>,
    pub emotes_tag: Option<String>,
    /// Ids de emote que aparecen en el texto (de los rangos parseados):
    /// permite saber si hay emotes animados visibles sin re-parsear tags.
    pub emote_ids: Vec<String>,
    /// Segmentos texto/emote ya troceados al recibir (con emotes): la
    /// vista no re-parsea los rangos en cada repintado.
    pub segments: Vec<Segment>,
    /// `true` si viene del broadcaster o un moderador (lo usará Pets).
    pub is_mod: bool,
    /// Marca `HH:MM` ya formateada al recibir (hora local en Windows).
    pub timestamp: String,
    /// Recepción en milisegundos Unix (para `message_timeout`).
    pub received_ms: i64,
}

/// Línea del chat: mensaje real o aviso de sistema. El mensaje va en
/// `Box` (clippy `large_enum_variant`: el enum vive en un `Vec`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatLine {
    Message(Box<ChatMessage>),
    System {
        text: String,
        error: bool,
        received_ms: i64,
    },
}

/// Estado de la conexión única, para el resumen del grupo Chat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatStatus {
    Connecting,
    Connected,
    Disconnected(String),
}

/// Evento que el hilo dueño (o el de imágenes) publica a la UI.
#[derive(Clone, Debug)]
pub enum ChatEvent {
    Message(Box<ChatMessage>),
    System {
        text: String,
        error: bool,
    },
    /// `CLEARCHAT` con usuario: quitar sus mensajes.
    Ban {
        username: String,
        duration: Option<u64>,
    },
    /// `CLEARCHAT` sin usuario: vaciar el chat.
    ClearAll,
    /// `CLEARMSG`: quitar el mensaje con ese id de Twitch.
    ClearMsg {
        id: String,
    },
    /// PNG de un emote ya descargado (o leído de la caché): la UI decodifica.
    EmoteImage {
        id: String,
        bytes: Vec<u8>,
    },
    /// PNG de un badge (`set/version`) ya resuelto por el hilo de imágenes.
    BadgeImage {
        key: String,
        bytes: Vec<u8>,
    },
    Status(ChatStatus),
}

/// Mensajes de ejemplo para la vista previa de ajustes (los 8 de la web:
/// `mockMessages` en `ui/render.ts`). Sin red: las imágenes todavía no
/// están en la caché, así que emotes y badges se ven como texto/respaldo
/// hasta que llega tráfico real con esos ids.
pub fn mock_messages() -> Vec<ChatLine> {
    let line = |id: u64,
                username: &str,
                display_name: &str,
                color: &str,
                text: &str,
                badges: &[(&str, &str)],
                emotes: Option<&str>,
                is_action: bool| {
        ChatLine::Message(Box::new(ChatMessage {
            badges: badges
                .iter()
                .map(|(set_id, version)| BadgeRef {
                    set_id: (*set_id).to_string(),
                    version: (*version).to_string(),
                })
                .collect(),
            emote_ids: emotes.map_or_else(Vec::new, |tag| {
                parse_emote_replacements(tag)
                    .into_iter()
                    .map(|r| r.emote_id)
                    .collect()
            }),
            segments: message_segments(text, emotes, true),
            emotes_tag: emotes.map(str::to_string),
            msg_id: None,
            is_mod: false,
            received_ms: 0,
            timestamp: "12:00".to_string(),
            id,
            username: username.to_string(),
            display_name: display_name.to_string(),
            color: color.to_string(),
            text: text.to_string(),
            is_action,
        }))
    };
    vec![
        line(
            1,
            "roldyoran",
            "roldyoran",
            "#a970ff",
            "Bienvenidos al chat. Aquí ves la vista previa en directo",
            &[("broadcaster", "1")],
            None,
            false,
        ),
        line(
            2,
            "moderador",
            "Moderador",
            "#00ad03",
            "Prueba emotes Kappa y colores",
            &[("moderator", "1")],
            Some("25:14-18"),
            false,
        ),
        line(
            3,
            "vip_user",
            "Vip_User",
            "#ff0080",
            "saluda a todos",
            &[("vip", "1")],
            None,
            true,
        ),
        line(
            4,
            "sub_fan",
            "Sub_Fan",
            "#00b7ff",
            "Llevo 14 meses aquí. Este overlay se lee bien en OBS con ?lite=1",
            &[("subscriber", "1")],
            None,
            false,
        ),
        line(
            5,
            "texto_largo",
            "Texto_Largo",
            "#ffaa00",
            "Este es un mensaje muy largo para probar el wrap, los bordes y cómo se comporta el fondo con blur cuando el texto ocupa tres o cuatro líneas seguidas en una fuente de 16-18px dentro del ancho de OBS de 380-520px. Debería seguir legible sin romper la tarjeta.",
            &[],
            None,
            false,
        ),
        line(
            6,
            "hype_train",
            "Hype_Train",
            "#7c3aed",
            "Kappa spamea y PogChamp aquí",
            &[("bits", "1")],
            Some("25:0-4/1902:15-22"),
            false,
        ),
        line(
            7,
            "mencionador",
            "Mencionador",
            "#00ffcc",
            "@roldyoran mira esto https://twitch.tv/roldyoran ¡qué buena jugada!",
            &[],
            None,
            false,
        ),
        line(
            8,
            "nuevo_viewer",
            "Nuevo_Viewer",
            "#cccccc",
            "primera vez por aquí, ¿el chat se ve bien con fondo transparente?",
            &[],
            None,
            false,
        ),
    ]
}

// ── Caché de imágenes en disco (hilo de imágenes) ─────────────────────────

/// Tope por subcarpeta (`emotes/` o `badges/`): un chat masivo no puede
/// hacer crecer la caché sin límite.
const MAX_CACHE_FILES: usize = 500;
const MAX_CACHE_BYTES: u64 = 32 * 1024 * 1024;

/// Entrada de la caché para planificar la expulsión (los menos recientes
/// primero), sin tocar el disco al planificar.
#[derive(Clone, Debug)]
pub struct CacheEntry {
    pub path: PathBuf,
    pub len: u64,
    pub modified: SystemTime,
}

/// Elige qué archivos borrar (los más antiguos) hasta quedar dentro del
/// tope de cantidad y de bytes.
pub fn plan_eviction(
    mut entries: Vec<CacheEntry>,
    max_files: usize,
    max_bytes: u64,
) -> Vec<PathBuf> {
    entries.sort_by_key(|entry| entry.modified);
    let mut to_remove = Vec::new();
    let mut total_bytes: u64 = entries.iter().map(|e| e.len).sum();
    let mut remaining = entries.len();
    for entry in entries {
        if remaining <= max_files && total_bytes <= max_bytes {
            break;
        }
        total_bytes = total_bytes.saturating_sub(entry.len);
        remaining -= 1;
        to_remove.push(entry.path);
    }
    to_remove
}

fn evict_dir(dir: &Path) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut entries = Vec::new();
    for entry in read_dir.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        entries.push(CacheEntry {
            modified: metadata.modified().unwrap_or(UNIX_EPOCH),
            path: entry.path(),
            len: metadata.len(),
        });
    }
    for path in plan_eviction(entries, MAX_CACHE_FILES, MAX_CACHE_BYTES) {
        let _ = fs::remove_file(path);
    }
}

/// Escribe atómico (temporal + `rename`) y luego aplica el tope.
fn write_cache_file(path: &Path, bytes: &[u8]) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
    evict_dir(parent);
}

/// Consulta única (bloqueante): solo la llaman los hilos dueños.
fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut response = agent
        .get(url)
        .header(
            "User-Agent",
            concat!("twitch-roldy-local/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| format!("Sin conexión: {e}"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    response
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("No se pudo leer la respuesta: {e}"))
}

/// Lee de la caché o descarga una vez y guarda. `None` si la red falla: el
/// mensaje se dibuja sin esa imagen y no se reintenta en esta sesión (el
/// hilo de imágenes deduplica por id, igual que un `<img>` roto en la web).
fn load_image_bytes(dir: &Path, file_name: &str, url: &str) -> Option<Vec<u8>> {
    let path = dir.join(file_name);
    if let Ok(bytes) = fs::read(&path) {
        return Some(bytes);
    }
    let bytes = fetch_bytes(url).ok()?;
    write_cache_file(&path, &bytes);
    Some(bytes)
}

/// Nombre de archivo seguro para un `set_id`/`version` de badge.
fn sanitize_file_part(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

// ── Decodificación para la UI ─────────────────────────────────────────────

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// `true` si los bytes son un PNG (la firma sola no alcanza).
pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() > PNG_SIGNATURE.len() && bytes.starts_with(&PNG_SIGNATURE)
}

/// Formato de una imagen por su firma. Twitch devuelve PNG para los emotes
/// estáticos pero GIF (a veces WebP) para los animados, en la misma URL
/// `3.0`: aceptar solo PNG dejaba el texto alternativo para siempre en
/// cada emote animado. GPUI reproduce los frames de GIF/WebP animados.
pub fn sniff_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if is_png(bytes) {
        Some(ImageFormat::Png)
    } else if bytes.len() > 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
        Some(ImageFormat::Gif)
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

/// Decodifica una imagen (PNG/GIF/WebP) según su firma. Consume los bytes
/// para no copiarlos; lo llama la UI al recibir la imagen, nunca un hilo
/// dueño. Los archivos ya cacheados como `{id}.png` con bytes GIF se
/// decodifican igual: manda el contenido, no la extensión.
pub fn decode_image(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let format = sniff_image_format(&bytes)?;
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// Emote ya decodificado en frames listos para dibujar (fase 2, ajuste):
/// la animación interna de GPUI solo avanza con la ventana enfocada por el
/// sistema operativo, y una overlay capturada en OBS detrás del juego
/// nunca lo está — el GIF quedaba congelado en el primer frame. Por eso
/// los frames se decodifican con la crate `image` (la misma que GPUI usa
/// por dentro) envueltos en el `RenderImage` nativo de GPUI, sin
/// re-codificar a PNG, y la vista elige por reloj (`frame_at`). Sirve
/// igual para los sprites de la fase 3.
#[derive(Clone, Debug)]
pub struct AnimatedEmote {
    pub frames: Vec<Arc<gpui_kit::RenderImage>>,
    /// Delay de cada frame en ms (0 = «sin delay»: se trata como 100 ms).
    pub delays_ms: Vec<u32>,
}

impl AnimatedEmote {
    /// Imagen de un solo frame (PNG o GIF/WebP estático).
    pub fn single(frame: Arc<gpui_kit::RenderImage>) -> Self {
        Self {
            frames: vec![frame],
            delays_ms: vec![0],
        }
    }

    pub fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Frame visible a `elapsed_ms` de entrar el mensaje (ciclo completo).
    pub fn frame_at(&self, elapsed_ms: i64) -> Option<&Arc<gpui_kit::RenderImage>> {
        let index = frame_index_at(&self.delays_ms, elapsed_ms);
        self.frames.get(index).or_else(|| self.frames.first())
    }

    /// Ms que faltan para el próximo cambio de frame (`None` si es único).
    /// El ticker duerme hasta ahí en vez de repintar a cadencia fija.
    pub fn next_change_in(&self, elapsed_ms: i64) -> Option<i64> {
        frame_boundary_in(&self.delays_ms, elapsed_ms)
    }
}

/// Índice de frame para un instante dentro del ciclo (puro, con tests).
/// Un delay de 0 vale 100 ms, como hacen los navegadores con los GIF.
pub fn frame_index_at(delays_ms: &[u32], elapsed_ms: i64) -> usize {
    if delays_ms.len() <= 1 {
        return 0;
    }
    let effective = |delay: &u32| if *delay == 0 { 100 } else { i64::from(*delay) };
    let total: i64 = delays_ms.iter().map(&effective).sum();
    if total <= 0 {
        return 0;
    }
    let mut remaining = elapsed_ms.rem_euclid(total);
    for (index, delay) in delays_ms.iter().enumerate() {
        let span = effective(delay);
        if remaining < span {
            return index;
        }
        remaining -= span;
    }
    delays_ms.len() - 1
}

/// Ms hasta el próximo cambio de frame desde `elapsed_ms` (puro, con
/// tests); `None` con un solo frame o ciclo vacío.
pub fn frame_boundary_in(delays_ms: &[u32], elapsed_ms: i64) -> Option<i64> {
    if delays_ms.len() <= 1 {
        return None;
    }
    let effective = |delay: &u32| if *delay == 0 { 100 } else { i64::from(*delay) };
    let total: i64 = delays_ms.iter().map(&effective).sum();
    if total <= 0 {
        return None;
    }
    let mut remaining = elapsed_ms.rem_euclid(total);
    for delay in delays_ms {
        let span = effective(delay);
        if remaining < span {
            return Some(span - remaining);
        }
        remaining -= span;
    }
    None
}

/// Recolecta los frames de un GIF/WebP animado como `RenderImage` de un
/// frame cada uno, con el mismo tratamiento que GPUI da por dentro
/// (RGBA→BGRA, ver `decode_animated_frames` en gpui-pre): cero
/// re-codificación y cero pérdida frente a los píxeles del GIF original.
fn collect_frames<'a>(decoder: impl image::AnimationDecoder<'a>) -> Option<AnimatedEmote> {
    let mut frames = Vec::new();
    let mut delays_ms = Vec::new();
    for frame in decoder.into_frames() {
        let Ok(mut frame) = frame else {
            continue;
        };
        let delay = frame.delay();
        for pixel in frame.buffer_mut().as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        frames.push(Arc::new(gpui_kit::RenderImage::new(vec![frame])));
        delays_ms.push(u32::try_from(Duration::from(delay).as_millis()).unwrap_or(u32::MAX));
    }
    if frames.len() > 1 {
        Some(AnimatedEmote { frames, delays_ms })
    } else {
        None
    }
}

fn decode_gif_frames(bytes: &[u8]) -> Option<AnimatedEmote> {
    let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    collect_frames(decoder)
}

fn decode_webp_frames(bytes: &[u8]) -> Option<AnimatedEmote> {
    let mut decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    if !decoder.has_animation() {
        return None;
    }
    let _ = decoder.set_background_color(image::Rgba([0, 0, 0, 0]));
    collect_frames(decoder)
}

/// Un frame estático como `RenderImage`, con el mismo camino que GPUI
/// usa por dentro para PNG/JPEG/GIF/WebP estáticos (orientación EXIF
/// incluida; los emotes de Twitch no la traen, pero cuesta lo mismo).
fn static_frame(bytes: &[u8], format: ImageFormat) -> Option<Arc<gpui_kit::RenderImage>> {
    use image::ImageDecoder as _;

    let format = match format {
        ImageFormat::Png => image::ImageFormat::Png,
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::Gif => image::ImageFormat::Gif,
        ImageFormat::Webp => image::ImageFormat::WebP,
        _ => return None,
    };
    let mut decoder = image::ImageReader::with_format(std::io::Cursor::new(bytes), format)
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    let mut data = image.into_rgba8();
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(gpui_kit::RenderImage::new(vec![
        image::Frame::new(data),
    ])))
}

/// Decodifica un emote en frames: GIF/WebP animados se trocean en
/// `RenderImage` por frame (una sola vez al bajar); el resto queda como
/// imagen única. `None` si no es una imagen reconocible.
pub fn decode_emote(bytes: Vec<u8>) -> Option<AnimatedEmote> {
    let format = sniff_image_format(&bytes)?;
    let animated = match format {
        ImageFormat::Gif => decode_gif_frames(&bytes),
        ImageFormat::Webp => decode_webp_frames(&bytes),
        _ => None,
    };
    if let Some(anim) = animated {
        return Some(anim);
    }
    static_frame(&bytes, format).map(AnimatedEmote::single)
}

// ── Hilo de imágenes ──────────────────────────────────────────────────────

enum ImageRequest {
    Emote(String),
    Badge(String, String),
}

/// Mapa de badges inicial: semillas → caché en disco → gist (una descarga
/// al primer arranque; después se lee de `cache/badges.json`).
fn load_badge_map(cache_dir: &Path) -> BadgeMap {
    let mut map = BadgeMap::new();
    seed_fallback(&mut map);
    let file = cache_dir.join("badges.json");
    if let Ok(text) = fs::read_to_string(&file)
        && merge_global_json(&mut map, &text)
    {
        return map;
    }
    if let Ok(bytes) = fetch_bytes(BADGE_JSON_URL)
        && let Ok(text) = String::from_utf8(bytes)
        && merge_global_json(&mut map, &text)
    {
        let _ = fs::create_dir_all(cache_dir);
        let _ = fs::write(&file, &text);
    }
    map
}

/// Segundo hilo dueño: resuelve badges, descarga emotes/badges una sola
/// vez a la caché de disco y publica los PNG por el mismo canal de eventos.
/// Vive separado del WebSocket para que una descarga lenta nunca retrase
/// el PONG de Twitch.
fn spawn_image_thread(events: Sender<ChatEvent>, cache_dir: PathBuf) -> mpsc::Sender<ImageRequest> {
    let (tx, rx) = mpsc::channel::<ImageRequest>();
    let spawned = std::thread::Builder::new()
        .name("chat-images".to_string())
        .spawn(move || {
            let badges = load_badge_map(&cache_dir);
            let mut seen_emotes: HashSet<String> = HashSet::new();
            let mut seen_badges: HashSet<(String, String)> = HashSet::new();
            while let Ok(request) = rx.recv() {
                match request {
                    ImageRequest::Emote(id) => {
                        if !seen_emotes.insert(id.clone()) {
                            continue;
                        }
                        let dir = cache_dir.join("emotes");
                        if let Some(bytes) =
                            load_image_bytes(&dir, &format!("{id}.png"), &emote_url(&id))
                        {
                            let _ = events.try_send(ChatEvent::EmoteImage { id, bytes });
                        }
                    }
                    ImageRequest::Badge(set_id, version) => {
                        if !seen_badges.insert((set_id.clone(), version.clone())) {
                            continue;
                        }
                        let Some(url) = badge_image_url(&badges, &set_id, &version) else {
                            continue;
                        };
                        let key = format!("{set_id}/{version}");
                        let file_name = format!(
                            "{}-{}.png",
                            sanitize_file_part(&set_id),
                            sanitize_file_part(&version)
                        );
                        let dir = cache_dir.join("badges");
                        if let Some(bytes) = load_image_bytes(&dir, &file_name, &url) {
                            let _ = events.try_send(ChatEvent::BadgeImage { key, bytes });
                        }
                    }
                }
            }
        });
    let _ = spawned;
    tx
}

// ── Hilo dueño del WebSocket ──────────────────────────────────────────────

type ChatSocket = tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<std::net::TcpStream>>;

fn send_event(events: &Sender<ChatEvent>, event: ChatEvent) {
    // Canal acotado: si la UI va llena, el evento se descarta (en un chat
    // masivo es preferible perder un aviso que bloquear el PONG).
    let _ = events.try_send(event);
}

/// Espera de reconexión (5 s, como la web) interrumpible por un canal
/// nuevo. `false` si se cerró la app (el `Sender` de configuración murió).
fn reconnect_wait(
    rx: &mpsc::Receiver<String>,
    current: &mut Option<String>,
    fallback: String,
) -> bool {
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(channel) => {
            *current = Some(channel);
            true
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            *current = Some(fallback);
            true
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => false,
    }
}

/// Traduce una línea IRC a eventos. El `PING` de texto de Twitch se
/// responde con `PONG` aquí mismo (los `Ping` de protocolo los responde
/// tungstenite solo).
fn handle_line(
    socket: &mut ChatSocket,
    raw: &str,
    events: &Sender<ChatEvent>,
    image_tx: &mpsc::Sender<ImageRequest>,
    next_id: &mut u64,
) {
    if raw.starts_with("PING") {
        let _ = socket.send(tungstenite::Message::Text("PONG".into()));
        return;
    }
    if raw.contains("CLEARCHAT") {
        if let Some(cleared) = parse_clear_chat(raw) {
            match cleared.username {
                Some(username) => send_event(
                    events,
                    ChatEvent::Ban {
                        duration: cleared.duration,
                        username,
                    },
                ),
                None => send_event(events, ChatEvent::ClearAll),
            }
        }
        return;
    }
    if raw.contains("CLEARMSG") {
        if let Some(cleared) = parse_clear_msg(raw) {
            send_event(
                events,
                ChatEvent::ClearMsg {
                    id: cleared.target_msg_id,
                },
            );
        }
        return;
    }
    let Some(parsed) = parse_privmsg(raw) else {
        return;
    };

    // Pedir las imágenes al hilo de imágenes (deduplica él).
    let mut emote_ids = Vec::new();
    if let Some(tag) = &parsed.emotes_tag {
        for replacement in parse_emote_replacements(tag) {
            emote_ids.push(replacement.emote_id.clone());
            let _ = image_tx.send(ImageRequest::Emote(replacement.emote_id));
        }
    }
    for badge in &parsed.badges {
        let _ = image_tx.send(ImageRequest::Badge(
            badge.set_id.clone(),
            badge.version.clone(),
        ));
    }

    let id = *next_id;
    *next_id = next_id.saturating_add(1);
    send_event(
        events,
        ChatEvent::Message(Box::new(ChatMessage {
            segments: message_segments(&parsed.message, parsed.emotes_tag.as_deref(), true),
            badges: parsed.badges,
            emote_ids,
            emotes_tag: parsed.emotes_tag,
            msg_id: parsed.msg_id,
            is_mod: parsed.is_mod,
            received_ms: now_ms(),
            timestamp: timestamp_now(),
            id,
            username: parsed.username,
            display_name: parsed.display_name,
            color: parsed.color,
            text: parsed.message,
            is_action: parsed.is_action,
        })),
    );
}

/// Bucle del hilo dueño: una sola conexión compartida. Duerme en
/// `recv_timeout` entre reconexiones y usa timeout de lectura de 1 s para
/// aplicar un cambio de canal sin esperar al próximo mensaje (los
/// `WouldBlock` de tungstenite son reintentables y no rompen el socket).
fn chat_owner_loop(
    rx: mpsc::Receiver<String>,
    events: Sender<ChatEvent>,
    image_tx: mpsc::Sender<ImageRequest>,
) {
    let mut current: Option<String> = None;
    let mut next_id: u64 = 1;
    loop {
        let channel = match current.clone() {
            Some(channel) => channel,
            None => match rx.recv() {
                Ok(channel) => channel,
                Err(_) => break,
            },
        };
        send_event(&events, ChatEvent::Status(ChatStatus::Connecting));

        let mut socket = match tungstenite::connect(TWITCH_WS_URL) {
            Ok((socket, _)) => socket,
            Err(error) => {
                send_event(
                    &events,
                    ChatEvent::Status(ChatStatus::Disconnected(format!(
                        "Sin conexión con Twitch: {error}"
                    ))),
                );
                send_event(
                    &events,
                    ChatEvent::System {
                        text: "Desconectado. Reconectando en 5s…".to_string(),
                        error: true,
                    },
                );
                if !reconnect_wait(&rx, &mut current, channel) {
                    break;
                }
                continue;
            }
        };

        if let tungstenite::stream::MaybeTlsStream::Rustls(stream) = socket.get_ref() {
            let _ = stream.sock.set_read_timeout(Some(Duration::from_secs(1)));
        }

        let nick = format!("justinfan{}", now_ms().rem_euclid(100_000));
        let mut hello_ok = true;
        for line in [
            "CAP REQ :twitch.tv/tags twitch.tv/commands".to_string(),
            format!("NICK {nick}"),
            format!("JOIN #{channel}"),
        ] {
            if socket
                .send(tungstenite::Message::Text(line.into()))
                .is_err()
            {
                hello_ok = false;
                break;
            }
        }
        if !hello_ok {
            if !reconnect_wait(&rx, &mut current, channel) {
                break;
            }
            continue;
        }

        send_event(&events, ChatEvent::Status(ChatStatus::Connected));
        let mut wait_before_reconnect = true;
        'read: loop {
            match rx.try_recv() {
                Ok(new_channel) => {
                    current = Some(new_channel);
                    wait_before_reconnect = false;
                    break 'read;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
            match socket.read() {
                Ok(tungstenite::Message::Text(text)) => {
                    for raw in text.as_str().split("\r\n").filter(|line| !line.is_empty()) {
                        handle_line(&mut socket, raw, &events, &image_tx, &mut next_id);
                    }
                }
                Ok(tungstenite::Message::Ping(payload)) => {
                    let _ = socket.send(tungstenite::Message::Pong(payload));
                }
                Ok(tungstenite::Message::Close(_)) => break 'read,
                Ok(_) => {}
                Err(error) => {
                    if let tungstenite::Error::Io(io_error) = &error
                        && matches!(io_error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
                    {
                        continue 'read;
                    }
                    send_event(
                        &events,
                        ChatEvent::Status(ChatStatus::Disconnected(format!(
                            "Conexión cortada: {error}"
                        ))),
                    );
                    send_event(
                        &events,
                        ChatEvent::System {
                            text: "Desconectado. Reconectando en 5s…".to_string(),
                            error: true,
                        },
                    );
                    break 'read;
                }
            }
        }

        if wait_before_reconnect {
            let fallback = current.clone().unwrap_or(channel);
            if !reconnect_wait(&rx, &mut current, fallback) {
                break;
            }
        }
    }
}

/// Servicio dueño del chat: `apply` envía el canal vigente; el hilo abre
/// (o reabre) la única conexión WebSocket compartida con Pets.
pub struct ChatService {
    tx: mpsc::Sender<String>,
}

impl ChatService {
    pub fn start(events: Sender<ChatEvent>, cache_dir: PathBuf) -> Self {
        let image_tx = spawn_image_thread(events.clone(), cache_dir);
        let (tx, rx) = mpsc::channel::<String>();
        let spawned = std::thread::Builder::new()
            .name("chat-owner".to_string())
            .spawn(move || chat_owner_loop(rx, events, image_tx));
        // Si el hilo no pudo nacer, `apply` fallará en silencio: la app
        // sigue y el panel muestra el estado en vez de caerse.
        let _ = spawned;
        Self { tx }
    }

    pub fn apply(&self, channel: String) {
        let _ = self.tx.send(channel);
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_como_la_web() {
        let tags = parse_irc_tags("badge-info=;badges=moderator/1;color=#FF0000;sinvalor");
        assert_eq!(tags.get("badges").map(String::as_str), Some("moderator/1"));
        assert_eq!(tags.get("color").map(String::as_str), Some("#FF0000"));
        assert!(!tags.contains_key("sinvalor"));
        assert!(parse_irc_tags("").is_empty());
    }

    #[test]
    fn color_por_defecto_y_sin_hash() {
        assert_eq!(normalize_color(None), "#38b6ff");
        assert_eq!(normalize_color(Some("")), "#38b6ff");
        assert_eq!(normalize_color(Some("ff0000")), "#ff0000");
        assert_eq!(normalize_color(Some("#00FF00")), "#00FF00");
    }

    #[test]
    fn privmsg_con_tags_y_accion() {
        let raw = "@badge-info=;badges=moderator/1,subscriber/6;color=#FF0000;display-name=Roldy;emotes=25:0-4;id=abc-123 :roldy!roldy@roldy.tmi.twitch.tv PRIVMSG #roldyoran :hola mundo";
        let parsed = parse_privmsg(raw).expect("privmsg válido");
        assert_eq!(parsed.username, "roldy");
        assert_eq!(parsed.display_name, "Roldy");
        assert_eq!(parsed.message, "hola mundo");
        assert_eq!(parsed.color, "#FF0000");
        assert!(!parsed.is_action);
        assert!(parsed.is_mod);
        assert_eq!(parsed.msg_id.as_deref(), Some("abc-123"));
        assert_eq!(parsed.emotes_tag.as_deref(), Some("25:0-4"));
        assert_eq!(parsed.badges.len(), 2);
        assert_eq!(parsed.badges[1].key(), "subscriber/6");

        let action = parse_privmsg(
            "@color=#00FF00;display-name=Juan :juan!juan@juan.tmi.twitch.tv PRIVMSG #canal :\u{1}ACTION saluda\u{1}",
        )
        .expect("action válida");
        assert!(action.is_action);
        assert_eq!(action.message, "saluda");
    }

    #[test]
    fn privmsg_sin_tags_y_no_privmsg() {
        let parsed = parse_privmsg(":anon!anon@anon.tmi.twitch.tv PRIVMSG #canal :hola sin tags")
            .expect("sin tags");
        assert_eq!(parsed.username, "anon");
        assert_eq!(parsed.display_name, "anon");
        assert_eq!(parsed.color, "#38b6ff");
        assert!(parse_privmsg("PING :tmi.twitch.tv").is_none());
        assert!(parse_privmsg(":server 001 user :welcome").is_none());
    }

    #[test]
    fn moderador_por_tag_y_por_badge() {
        let mut tags = HashMap::new();
        assert!(!is_moderator(&tags));
        tags.insert("mod".to_string(), "1".to_string());
        assert!(is_moderator(&tags));
        tags.insert("mod".to_string(), "0".to_string());
        tags.insert("badges".to_string(), "broadcaster/1".to_string());
        assert!(is_moderator(&tags));
        tags.insert("badges".to_string(), "subscriber/6".to_string());
        assert!(!is_moderator(&tags));
    }

    #[test]
    fn clear_chat_baneo_timeout_y_total() {
        let ban =
            parse_clear_chat(":tmi.twitch.tv CLEARCHAT #roldyoran :troll123").expect("baneado");
        assert_eq!(ban.channel, "roldyoran");
        assert_eq!(ban.username.as_deref(), Some("troll123"));
        assert_eq!(ban.duration, None);

        let timeout = parse_clear_chat(
            "@ban-duration=600;room-id=123 :tmi.twitch.tv CLEARCHAT #roldyoran :troll123",
        )
        .expect("timeout");
        assert_eq!(timeout.duration, Some(600));

        let total = parse_clear_chat(":tmi.twitch.tv CLEARCHAT #roldyoran").expect("total");
        assert_eq!(total.username, None);
        assert!(parse_clear_chat("PING :tmi.twitch.tv").is_none());
    }

    #[test]
    fn clear_msg_extrae_el_id() {
        let cleared = parse_clear_msg(
            "@login=troll;target-msg-id=uuid-1 :tmi.twitch.tv CLEARMSG #roldyoran :mensaje malo",
        )
        .expect("clearmsg");
        assert_eq!(cleared.channel, "roldyoran");
        assert_eq!(cleared.target_msg_id, "uuid-1");
        assert!(parse_clear_msg(":tmi.twitch.tv CLEARMSG #canal :hola").is_none());
    }

    #[test]
    fn emotes_por_rangos_como_la_web() {
        let segments = message_segments("Kappa hola Kappa", Some("25:0-4,11-15"), true);
        assert_eq!(
            segments,
            vec![
                Segment::Emote {
                    id: "25".to_string(),
                    alt: "Kappa".to_string(),
                },
                Segment::Text(" hola ".to_string()),
                Segment::Emote {
                    id: "25".to_string(),
                    alt: "Kappa".to_string(),
                },
            ]
        );
        assert_eq!(
            message_segments("Kappa hola", Some("25:0-4"), false),
            vec![Segment::Text("Kappa hola".to_string())]
        );
        assert_eq!(
            message_segments("hola", Some("malformado"), true),
            vec![Segment::Text("hola".to_string())]
        );
    }

    #[test]
    fn emotes_tras_un_emoji_no_se_desplazan() {
        // En UTF-16, 😀 ocupa 2 unidades: "Kappa" empieza en la 3.
        let segments = message_segments("\u{1F600} Kappa", Some("25:3-7"), true);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0], Segment::Text("\u{1F600} ".to_string()));
        assert_eq!(
            segments[1],
            Segment::Emote {
                id: "25".to_string(),
                alt: "Kappa".to_string(),
            }
        );
    }

    #[test]
    fn url_de_emote_como_la_web() {
        assert_eq!(
            emote_url("25"),
            "https://static-cdn.jtvnw.net/emoticons/v2/25/default/dark/3.0"
        );
    }

    #[test]
    fn badges_semilla_y_tiers() {
        let mut map = BadgeMap::new();
        seed_fallback(&mut map);
        assert_eq!(
            badge_image_url(&map, "moderator", "1").as_deref(),
            Some("https://static-cdn.jtvnw.net/badges/v1/3267646d-33f0-4b17-b3df-f923a41db1d0/2")
        );
        assert_eq!(badge_image_url(&map, "desconocido", "1"), None);

        let merged = merge_global_json(
            &mut map,
            r#"{"sets":[{"set_id":"bits","versions":[
                {"id":"1000","image_url_2x":"https://ejemplo/bits1000.png"},
                {"id":"100","image_url_1x":"https://ejemplo/bits100.png"}
            ]}]}"#,
        );
        assert!(merged);
        // 500 no existe: cae al tier inferior (100), como en la web.
        assert_eq!(
            badge_image_url(&map, "bits", "500").as_deref(),
            Some("https://ejemplo/bits100.png")
        );
        assert_eq!(
            badge_image_url(&map, "bits", "10000").as_deref(),
            Some("https://ejemplo/bits1000.png")
        );
        assert!(!merge_global_json(&mut map, "{}"));
        assert!(!merge_global_json(&mut map, "no json"));
    }

    #[test]
    fn color_de_nombre_segun_modo() {
        assert_eq!(
            resolve_name_color("twitch", "#ff0000", "ash", "#38b6ff"),
            "#ff0000"
        );
        assert_eq!(
            resolve_name_color("twitch", "", "ash", "#38b6ff"),
            "#ffffff"
        );
        assert_eq!(
            resolve_name_color("white", "#ff0000", "ash", "#38b6ff"),
            "#ffffff"
        );
        assert_eq!(
            resolve_name_color("custom", "#ff0000", "ash", "#123456"),
            "#123456"
        );
        // Aleatorio: estable y sin distinguir mayúsculas.
        assert_eq!(
            resolve_name_color("random", "", "Ash", "#38b6ff"),
            resolve_name_color("random", "", "ash", "#38b6ff")
        );
    }

    #[test]
    fn hora_utc_y_ciclos_de_opciones() {
        assert_eq!(hhmm_utc(0), "00:00");
        assert_eq!(hhmm_utc(3_723_000), "01:02");
        assert_eq!(hhmm_utc(86_399_000), "23:59");
        assert_eq!(hhmm_utc(-60_000), "23:59");
        assert_eq!(cycle_choice(FONT_CHOICES, "inter", 1), "system");
        assert_eq!(cycle_choice(FONT_CHOICES, "inter", -1), "pixel");
        assert_eq!(cycle_choice(FONT_CHOICES, "inexistente", 1), "system");
        assert_eq!(choice_label(FONT_CHOICES, "mono"), "JetBrains Mono");
        assert_eq!(choice_label(FONT_CHOICES, "arial"), "arial");
    }

    #[test]
    fn lite_recorta_el_maximo_a_16() {
        let mut cfg = ChatSettings {
            max_messages: 100,
            ..Default::default()
        };
        assert_eq!(effective_max_messages(&cfg), 100);
        cfg.lite = true;
        assert_eq!(effective_max_messages(&cfg), 16);
        cfg.max_messages = 10;
        assert_eq!(effective_max_messages(&cfg), 10);
    }

    #[test]
    fn eviccion_por_antiguedad() {
        let entry = |name: &str, len: u64, secs: u64| CacheEntry {
            modified: UNIX_EPOCH + Duration::from_secs(secs),
            path: PathBuf::from(name),
            len,
        };
        // Por cantidad: sobran 2, salen los dos más antiguos.
        let removed = plan_eviction(
            vec![
                entry("a", 10, 30),
                entry("b", 10, 10),
                entry("c", 10, 20),
                entry("d", 10, 40),
            ],
            2,
            u64::MAX,
        );
        assert_eq!(removed, vec![PathBuf::from("b"), PathBuf::from("c")]);
        // Por bytes: 3×100 con tope 150 → salen los dos antiguos.
        let removed = plan_eviction(
            vec![
                entry("a", 100, 30),
                entry("b", 100, 10),
                entry("c", 100, 20),
            ],
            500,
            150,
        );
        assert_eq!(removed, vec![PathBuf::from("b"), PathBuf::from("c")]);
        // Dentro del tope no se toca nada.
        assert!(plan_eviction(vec![entry("a", 100, 1)], 500, 150).is_empty());
    }

    #[test]
    fn png_de_la_firma_y_los_mocks() {
        assert!(is_png(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1]));
        assert!(!is_png(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
        assert_eq!(mock_messages().len(), 8);
    }

    #[test]
    fn formatos_por_firma_para_emotes_animados() {
        // Un GIF89a mínimo (1×1) y un WebP mínimo: Twitch los usa en la
        // misma URL 3.0 cuando el emote es animado.
        let gif: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
        let webp: &[u8] = b"RIFF\x0e\x00\x00\x00WEBPVP8 \x04\x00\x00\x00\x10\x00\x00\x00";
        assert_eq!(sniff_image_format(gif), Some(ImageFormat::Gif));
        assert_eq!(sniff_image_format(webp), Some(ImageFormat::Webp));
        let png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1];
        assert_eq!(sniff_image_format(&png), Some(ImageFormat::Png));
        assert_eq!(sniff_image_format(b"no es imagen"), None);
        // Y decodifican sin rechazar (antes el GIF quedaba como texto).
        assert!(decode_image(gif.to_vec()).is_some());
        assert!(decode_image(b"basura".to_vec()).is_none());
    }

    #[test]
    fn frame_segun_reloj_y_delay_cero() {
        let delays = [100, 200, 300];
        assert_eq!(frame_index_at(&delays, 0), 0);
        assert_eq!(frame_index_at(&delays, 99), 0);
        assert_eq!(frame_index_at(&delays, 100), 1);
        assert_eq!(frame_index_at(&delays, 299), 1);
        assert_eq!(frame_index_at(&delays, 300), 2);
        assert_eq!(frame_index_at(&delays, 599), 2);
        // El ciclo vuelve a empezar; tiempos negativos envuelven.
        assert_eq!(frame_index_at(&delays, 600), 0);
        assert_eq!(frame_index_at(&delays, -1), 2);
        // Delay 0 = 100 ms, como en los navegadores.
        assert_eq!(frame_index_at(&[0, 0], 150), 1);
        assert_eq!(frame_index_at(&[50], 10_000), 0);
        assert_eq!(frame_index_at(&[], 10_000), 0);
        // Próximo cambio: lo que falta del frame en curso.
        assert_eq!(frame_boundary_in(&delays, 0), Some(100));
        assert_eq!(frame_boundary_in(&delays, 99), Some(1));
        assert_eq!(frame_boundary_in(&delays, 100), Some(200));
        assert_eq!(frame_boundary_in(&delays, 599), Some(1));
        assert_eq!(frame_boundary_in(&delays, 600), Some(100));
        assert_eq!(frame_boundary_in(&[50], 0), None);
    }

    #[test]
    fn gif_animado_se_decodifica_en_frames() {
        // GIF89a 1×1 de 2 frames (negro 100 ms, blanco 200 ms), LZW mínimo.
        let gif: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\
            \x21\xf9\x04\x01\x0a\x00\x00\x00\
            ,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00\
            \x21\xf9\x04\x01\x14\x00\x00\x00\
            ,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02L\x01\x00\
            ;";
        let anim = decode_emote(gif.to_vec()).expect("gif animado válido");
        assert!(anim.is_animated());
        assert_eq!(anim.frames.len(), 2);
        assert_eq!(anim.delays_ms, vec![100, 200]);
        assert!(anim.frame_at(0).is_some());
        assert!(anim.frame_at(150).is_some());
    }
}
