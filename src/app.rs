//! Estado global de la aplicación y bomba de eventos de red.
//!
//! `AppState` es la única fuente de verdad: ajustes persistidos, último
//! valor del contador, temporizador de la cuenta atrás y handles de las
//! ventanas. El hilo dueño del Counter publica eventos por un canal
//! acotado; aquí se drenan en una tarea de GPUI, sin polling, igual que la
//! bomba de audio de pngtuber-lite. La cuenta atrás se actualiza con un
//! ticker de fondo que solo notifica cuando cambia el segundo mostrado.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_channel::Receiver;
use gpui_kit::*;

use crate::features::chat::{
    AnimatedEmote, ChatEvent, ChatLine, ChatService, ChatStatus, decode_emote, decode_image,
    effective_max_messages, frame_index_at,
};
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
    chat_service: ChatService,
    /// Líneas visibles del chat, de la más antigua a la más reciente (el
    /// recorte a `max_messages` ocurre al publicar, no al dibujar).
    pub chat_lines: Vec<ChatLine>,
    pub chat_status: ChatStatus,
    pub chat_window: Option<AnyWindowHandle>,
    /// Emotes ya descargados por el hilo de imágenes, decodificados una vez
    /// (con sus frames si son animados: ver `AnimatedEmote`).
    pub emote_images: HashMap<String, AnimatedEmote>,
    /// Ids de emote con más de un frame (para el ticker de animación).
    pub animated_emote_ids: HashSet<String>,
    /// Último sello de frames notificado: el ticker duerme hasta el
    /// próximo cambio real y no repinta si ningún frame cambió.
    emote_stamp: u64,
    /// La vista previa del chat está visible en ajustes (lo marca el grupo
    /// al abrirse/cerrarse): con la ventana overlay o la preview a la
    /// vista, el ticker corre a cadencia de frame.
    pub chat_preview_visible: bool,
    pub badge_images: HashMap<String, Arc<gpui_kit::Image>>,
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
    chat_pump: Task<()>,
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
        // Canal del chat más hondo que el del Counter: en un chat activo
        // entran decenas de mensajes por segundo y el lote se aplica con
        // una sola notificación.
        let (chat_tx, chat_rx) = async_channel::bounded(256);
        let chat_service = ChatService::start(chat_tx, paths.cache.clone());
        let chat_pump = cx.spawn(async move |this, cx| {
            drain_chat(chat_rx, this, cx).await;
        });
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                // Dormir hasta el próximo evento real: el cambio de frame
                // de algún emote animado visible (nunca menos de 10 ms),
                // la cuenta atrás corriendo (200 ms) o el reposo (500 ms).
                // Repintar a cadencia fija disparaba el CPU sin animar más.
                let wait = this
                    .update(cx, |state, _| {
                        let mut wait = Duration::from_millis(500);
                        if state.countdown_timer.is_some() && !state.countdown_finished {
                            wait = Duration::from_millis(200);
                        }
                        if let Some(ms) = state.next_emote_change_ms(now_ms()) {
                            let anim = Duration::from_millis(ms.clamp(10, 500) as u64);
                            wait = wait.min(anim);
                        }
                        wait
                    })
                    .unwrap_or(Duration::from_millis(500));
                cx.background_executor().timer(wait).await;
                let alive = this
                    .update(cx, |state, cx| {
                        let now = now_ms();
                        // El mismo ticker vence los mensajes del chat
                        // cuando `message_timeout` está activo y repinta
                        // solo si algún frame animado cambió de verdad.
                        let mut changed = state.tick_countdown(now);
                        changed |= state.expire_chat(now);
                        if state.chat_animating() {
                            let stamp = state.emote_frame_stamp(now);
                            if stamp != state.emote_stamp {
                                state.emote_stamp = stamp;
                                changed = true;
                            }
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
        });

        let state = Self {
            settings,
            paths,
            counter,
            chat_service,
            chat_lines: Vec::new(),
            chat_status: ChatStatus::Connecting,
            chat_window: None,
            emote_images: HashMap::new(),
            animated_emote_ids: HashSet::new(),
            emote_stamp: 0,
            chat_preview_visible: false,
            badge_images: HashMap::new(),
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
            chat_pump,
            ticker,
        };
        state.apply_counter();
        state.apply_chat();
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

    /// Aplica el canal vigente al hilo dueño del chat (única conexión,
    /// compartida con Pets en la fase 3).
    pub fn apply_chat(&self) {
        self.chat_service.apply(self.settings.channel.clone());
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
        // El chat cambia de canal igual que la vista en vivo de la web:
        // se vacía y el hilo dueño reconecta al nuevo `#canal`.
        self.chat_lines.clear();
        self.chat_status = ChatStatus::Connecting;
        self.apply_chat();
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
        if let Some(color) = validated_hex(text)
            && color != self.settings.countdown.text_color
        {
            self.settings.countdown.text_color = color;
            self.persist();
        }
    }

    pub fn set_countdown_bg_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.countdown.bg_color
        {
            self.settings.countdown.bg_color = color;
            self.persist();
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
        if let Some(color) = validated_hex(text)
            && color != self.settings.counter.text_color
        {
            self.settings.counter.text_color = color;
            self.persist();
        }
    }

    pub fn set_counter_outline_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.counter.outline_color
        {
            self.settings.counter.outline_color = color;
            self.persist();
        }
    }

    pub fn set_counter_bg_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.counter.bg_color
        {
            self.settings.counter.bg_color = color;
            self.persist();
        }
    }

    pub fn set_counter_icon_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.counter.icon_color
        {
            self.settings.counter.icon_color = color;
            self.persist();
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

    // ── Chat ──────────────────────────────────────────────────────────────

    /// Recorta al máximo vigente (con el tope del modo lite de la web).
    fn trim_chat(&mut self) {
        let max = effective_max_messages(&self.settings.chat);
        if self.chat_lines.len() > max {
            let excess = self.chat_lines.len() - max;
            self.chat_lines.drain(..excess);
        }
    }

    /// Añade un aviso de sistema si está permitido (los de error se ven
    /// siempre; los informativos obedecen `show_system_messages`, como en
    /// el overlay de la web).
    fn push_system(&mut self, text: String, error: bool) -> bool {
        if !error && !self.settings.chat.show_system_messages {
            return false;
        }
        self.chat_lines.push(ChatLine::System {
            received_ms: now_ms(),
            text,
            error,
        });
        self.trim_chat();
        true
    }

    /// La vista previa del chat está abierta en ajustes (o no): lo marca
    /// el grupo Chat al abrirse/cerrarse, para animar también ahí.
    pub fn set_chat_preview_visible(&mut self, visible: bool) {
        self.chat_preview_visible = visible;
    }

    /// Hay emotes animados visibles ahora (en la overlay o en la preview):
    /// el ticker repinta a cadencia de frame. Sin ventana ni preview a la
    /// vista no se repinta nada (presupuesto de CPU en reposo).
    pub fn chat_animating(&self) -> bool {
        if self.chat_window.is_none() && !self.chat_preview_visible {
            return false;
        }
        self.chat_lines.iter().any(|line| match line {
            ChatLine::Message(msg) => msg
                .emote_ids
                .iter()
                .any(|id| self.animated_emote_ids.contains(id)),
            ChatLine::System { .. } => false,
        })
    }

    /// Ms hasta el próximo cambio de frame entre los emotes animados
    /// visibles; `None` si no hay ninguno a la vista.
    pub fn next_emote_change_ms(&self, now: i64) -> Option<i64> {
        if !self.chat_animating() {
            return None;
        }
        let mut best: Option<i64> = None;
        for line in &self.chat_lines {
            if let ChatLine::Message(msg) = line {
                for id in &msg.emote_ids {
                    if let Some(anim) = self.emote_images.get(id) {
                        if let Some(ms) = anim.next_change_in(now - msg.received_ms) {
                            best = Some(best.map_or(ms, |current| current.min(ms)));
                        }
                    }
                }
            }
        }
        best
    }

    /// Sello de los frames visibles ahora: cambia solo cuando algún emote
    /// animado cambia de frame (el ticker compara contra el último
    /// notificado y no repinta en vano).
    pub fn emote_frame_stamp(&self, now: i64) -> u64 {
        let mut stamp: u64 = 0;
        for line in &self.chat_lines {
            if let ChatLine::Message(msg) = line {
                for id in &msg.emote_ids {
                    if let Some(anim) = self.emote_images.get(id) {
                        let frame = frame_index_at(&anim.delays_ms, now - msg.received_ms);
                        stamp = stamp
                            .wrapping_mul(1_099_511_628_211)
                            .wrapping_add(msg.id.wrapping_mul(131).wrapping_add(frame as u64));
                    }
                }
            }
        }
        stamp
    }

    /// Vence las líneas con `message_timeout` (0 = fijas, como en la web).
    /// Lo llama el ticker; `true` si algo salió de la lista.
    pub fn expire_chat(&mut self, now: i64) -> bool {
        let timeout = self.settings.chat.message_timeout;
        if timeout == 0 {
            return false;
        }
        let cutoff = now.saturating_sub(i64::from(timeout) * 1000);
        let before = self.chat_lines.len();
        self.chat_lines.retain(|line| match line {
            ChatLine::Message(msg) => msg.received_ms > cutoff,
            ChatLine::System { received_ms, .. } => *received_ms > cutoff,
        });
        self.chat_lines.len() != before
    }

    fn on_chat_event(&mut self, event: ChatEvent) -> bool {
        match event {
            ChatEvent::Message(msg) => {
                self.chat_lines.push(ChatLine::Message(Box::new(msg)));
                self.trim_chat();
                true
            }
            ChatEvent::System { text, error } => self.push_system(text, error),
            ChatEvent::Ban { username, duration } => {
                let target = username.to_lowercase();
                let before = self.chat_lines.len();
                self.chat_lines.retain(|line| match line {
                    ChatLine::Message(msg) => msg.username.to_lowercase() != target,
                    ChatLine::System { .. } => true,
                });
                let removed = self.chat_lines.len() != before;
                let notice = match duration {
                    Some(secs) if secs > 0 => {
                        format!("{username} suspendido {secs} segundos. Mensajes eliminados.")
                    }
                    _ => format!("{username} baneado. Mensajes eliminados."),
                };
                let noticed = self.push_system(notice, false);
                removed || noticed
            }
            ChatEvent::ClearAll => {
                let removed = !self.chat_lines.is_empty();
                self.chat_lines.clear();
                let noticed = self.push_system("Chat limpiado por un moderador".to_string(), false);
                removed || noticed
            }
            ChatEvent::ClearMsg { id } => {
                let before = self.chat_lines.len();
                self.chat_lines.retain(|line| match line {
                    ChatLine::Message(msg) => msg.msg_id.as_deref() != Some(id.as_str()),
                    ChatLine::System { .. } => true,
                });
                self.chat_lines.len() != before
            }
            ChatEvent::EmoteImage { id, bytes } => {
                if self.emote_images.contains_key(&id) {
                    return false;
                }
                match decode_emote(bytes) {
                    Some(anim) => {
                        if anim.is_animated() {
                            self.animated_emote_ids.insert(id.clone());
                        }
                        self.emote_images.insert(id, anim);
                        true
                    }
                    None => false,
                }
            }
            ChatEvent::BadgeImage { key, bytes } => {
                if self.badge_images.contains_key(&key) {
                    return false;
                }
                match decode_image(bytes) {
                    Some(image) => {
                        self.badge_images.insert(key, image);
                        true
                    }
                    None => false,
                }
            }
            ChatEvent::Status(status) => {
                let changed = self.chat_status != status;
                self.chat_status = status;
                changed
            }
        }
    }

    // ── Ajustes del chat ──────────────────────────────────────────────────

    pub fn set_chat_font_size(&mut self, font_size: u32) {
        let font_size = font_size.clamp(12, 32);
        if font_size == self.settings.chat.font_size {
            return;
        }
        self.settings.chat.font_size = font_size;
        self.persist();
    }

    pub fn set_chat_width(&mut self, width: u32) {
        let width = width.clamp(280, 800);
        if width == self.settings.chat.width {
            return;
        }
        self.settings.chat.width = width;
        self.persist();
    }

    pub fn set_chat_border_radius(&mut self, radius: u32) {
        let radius = radius.min(24);
        if radius == self.settings.chat.border_radius {
            return;
        }
        self.settings.chat.border_radius = radius;
        self.persist();
    }

    pub fn set_chat_max_messages(&mut self, max_messages: u32) {
        let max_messages = max_messages.clamp(10, 200);
        if max_messages == self.settings.chat.max_messages {
            return;
        }
        self.settings.chat.max_messages = max_messages;
        self.persist();
        self.trim_chat();
    }

    pub fn set_chat_message_timeout(&mut self, timeout: u32) {
        let timeout = timeout.min(300);
        if timeout == self.settings.chat.message_timeout {
            return;
        }
        self.settings.chat.message_timeout = timeout;
        self.persist();
    }

    pub fn set_chat_emote_scale(&mut self, scale: f32) {
        let scale = if scale.is_finite() {
            scale.clamp(0.75, 2.0)
        } else {
            0.85
        };
        if (scale - self.settings.chat.emote_scale).abs() < f32::EPSILON {
            return;
        }
        self.settings.chat.emote_scale = scale;
        self.persist();
    }

    pub fn set_chat_animation_duration(&mut self, duration: f32) {
        let duration = if duration.is_finite() {
            duration.clamp(0.1, 2.0)
        } else {
            0.35
        };
        if (duration - self.settings.chat.animation_duration).abs() < f32::EPSILON {
            return;
        }
        self.settings.chat.animation_duration = duration;
        self.persist();
    }

    pub fn set_chat_bg_opacity(&mut self, opacity: f32) {
        let opacity = factor(opacity, 0.65);
        if (opacity - self.settings.chat.bg_opacity).abs() < f32::EPSILON {
            return;
        }
        self.settings.chat.bg_opacity = opacity;
        self.persist();
    }

    pub fn set_chat_text_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.chat.text_color
        {
            self.settings.chat.text_color = color;
            self.persist();
        }
    }

    pub fn set_chat_bg_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.chat.bg_color
        {
            self.settings.chat.bg_color = color;
            self.persist();
        }
    }

    pub fn set_chat_custom_username_color(&mut self, text: &str) {
        if let Some(color) = validated_hex(text)
            && color != self.settings.chat.custom_username_color
        {
            self.settings.chat.custom_username_color = color;
            self.persist();
        }
    }

    pub fn set_chat_theme(&mut self, theme: &str) {
        if theme == self.settings.chat.theme {
            return;
        }
        self.settings.chat.theme = theme.to_string();
        self.persist();
    }

    pub fn set_chat_font_family(&mut self, font_family: &str) {
        if font_family == self.settings.chat.font_family {
            return;
        }
        self.settings.chat.font_family = font_family.to_string();
        self.persist();
    }

    pub fn set_chat_username_color_mode(&mut self, mode: &str) {
        if mode == self.settings.chat.username_color_mode {
            return;
        }
        self.settings.chat.username_color_mode = mode.to_string();
        self.persist();
    }

    pub fn set_chat_timestamp_position(&mut self, position: &str) {
        if position == self.settings.chat.timestamp_position {
            return;
        }
        self.settings.chat.timestamp_position = position.to_string();
        self.persist();
    }

    /// Animación de entrada: se guarda por paridad con la web; GPUI todavía
    /// no la replica (ver el README).
    pub fn set_chat_animation(&mut self, animation: &str) {
        if animation == self.settings.chat.animation {
            return;
        }
        self.settings.chat.animation = animation.to_string();
        self.persist();
    }

    pub fn set_chat_show_background(&mut self, show: bool) {
        if show == self.settings.chat.show_background {
            return;
        }
        self.settings.chat.show_background = show;
        self.persist();
    }

    pub fn set_chat_show_border(&mut self, show: bool) {
        if show == self.settings.chat.show_border {
            return;
        }
        self.settings.chat.show_border = show;
        self.persist();
    }

    pub fn set_chat_show_badges(&mut self, show: bool) {
        if show == self.settings.chat.show_badges {
            return;
        }
        self.settings.chat.show_badges = show;
        self.persist();
    }

    pub fn set_chat_show_emotes(&mut self, show: bool) {
        if show == self.settings.chat.show_emotes {
            return;
        }
        self.settings.chat.show_emotes = show;
        self.persist();
    }

    pub fn set_chat_show_timestamps(&mut self, show: bool) {
        if show == self.settings.chat.show_timestamps {
            return;
        }
        self.settings.chat.show_timestamps = show;
        self.persist();
    }

    pub fn set_chat_show_system_messages(&mut self, show: bool) {
        if show == self.settings.chat.show_system_messages {
            return;
        }
        self.settings.chat.show_system_messages = show;
        self.persist();
    }

    pub fn set_chat_compact(&mut self, compact: bool) {
        if compact == self.settings.chat.compact {
            return;
        }
        self.settings.chat.compact = compact;
        self.persist();
    }

    /// Sombra de texto de la web: sin equivalente en GPUI (se guarda igual).
    pub fn set_chat_stroke(&mut self, stroke: bool) {
        if stroke == self.settings.chat.stroke {
            return;
        }
        self.settings.chat.stroke = stroke;
        self.persist();
    }

    /// Modo lite para OBS, como en la web: sin animación, sin sombra,
    /// compacto y máximo de 16 mensajes.
    pub fn set_chat_lite(&mut self, lite: bool) {
        if lite == self.settings.chat.lite {
            return;
        }
        self.settings.chat.lite = lite;
        if lite {
            self.settings.chat.animation = "none".to_string();
            self.settings.chat.compact = true;
            self.settings.chat.stroke = false;
            self.settings.chat.max_messages = self.settings.chat.max_messages.clamp(10, 16);
        }
        self.persist();
        self.trim_chat();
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

/// Drena eventos del chat con la misma lógica por lotes que el Counter:
/// tras el primer `recv`, vacía con `try_recv` y notifica una sola vez.
async fn drain_chat(events: Receiver<ChatEvent>, this: WeakEntity<AppState>, cx: &mut AsyncApp) {
    while let Ok(first) = events.recv().await {
        let alive = this
            .update(cx, |state, cx| {
                let mut changed = state.on_chat_event(first);
                while let Ok(event) = events.try_recv() {
                    changed |= state.on_chat_event(event);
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
