//! Estado global de la aplicación y bomba de eventos de red.
//!
//! `AppState` es la única fuente de verdad: ajustes persistidos, último
//! valor del contador, temporizador de la cuenta atrás y handles de las
//! ventanas. El hilo dueño del Counter publica eventos por un canal
//! acotado; aquí se drenan en una tarea de GPUI, sin polling, igual que la
//! bomba de audio de pngtuber-lite. La cuenta atrás se actualiza con un
//! ticker de fondo que solo notifica cuando cambia el segundo mostrado.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_channel::Receiver;
use gpui_kit::*;

use crate::features::countdown::CountdownTimer;
use crate::features::counter::{CounterEvent, CounterPollConfig, CounterService};
use crate::features::settings::{Paths, Settings, hex_string, normalize_channel, parse_hex_color};

/// Ahora en milisegundos Unix (solo para deadlines; nunca en callbacks).
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn factor(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

/// Color `#RRGGBB` ya validado por la vista, o `None` si no parsea.
fn validated_hex(text: &str) -> Option<String> {
    parse_hex_color(text).map(hex_string)
}

/// Estado compartido por la ventana de ajustes y las ventanas overlay.
pub struct AppState {
    pub settings: Settings,
    pub paths: Paths,
    counter: CounterService,
    /// Último número de espectadores conocido; `None` hasta la primera
    /// respuesta de decapi.me.
    pub viewers: Option<u64>,
    pub counter_error: Option<String>,
    /// Temporizador en marcha o terminado; `None` en vista previa.
    pub countdown_timer: Option<CountdownTimer>,
    /// Segundo mostrado por la cuenta atrás cuando hay temporizador.
    pub countdown_remaining: Option<u64>,
    pub countdown_finished: bool,
    pub countdown_window: Option<AnyWindowHandle>,
    pub counter_window: Option<AnyWindowHandle>,
    pub main_window: Option<AnyWindowHandle>,
    pub storage_error: Option<String>,
    #[allow(dead_code)]
    pump: Task<()>,
    #[allow(dead_code)]
    ticker: Task<()>,
}

impl AppState {
    /// Crea el estado, arranca el hilo del Counter y engancha la bomba de
    /// eventos y el ticker de la cuenta atrás.
    pub fn new(cx: &mut Context<Self>, paths: Paths, settings: Settings) -> Self {
        let (events_tx, events_rx) = async_channel::bounded(8);
        let counter = CounterService::start(events_tx);
        let pump = cx.spawn(async move |this, cx| {
            drain_counter(events_rx, this, cx).await;
        });
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                let running = this
                    .update(cx, |state, _| {
                        state.countdown_timer.is_some() && !state.countdown_finished
                    })
                    .unwrap_or(false);
                let wait = if running {
                    Duration::from_millis(200)
                } else {
                    Duration::from_millis(500)
                };
                cx.background_executor().timer(wait).await;
                let alive = this
                    .update(cx, |state, cx| {
                        if state.tick_countdown(now_ms()) {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });

        let mut state = Self {
            settings,
            paths,
            counter,
            viewers: None,
            counter_error: None,
            countdown_timer: None,
            countdown_remaining: None,
            countdown_finished: false,
            countdown_window: None,
            counter_window: None,
            main_window: None,
            storage_error: None,
            pump,
            ticker,
        };
        state.apply_counter();
        state
    }

    /// Guarda los ajustes de forma atómica y deja constancia de un fallo.
    pub fn persist(&mut self) {
        match self.settings.save(&self.paths) {
            Ok(()) => self.storage_error = None,
            Err(error) => self.storage_error = Some(format!("No se pudo guardar: {error:#}")),
        }
    }

    /// Aplica canal e intervalo vigentes al hilo dueño del Counter.
    pub fn apply_counter(&self) {
        self.counter.apply(CounterPollConfig {
            channel: self.settings.channel.clone(),
            refresh_sec: u64::from(self.settings.counter.refresh_sec),
        });
    }

    // ── Canal ─────────────────────────────────────────────────────────────

    pub fn set_channel(&mut self, text: &str) {
        let Some(channel) = normalize_channel(text) else {
            return;
        };
        if channel == self.settings.channel {
            return;
        }
        self.settings.channel = channel;
        self.persist();
        self.apply_counter();
    }

    // ── Cuenta atrás ──────────────────────────────────────────────────────

    /// Segundo a mostrar: el restante si hay temporizador, o los minutos
    /// completos en vista previa.
    pub fn countdown_display_secs(&self) -> u64 {
        if self.countdown_finished {
            0
        } else if let Some(remaining) = self.countdown_remaining {
            remaining
        } else {
            u64::from(self.settings.countdown.minutes) * 60
        }
    }

    pub fn countdown_running(&self) -> bool {
        self.countdown_timer.is_some() && !self.countdown_finished
    }

    /// Arranca (o reinicia) la cuenta atrás con los minutos vigentes.
    pub fn start_countdown(&mut self) {
        let minutes = self.settings.countdown.minutes;
        self.countdown_timer = Some(CountdownTimer::start(now_ms(), minutes));
        self.countdown_remaining = Some(u64::from(minutes) * 60);
        self.countdown_finished = false;
    }

    /// Vuelve a la vista previa: sin temporizador, con los minutos llenos.
    pub fn reset_countdown(&mut self) {
        self.countdown_timer = None;
        self.countdown_remaining = None;
        self.countdown_finished = false;
    }

    /// Avanza el temporizador; devuelve `true` si el segundo cambió.
    fn tick_countdown(&mut self, now: i64) -> bool {
        let Some(timer) = self.countdown_timer else {
            return false;
        };
        let remaining = timer.remaining_secs(now);
        let finished = timer.is_finished(now);
        let changed =
            self.countdown_remaining != Some(remaining) || (finished && !self.countdown_finished);
        self.countdown_remaining = Some(remaining);
        if finished {
            self.countdown_finished = true;
        }
        changed
    }

    pub fn set_countdown_minutes(&mut self, minutes: u32) {
        let minutes = minutes.clamp(1, 180);
        if minutes == self.settings.countdown.minutes {
            return;
        }
        self.settings.countdown.minutes = minutes;
        self.persist();
        if self.countdown_timer.is_some() && !self.countdown_finished {
            // Cambiar la duración en marcha equivale a reiniciar, como
            // volver a pegar la URL en la web.
            self.start_countdown();
        } else if self.countdown_finished {
            self.reset_countdown();
        }
    }

    pub fn set_countdown_label(&mut self, text: String) {
        let text: String = text.chars().take(40).collect();
        if text == self.settings.countdown.label {
            return;
        }
        self.settings.countdown.label = text;
        self.persist();
    }

    pub fn set_countdown_end_text(&mut self, text: String) {
        let text: String = text.chars().take(40).collect();
        if text == self.settings.countdown.end_text {
            return;
        }
        self.settings.countdown.end_text = text;
        self.persist();
    }

    pub fn set_countdown_font_size(&mut self, font_size: u32) {
        let font_size = font_size.clamp(12, 200);
        if font_size == self.settings.countdown.font_size {
            return;
        }
        self.settings.countdown.font_size = font_size;
        self.persist();
    }

    pub fn set_countdown_text_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.countdown.text_color {
                self.settings.countdown.text_color = color;
                self.persist();
            }
        }
    }

    pub fn set_countdown_bg_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.countdown.bg_color {
                self.settings.countdown.bg_color = color;
                self.persist();
            }
        }
    }

    pub fn set_countdown_bg_opacity(&mut self, opacity: f32) {
        let opacity = factor(opacity, 0.75);
        if (opacity - self.settings.countdown.bg_opacity).abs() < f32::EPSILON {
            return;
        }
        self.settings.countdown.bg_opacity = opacity;
        self.persist();
    }

    pub fn set_countdown_border_radius(&mut self, radius: u32) {
        let radius = radius.min(48);
        if radius == self.settings.countdown.border_radius {
            return;
        }
        self.settings.countdown.border_radius = radius;
        self.persist();
    }

    pub fn set_countdown_show_label(&mut self, show: bool) {
        if show == self.settings.countdown.show_label {
            return;
        }
        self.settings.countdown.show_label = show;
        self.persist();
    }

    pub fn set_countdown_show_background(&mut self, show: bool) {
        if show == self.settings.countdown.show_background {
            return;
        }
        self.settings.countdown.show_background = show;
        self.persist();
    }

    pub fn set_countdown_show_border(&mut self, show: bool) {
        if show == self.settings.countdown.show_border {
            return;
        }
        self.settings.countdown.show_border = show;
        self.persist();
    }

    // ── Counter ───────────────────────────────────────────────────────────

    pub fn set_counter_refresh_sec(&mut self, refresh_sec: u32) {
        let refresh_sec = refresh_sec.clamp(10, 120);
        if refresh_sec == self.settings.counter.refresh_sec {
            return;
        }
        self.settings.counter.refresh_sec = refresh_sec;
        self.persist();
        self.apply_counter();
    }

    pub fn set_counter_font_size(&mut self, font_size: u32) {
        let font_size = font_size.clamp(16, 80);
        if font_size == self.settings.counter.font_size {
            return;
        }
        self.settings.counter.font_size = font_size;
        self.persist();
    }

    pub fn set_counter_icon_size(&mut self, icon_size: u32) {
        let icon_size = icon_size.clamp(24, 96);
        if icon_size == self.settings.counter.icon_size {
            return;
        }
        self.settings.counter.icon_size = icon_size;
        self.persist();
    }

    pub fn set_counter_text_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.counter.text_color {
                self.settings.counter.text_color = color;
                self.persist();
            }
        }
    }

    pub fn set_counter_outline_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.counter.outline_color {
                self.settings.counter.outline_color = color;
                self.persist();
            }
        }
    }

    pub fn set_counter_bg_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.counter.bg_color {
                self.settings.counter.bg_color = color;
                self.persist();
            }
        }
    }

    pub fn set_counter_icon_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text) {
            if color != self.settings.counter.icon_color {
                self.settings.counter.icon_color = color;
                self.persist();
            }
        }
    }

    pub fn set_counter_bg_opacity(&mut self, opacity: f32) {
        let opacity = factor(opacity, 0.75);
        if (opacity - self.settings.counter.bg_opacity).abs() < f32::EPSILON {
            return;
        }
        self.settings.counter.bg_opacity = opacity;
        self.persist();
    }

    pub fn set_counter_border_radius(&mut self, radius: u32) {
        let radius = radius.min(48);
        if radius == self.settings.counter.border_radius {
            return;
        }
        self.settings.counter.border_radius = radius;
        self.persist();
    }

    pub fn set_counter_show_background(&mut self, show: bool) {
        if show == self.settings.counter.show_background {
            return;
        }
        self.settings.counter.show_background = show;
        self.persist();
    }

    pub fn set_counter_show_border(&mut self, show: bool) {
        if show == self.settings.counter.show_border {
            return;
        }
        self.settings.counter.show_border = show;
        self.persist();
    }

    pub fn set_counter_show_icon(&mut self, show: bool) {
        if show == self.settings.counter.show_icon {
            return;
        }
        self.settings.counter.show_icon = show;
        self.persist();
    }

    pub fn set_counter_show_outline(&mut self, show: bool) {
        if show == self.settings.counter.show_outline {
            return;
        }
        self.settings.counter.show_outline = show;
        self.persist();
    }

    fn on_counter_event(&mut self, event: CounterEvent) -> bool {
        match event {
            CounterEvent::Viewers(n) => {
                let changed = self.viewers != Some(n) || self.counter_error.is_some();
                self.viewers = Some(n);
                self.counter_error = None;
                changed
            }
            CounterEvent::Error(message) => {
                // Se conserva el último número conocido; solo se avisa del
                // fallo si es nuevo.
                let changed = self.counter_error.as_deref() != Some(message.as_str());
                self.counter_error = Some(message);
                changed
            }
        }
    }
}

/// Drena eventos del Counter hasta que se cierre el canal o muera el
/// estado. Tras el primer `recv`, vacía con `try_recv` y aplica el lote en
/// orden con una sola notificación.
async fn drain_counter(
    events: Receiver<CounterEvent>,
    this: WeakEntity<AppState>,
    cx: &mut AsyncApp,
) {
    while let Ok(first) = events.recv().await {
        let alive = this
            .update(cx, |state, cx| {
                let mut changed = state.on_counter_event(first);
                while let Ok(event) = events.try_recv() {
                    changed |= state.on_counter_event(event);
                }
                if changed {
                    cx.notify();
                }
            })
            .is_ok();
        if !alive {
            break;
        }
    }
}
