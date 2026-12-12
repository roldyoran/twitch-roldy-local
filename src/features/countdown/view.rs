//! Ventana overlay de la cuenta atrás y su caja compartida.
//!
//! `box_view` es lo que se ve en OBS y también la vista previa de la
//! ventana de ajustes: una sola definición, cero divergencia.

use gpui_kit::*;

use crate::app::AppState;
use crate::features::countdown::format_clock;
use crate::features::settings::{CountdownSettings, font_system_name, parse_hex_color};

/// Vista de la ventana overlay (transparente, título «Roldy · Cuenta atrás»).
pub struct CountdownOverlayView {
    state: Entity<AppState>,
    #[allow(dead_code)]
    observed: Subscription,
}

impl CountdownOverlayView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, observed }
    }
}

/// Convierte un `#RRGGBB` del esquema a color de GPUI con respaldo.
pub(crate) fn rgba_of(hex: &str, fallback: u32) -> Rgba {
    match parse_hex_color(hex) {
        Some((r, g, b)) => rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)),
        None => rgb(fallback),
    }
}

/// La pastilla de la cuenta atrás. `finished` muestra el texto final;
/// si no hay temporizador en marcha se dibujan las `display_secs` pedidas
/// (los minutos completos en la vista previa).
pub fn box_view(cfg: &CountdownSettings, display_secs: u64, finished: bool) -> Div {
    let text_color = rgba_of(&cfg.text_color, 0xffffff);
    let font = font_system_name(&cfg.font_family);

    let mut clock = div()
        .font_family(font)
        .font_weight(FontWeight::BOLD)
        .text_color(text_color)
        .text_size(px(cfg.font_size as f32))
        .child(if finished {
            cfg.end_text.clone()
        } else {
            format_clock(display_secs)
        });

    if cfg.show_label && !finished {
        clock = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(2.))
            .child(
                div()
                    .font_family(font)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(text_color)
                    .text_size(px((cfg.font_size as f32 * 0.28).max(12.)))
                    .child(cfg.label.clone()),
            )
            .child(clock);
    }

    let mut pill = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .rounded(px(cfg.border_radius as f32))
        .px(px(28.))
        .py(px(16.))
        .child(clock);

    if cfg.show_background {
        pill = pill.bg(rgba_of(&cfg.bg_color, 0x000000).alpha(cfg.bg_opacity));
    }
    if cfg.show_border {
        pill = pill.border_1().border_color(text_color);
    }
    pill
}

impl Render for CountdownOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let cfg = &state.settings.countdown;
        let finished = state.countdown_finished;
        let display_secs = state.countdown_display_secs();

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(box_view(cfg, display_secs, finished))
    }
}
