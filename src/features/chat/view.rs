//! Ventana overlay del chat y su caja compartida con la vista previa.
//!
//! Puerto de `messageToHTML`/`systemNoticeHTML` de la web a segmentos:
//! badges como imágenes, nombre coloreado según el modo y texto troceado
//! en palabras y emotes (con `flex_wrap`). Lo que GPUI no tiene —
//! animación de entrada, sombra de texto (`stroke`), desenfoque de fondo y
//! máscara de desvanecido superior — se guarda en el esquema pero no se
//! dibuja; está documentado en el README, como el contorno del Counter.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::*;

use crate::app::{AppState, now_ms};
use crate::features::chat::{AnimatedEmote, ChatLine, ChatMessage, Segment, resolve_name_color};
use crate::features::countdown::view::rgba_of;
use crate::features::settings::{ChatSettings, font_system_name};

/// Vista de la ventana overlay (transparente, título «Roldy · Chat»).
pub struct ChatOverlayView {
    state: Entity<AppState>,
    #[allow(dead_code)]
    observed: Subscription,
}

impl ChatOverlayView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, observed }
    }
}

/// Fondo de la tarjeta según el tema de la web. `None` = sin fondo (tema
/// transparente o `show_background` apagado).
fn message_bg(cfg: &ChatSettings) -> Option<Rgba> {
    if !cfg.show_background || cfg.theme == "transparent" {
        return None;
    }
    let color = match cfg.theme.as_str() {
        "light" => rgb(0xffffff),
        "purple" => rgb(0x4c1d95),
        _ => rgba_of(&cfg.bg_color, 0x0a0a0a),
    };
    Some(color.alpha(cfg.bg_opacity))
}

fn text_color_of(cfg: &ChatSettings) -> Rgba {
    if cfg.theme == "light" {
        rgb(0x111827)
    } else {
        rgba_of(&cfg.text_color, 0xffffff)
    }
}

fn word_div(text: impl Into<SharedString>, font: &'static str, size: f32, color: Rgba) -> Div {
    div()
        .font_family(font)
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .text_size(px(size))
        .child(text.into())
}

/// Fila del cuerpo: palabras y emotes con salto entre palabras (como el
/// HTML de la web, donde el texto fluye y el emote va en línea).
#[allow(clippy::too_many_arguments)]
fn body_row(
    cfg: &ChatSettings,
    msg: &ChatMessage,
    font: &'static str,
    color: Rgba,
    emotes: &HashMap<String, AnimatedEmote>,
    now: i64,
) -> Div {
    let font_size = cfg.font_size.max(1) as f32;
    let mut row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(4.))
        .min_w_0();

    if msg.is_action {
        row = row.child(word_div("*", font, font_size, color));
    }
    // Segmentos precomputados al recibir el mensaje: acá no se re-parsea
    // nada (con emotes animados visibles se repinta seguido).
    if cfg.show_emotes {
        for segment in &msg.segments {
            match segment {
                Segment::Text(text) => {
                    for word in text.split_whitespace() {
                        row = row.child(word_div(word, font, font_size, color));
                    }
                }
                Segment::Emote { id, alt } => {
                    // Frame por reloj propio (ver `AnimatedEmote`): la
                    // animación interna de GPUI no corre sin foco del SO.
                    if let Some(image) = emotes
                        .get(id)
                        .and_then(|anim| anim.frame_at(now - msg.received_ms))
                    {
                        let height = font_size * 1.8 * cfg.emote_scale;
                        row = row.child(
                            img(image.clone())
                                .h(px(height.max(1.)))
                                .flex_shrink_0()
                                .object_fit(ObjectFit::Contain),
                        );
                    } else {
                        row = row.child(word_div(alt.as_str(), font, font_size, color));
                    }
                }
            }
        }
    } else {
        for word in msg.text.split_whitespace() {
            row = row.child(word_div(word, font, font_size, color));
        }
    }
    row
}

fn time_div(cfg: &ChatSettings, msg: &ChatMessage, font: &'static str) -> Div {
    div()
        .font_family(font)
        .font_weight(FontWeight::NORMAL)
        .text_color(text_color_of(cfg).opacity(0.6))
        .text_size(px((cfg.font_size.max(1) as f32 * 0.75).max(1.)))
        .flex_shrink_0()
        .child(msg.timestamp.clone())
}

#[allow(clippy::too_many_arguments)]
fn message_view(
    cfg: &ChatSettings,
    msg: &ChatMessage,
    font: &'static str,
    emotes: &HashMap<String, AnimatedEmote>,
    badges: &HashMap<String, Arc<gpui_kit::Image>>,
    now: i64,
) -> Div {
    let font_size = cfg.font_size.max(1) as f32;
    let text_color = text_color_of(cfg);
    let user_color = rgba_of(
        &resolve_name_color(
            &cfg.username_color_mode,
            &msg.color,
            &msg.username,
            &cfg.custom_username_color,
        ),
        0x38b6ff,
    );

    // Izquierda de la fila de usuario: badges + nombre (+ hora inline).
    let mut user_left = div()
        .flex()
        .flex_row()
        .items_center()
        .flex_wrap()
        .gap(px(5.))
        .min_w_0();
    if cfg.show_badges {
        for badge in &msg.badges {
            if let Some(image) = badges.get(&badge.key()) {
                user_left = user_left.child(
                    img(image.clone())
                        .h(px(font_size * 1.15))
                        .flex_shrink_0()
                        .object_fit(ObjectFit::Contain),
                );
            }
        }
    }
    user_left = user_left.child(
        div()
            .font_family(font)
            .font_weight(FontWeight::BOLD)
            .text_color(user_color)
            .text_size(px(font_size * 1.05))
            .child(msg.display_name.clone()),
    );
    let show_time = cfg.show_timestamps;
    if show_time && cfg.timestamp_position == "inline" {
        user_left = user_left.child(time_div(cfg, msg, font));
    }

    let user_row = if show_time && cfg.timestamp_position == "right" {
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(user_left)
            .child(time_div(cfg, msg, font))
    } else {
        user_left
    };

    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .min_w_0()
        .child(user_row)
        .child(body_row(cfg, msg, font, text_color, emotes, now));
    if show_time && cfg.timestamp_position == "below" {
        column = column.child(time_div(cfg, msg, font));
    }

    let (py, px_) = if cfg.compact { (6., 10.) } else { (10., 14.) };
    let mut card = div()
        .flex()
        .flex_col()
        .rounded(px(cfg.border_radius as f32))
        .py(px(py))
        .px(px(px_))
        .child(column);
    if let Some(bg) = message_bg(cfg) {
        card = card.bg(bg);
        if cfg.show_border {
            card = card.border_1().border_color(rgb(0xffffff).alpha(0.12));
        }
    }
    card
}

fn system_view(cfg: &ChatSettings, text: &str, error: bool, font: &'static str) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .px(px(8.))
        .child(
            div()
                .font_family(font)
                .text_color(if error { rgb(0xff6b6b) } else { rgb(0xdddddd) })
                .text_size(px((cfg.font_size.max(1) as f32 * 0.85).max(1.)))
                .child(text.to_string()),
        )
}

/// La caja del chat: lo que se ve en OBS y en la vista previa de ajustes.
/// Las líneas llegan en orden (la más antigua arriba, como el overlay de
/// la web con `column-reverse`); el recorte a `max_messages` lo hace el
/// estado, no la vista.
pub fn box_view(
    cfg: &ChatSettings,
    lines: &[ChatLine],
    emotes: &HashMap<String, AnimatedEmote>,
    badges: &HashMap<String, Arc<gpui_kit::Image>>,
    now: i64,
) -> Div {
    let font = font_system_name(&cfg.font_family);
    let gap = if cfg.lite { 6. } else { 10. };

    let mut column = div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .w(px(cfg.width.max(1) as f32))
        .px(px(12.))
        .py(px(12.));
    for line in lines {
        column = match line {
            ChatLine::Message(msg) => {
                column.child(message_view(cfg, msg, font, emotes, badges, now))
            }
            ChatLine::System { text, error, .. } => {
                column.child(system_view(cfg, text, *error, font))
            }
        };
    }
    column
}

impl Render for ChatOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .items_start()
            .overflow_hidden()
            .child(box_view(
                &state.settings.chat,
                &state.chat_lines,
                &state.emote_images,
                &state.badge_images,
                now_ms(),
            ))
    }
}
