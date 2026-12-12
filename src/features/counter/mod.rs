//! Contador de espectadores: URL y parseo puros, y el hilo dueño que hace
//! el polling a decapi.me. La UI nunca toca la red (mismo patrón que el
//! audio de pngtuber-lite): el hilo duerme en `recv_timeout`, despierta
//! para consultar y publica el resultado por un canal acotado.

pub mod view;

pub use view::CounterOverlayView;
pub use view::box_view;

use std::sync::mpsc;
use std::time::Duration;

use async_channel::Sender;

/// Configuración vigente que el hilo dueño aplica sin reconectar nada:
/// solo cambia el intervalo y el canal de la siguiente consulta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterPollConfig {
    pub channel: String,
    pub refresh_sec: u64,
}

impl CounterPollConfig {
    pub fn interval(&self) -> Duration {
        Duration::from_secs(self.refresh_sec.max(10))
    }
}

/// Resultado de una consulta publicado a la UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CounterEvent {
    Viewers(u64),
    Error(String),
}

/// URL de decapi.me idéntica a la de la web.
pub fn viewercount_url(channel: &str) -> String {
    let bare = channel.trim().trim_start_matches('#');
    format!("https://decapi.me/twitch/viewercount/{bare}")
}

/// decapi.me responde el número como texto plano (`"42\n"`). Cualquier otra
/// cosa (página de error, vacío) es `None` y la UI conserva el último valor.
pub fn parse_viewers(text: &str) -> Option<u64> {
    let trimmed = text.trim();
    if let Ok(n) = trimmed.parse::<u64>() {
        return Some(n);
    }
    // Tolerancia mínima: un decimal como "42.0" vale por su parte entera.
    let value: f64 = trimmed.parse().ok()?;
    if value.is_finite() && value >= 0.0 {
        Some(value.floor() as u64)
    } else {
        None
    }
}

/// Consulta única (bloqueante): solo la llama el hilo dueño.
fn fetch_viewers(channel: &str) -> Result<u64, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let url = viewercount_url(channel);
    let mut response = agent
        .get(&url)
        .header(
            "User-Agent",
            concat!("twitch-roldy-local/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| format!("Sin conexión con decapi.me: {e}"))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(format!("decapi.me respondió HTTP {status}"));
    }
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("No se pudo leer la respuesta: {e}"))?;
    parse_viewers(&body).ok_or_else(|| "Respuesta no numérica de decapi.me".to_string())
}

/// Servicio dueño del polling. `apply` envía la configuración vigente; el
/// hilo la recibe dormido y consulta al momento y luego cada intervalo.
pub struct CounterService {
    tx: mpsc::Sender<CounterPollConfig>,
}

impl CounterService {
    pub fn start(events: Sender<CounterEvent>) -> Self {
        let (tx, rx) = mpsc::channel::<CounterPollConfig>();
        let spawned = std::thread::Builder::new()
            .name("counter-owner".to_string())
            .spawn(move || {
                let mut current: Option<CounterPollConfig> = None;
                loop {
                    let wait = current
                        .as_ref()
                        .map_or(Duration::from_secs(3600), CounterPollConfig::interval);
                    match rx.recv_timeout(wait) {
                        Ok(config) => {
                            current = Some(config);
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    let Some(config) = current.clone() else {
                        continue;
                    };
                    let event = match fetch_viewers(&config.channel) {
                        Ok(n) => CounterEvent::Viewers(n),
                        Err(message) => CounterEvent::Error(message),
                    };
                    // Canal acotado: si la UI va llena de mensajes, este
                    // resultado se descarta; el siguiente llega en segundos.
                    if events.try_send(event).is_err() && events.is_closed() {
                        break;
                    }
                }
            });
        // Si el hilo no pudo nacer, `apply` fallará en silencio: la app
        // sigue y el panel muestra el error en vez de caerse.
        let _ = spawned;
        Self { tx }
    }

    pub fn apply(&self, config: CounterPollConfig) {
        let _ = self.tx.send(config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_como_la_web() {
        assert_eq!(
            viewercount_url("roldyoran"),
            "https://decapi.me/twitch/viewercount/roldyoran"
        );
        assert_eq!(
            viewercount_url("#Neo"),
            "https://decapi.me/twitch/viewercount/Neo"
        );
    }

    #[test]
    fn parsea_el_texto_de_decapi() {
        assert_eq!(parse_viewers("42"), Some(42));
        assert_eq!(parse_viewers("42\n"), Some(42));
        assert_eq!(parse_viewers(" 0 "), Some(0));
        assert_eq!(parse_viewers("15000"), Some(15_000));
        assert_eq!(parse_viewers(""), None);
        assert_eq!(parse_viewers("error"), None);
        assert_eq!(parse_viewers("-3"), None);
    }

    #[test]
    fn intervalo_minimo_diez_segundos() {
        let config = CounterPollConfig {
            channel: "roldyoran".to_string(),
            refresh_sec: 5,
        };
        assert_eq!(config.interval(), Duration::from_secs(10));
    }
}
