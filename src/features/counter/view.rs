//! Ventana overlay del contador de espectadores y su pastilla compartida.
//!
//! `box_view` es lo que se ve en OBS y también la vista previa de la
//! ventana de ajustes. El número llega del hilo dueño (decapi.me); hasta
//! la primera respuesta se dibuja `—`.

use gpui_kit::*;

use crate::app::AppState;
use crate::features::settings::{CounterSettings, font_system_name};
use crate::shared::ui;

/// Vista de la ventana overlay (transparente, título «Roldy · Counter»).
pub struct CounterOverlayView {
    state: Entity<AppState>,
    #[allow(dead_code)]
    observed: Subscription,
}

impl CounterOverlayView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        Self { state, observed }
    }
}

/// La pastilla del contador. Sin `viewers` todavía se ve el guion largo.
pub fn box_view(cfg: &CounterSettings, viewers: Option<u64>) -> Div {
    let text_color = crate::features::countdown::view::rgba_of(&cfg.text_color, 0x000000);

    let mut row = div().flex().flex_row().items_center().gap(px(10.)).child(
        div()
            .font_family(font_system_name(&cfg.font_family))
            .font_weight(FontWeight::BOLD)
            .text_color(text_color)
            .text_size(px(cfg.font_size.max(1) as f32))
            .child(viewers.map_or_else(|| "—".to_string(), |n| n.to_string())),
    );

    if cfg.show_icon {
        let icon_color = crate::features::countdown::view::rgba_of(&cfg.icon_color, 0x9c27b0);
        row = row.child(ui::settings_icon(
            "icons/users.svg",
            cfg.icon_size.max(1) as f32,
            icon_color,
        ));
    }

    let mut pill = div()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(cfg.border_radius as f32))
        .px(px(22.))
        .py(px(12.))
        .child(row);

    if cfg.show_background {
        pill = pill.bg(
            crate::features::countdown::view::rgba_of(&cfg.bg_color, 0x000000)
                .alpha(cfg.bg_opacity),
        );
    }
    if cfg.show_border {
        let outline = crate::features::countdown::view::rgba_of(&cfg.outline_color, 0xffffff);
        pill = pill.border_1().border_color(outline);
    }
    pill
}

impl Render for CounterOverlayView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(box_view(&state.settings.counter, state.viewers))
    }
}
