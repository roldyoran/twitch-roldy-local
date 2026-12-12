//! Ventana de ajustes: panel de grupos a la izquierda y vista previa a la
//! derecha. Lo que se ve en la previa es lo que sale en OBS, porque ambas
//! comparten `box_view` con las ventanas overlay.
//!
//! Sin botón «Guardar»: cada control confirma su cambio, lo persiste y
//! avisa al resto de la aplicación (mismo criterio que pngtuber-lite).
//! Todos los controles son piezas de `shared::ui`; los campos de texto y
//! hexadecimales usan el `Input` base de GPUI Kit.

use gpui_kit::base::input::{Input, InputEditorStyle, InputEvent, InputState};
use gpui_kit::*;

use crate::app::{AppState, now_ms};
use crate::features::chat::box_view as chat_box;
use crate::features::chat::{
    ANIMATION_CHOICES, ChatStatus, FONT_CHOICES, choice_label, cycle_choice, mock_messages,
};
use crate::features::countdown::box_view as countdown_box;
use crate::features::counter::box_view as counter_box;
use crate::features::settings::{
    Settings, hex_string, is_valid_channel, normalize_channel, parse_hex_color,
};
use crate::shared::ui;
use crate::window;

/// Índices de los cinco grupos del panel.
const GROUP_COUNTER: usize = 0;
const GROUP_COUNTDOWN: usize = 1;
const GROUP_CHAT: usize = 2;
const GROUP_PETS: usize = 3;
const GROUP_APP: usize = 4;

/// Campo de texto con el estilo del panel Zinc (texto claro sobre pozo).
fn text_input(
    window: &mut Window,
    cx: &mut App,
    initial: String,
    placeholder: &'static str,
) -> Entity<InputState> {
    cx.new(|cx| {
        let mut state = InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(initial);
        state.set_editor_style(InputEditorStyle {
            foreground: Hsla::from(ui::settings_text()),
            background: Hsla::from(ui::settings_well()),
            border: Hsla::from(ui::settings_card_border()),
            caret: Hsla::from(ui::settings_text()),
            ..Default::default()
        });
        state
    })
}

pub struct SettingsView {
    state: Entity<AppState>,
    menu_scroll: ScrollHandle,
    /// Counter, Cuenta atrás, Chat, Pets, Aplicación. Estado de UI: no se
    /// persiste.
    groups: [bool; 5],
    show_help: bool,
    channel_input: Entity<InputState>,
    cd_label_input: Entity<InputState>,
    cd_end_input: Entity<InputState>,
    cd_text_input: Entity<InputState>,
    cd_bg_input: Entity<InputState>,
    ct_text_input: Entity<InputState>,
    ct_outline_input: Entity<InputState>,
    ct_bg_input: Entity<InputState>,
    ct_icon_input: Entity<InputState>,
    ch_text_input: Entity<InputState>,
    ch_bg_input: Entity<InputState>,
    ch_custom_user_input: Entity<InputState>,
    /// Confirmación o error del botón «Guardar canal» (estado de UI).
    channel_feedback: Option<String>,
    channel_feedback_error: bool,
    #[allow(dead_code)]
    observed: Subscription,
    #[allow(dead_code)]
    subs: Vec<Subscription>,
}

impl SettingsView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observed = cx.observe(&state, |_, _, cx| cx.notify());
        let settings = state.read(cx).settings.clone();

        let channel_input = text_input(window, cx, settings.channel.clone(), "roldyoran");
        let cd_label_input =
            text_input(window, cx, settings.countdown.label.clone(), "Empezamos en");
        let cd_end_input = text_input(window, cx, settings.countdown.end_text.clone(), "Hola!");
        let cd_text_input =
            text_input(window, cx, settings.countdown.text_color.clone(), "#RRGGBB");
        let cd_bg_input = text_input(window, cx, settings.countdown.bg_color.clone(), "#RRGGBB");
        let ct_text_input = text_input(window, cx, settings.counter.text_color.clone(), "#RRGGBB");
        let ct_outline_input = text_input(
            window,
            cx,
            settings.counter.outline_color.clone(),
            "#RRGGBB",
        );
        let ct_bg_input = text_input(window, cx, settings.counter.bg_color.clone(), "#RRGGBB");
        let ct_icon_input = text_input(window, cx, settings.counter.icon_color.clone(), "#RRGGBB");
        let ch_text_input = text_input(window, cx, settings.chat.text_color.clone(), "#RRGGBB");
        let ch_bg_input = text_input(window, cx, settings.chat.bg_color.clone(), "#RRGGBB");
        let ch_custom_user_input = text_input(
            window,
            cx,
            settings.chat.custom_username_color.clone(),
            "#RRGGBB",
        );

        // Cada campo aplica al escribir cuando el valor ya es válido (el
        // canal y los colores hexadecimales solo entran si parsean).
        let mut subs: Vec<Subscription> = Vec::new();
        subs.push(
            cx.subscribe(&channel_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.channel_feedback = None;
                    let text = this.channel_input.read(cx).value().to_string();
                    if is_valid_channel(&text) {
                        this.update_state(cx, move |state| state.set_channel(&text));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&cd_label_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.cd_label_input.read(cx).value().to_string();
                    this.update_state(cx, move |state| state.set_countdown_label(text));
                }
            }),
        );
        subs.push(
            cx.subscribe(&cd_end_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.cd_end_input.read(cx).value().to_string();
                    this.update_state(cx, move |state| state.set_countdown_end_text(text));
                }
            }),
        );
        subs.push(
            cx.subscribe(&cd_text_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.cd_text_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_countdown_text_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&cd_bg_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.cd_bg_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_countdown_bg_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ct_text_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ct_text_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_counter_text_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ct_outline_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ct_outline_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_counter_outline_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ct_bg_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ct_bg_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_counter_bg_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ct_icon_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ct_icon_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_counter_icon_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ch_text_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ch_text_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_chat_text_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ch_bg_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ch_bg_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| state.set_chat_bg_color(&color));
                    }
                }
            }),
        );
        subs.push(
            cx.subscribe(&ch_custom_user_input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let text = this.ch_custom_user_input.read(cx).value().to_string();
                    if let Some(rgb) = parse_hex_color(&text) {
                        let color = hex_string(rgb);
                        this.update_state(cx, move |state| {
                            state.set_chat_custom_username_color(&color)
                        });
                    }
                }
            }),
        );

        Self {
            state,
            menu_scroll: ScrollHandle::new(),
            groups: [true, true, false, false, false],
            show_help: false,
            channel_input,
            cd_label_input,
            cd_end_input,
            cd_text_input,
            cd_bg_input,
            ct_text_input,
            ct_outline_input,
            ct_bg_input,
            ct_icon_input,
            ch_text_input,
            ch_bg_input,
            ch_custom_user_input,
            channel_feedback: None,
            channel_feedback_error: false,
            observed,
            subs,
        }
    }

    fn toggle_group(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(open) = self.groups.get_mut(index) {
            *open = !*open;
            let open_now = *open;
            if index == GROUP_CHAT {
                // La preview del chat anima emotes con el ticker: avisar
                // al estado para que repinte a cadencia de frame.
                self.update_state(cx, move |state| state.set_chat_preview_visible(open_now));
            }
            cx.notify();
        }
    }

    fn update_state(&self, cx: &mut Context<Self>, update: impl FnOnce(&mut AppState)) {
        self.state.update(cx, |state, cx| {
            update(state);
            cx.notify();
        });
    }

    fn toggle_countdown_window(&self, cx: &mut Context<Self>) {
        let open = self.state.read(cx).countdown_window.is_some();
        if open {
            window::close_countdown(&self.state, cx);
        } else {
            let _ = window::open_countdown(self.state.clone(), cx);
        }
        self.update_state(cx, |_| {});
    }

    fn toggle_counter_window(&self, cx: &mut Context<Self>) {
        let open = self.state.read(cx).counter_window.is_some();
        if open {
            window::close_counter(&self.state, cx);
        } else {
            let _ = window::open_counter(self.state.clone(), cx);
        }
        self.update_state(cx, |_| {});
    }

    fn restart_countdown(&self, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.start_countdown());
    }

    fn refresh_counter(&self, cx: &mut Context<Self>) {
        self.update_state(cx, |state| state.apply_counter());
    }

    /// Botón «Guardar canal»: normaliza lo escrito (acepta `#`/`@` delante,
    /// pasa a minúsculas), lo persiste y avisa. Si no es válido, el aviso
    /// dice tu canal no se guardó. (Al escribir, un canal ya válido se
    /// sigue aplicando solo, como hasta ahora.)
    fn save_channel(&mut self, cx: &mut Context<Self>) {
        let text = self.channel_input.read(cx).value().to_string();
        match normalize_channel(&text) {
            Some(channel) => {
                let saved = channel.clone();
                self.update_state(cx, move |state| state.set_channel(&channel));
                self.channel_feedback = Some(format!("Canal guardado: #{saved}"));
                self.channel_feedback_error = false;
            }
            None => {
                self.channel_feedback = Some(
                    "Canal no válido: usa de 1 a 25 letras, números o guion bajo.".to_string(),
                );
                self.channel_feedback_error = true;
            }
        }
        cx.notify();
    }

    /// Cuenta de Twitch, siempre visible arriba a la derecha: es la única
    /// fuente del canal (el mismo `channel_input` de siempre, movido acá
    /// desde el grupo Counter). `settings.channel` alimenta el polling del
    /// Counter y la conexión WebSocket del chat —y mañana Pets—, así que
    /// todo widget se conecta siempre a esta cuenta.
    fn channel_pill(&self, cx: &mut Context<Self>) -> Div {
        let mut pill = div()
            .absolute()
            .top(px(12.))
            .right(px(12.))
            .w(px(330.))
            .flex()
            .flex_col()
            .gap_1()
            .p(px(8.))
            .rounded(px(12.))
            .bg(ui::settings_panel())
            .border_1()
            .border_color(ui::settings_panel_border())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(ui::settings_icon(
                        "icons/users.svg",
                        14.,
                        ui::settings_muted(),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.channel_input)),
                    )
                    .child(
                        ui::settings_button(
                            "corner-save-channel",
                            Some("icons/check.svg"),
                            "Guardar canal",
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                this.save_channel(cx);
                            }),
                        ),
                    ),
            );
        if let Some(feedback) = &self.channel_feedback {
            pill = pill.child(
                div()
                    .text_xs()
                    .text_color(if self.channel_feedback_error {
                        ui::danger()
                    } else {
                        ui::success()
                    })
                    .child(feedback.clone()),
            );
        }
        pill
    }

    fn toggle_chat_window(&self, cx: &mut Context<Self>) {
        let open = self.state.read(cx).chat_window.is_some();
        if open {
            window::close_chat(&self.state, cx);
        } else {
            let _ = window::open_chat(self.state.clone(), cx);
        }
        self.update_state(cx, |_| {});
    }

    // ── Vivo: panel izquierdo ────────────────────────────────────────────

    fn left_column(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(10.))
            .p(px(12.))
            .w(px(356.))
            .h_full()
            .child(self.left_menu(cx))
            .child(
                ui::settings_corner_button(
                    "corner-quit",
                    "icons/power.svg",
                    "Salir de la app",
                    ui::danger(),
                    false,
                )
                .flex_shrink_0()
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _: &MouseDownEvent, _, cx| {
                        cx.quit();
                    }),
                ),
            )
    }

    fn left_menu(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let settings = self.state.read(cx).settings.clone();
        let storage_error = self.state.read(cx).storage_error.clone();

        let mut body = div()
            .flex()
            .flex_col()
            .gap_2()
            .p(px(9.))
            .child(self.counter_group(&settings, cx))
            .child(self.countdown_group(&settings, cx))
            .child(self.chat_group(&settings, cx))
            .child(self.pets_group(&settings, cx))
            .child(self.app_group(cx));

        if let Some(message) = storage_error {
            body = body.child(div().text_xs().text_color(ui::danger()).child(message));
        }

        div()
            .id("left-menu")
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .rounded(px(18.))
            .bg(ui::settings_panel())
            .border_1()
            .border_color(ui::settings_panel_border())
            .overflow_hidden()
            .child(self.panel_header(cx))
            .child(
                div()
                    .id("left-menu-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.menu_scroll)
                    .child(body),
            )
    }

    fn panel_header(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px(px(10.))
            .py(px(9.))
            .border_b_1()
            .border_color(ui::settings_line())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(28.))
                    .h(px(28.))
                    .rounded(px(8.))
                    .bg(ui::settings_accent())
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(ui::settings_accent_ink())
                    .child("R"),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::settings_text())
                            .child("Twitch Roldy Local"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(ui::settings_faint())
                            .child("Overlays para OBS · Se guarda solo"),
                    ),
            )
            .child(
                ui::settings_icon_button("menu-help", "icons/help.svg").on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.show_help = !this.show_help;
                        cx.notify();
                    }),
                ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn group_header(
        &self,
        cx: &mut Context<Self>,
        index: usize,
        id: &'static str,
        icon: &'static str,
        title: &'static str,
        summary: String,
        dot: Option<Rgba>,
    ) -> Stateful<Div> {
        ui::settings_group_header(id, icon, title, summary, dot, self.groups[index]).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                this.toggle_group(index, cx);
            }),
        )
    }

    // ── Counter ──────────────────────────────────────────────────────────

    fn counter_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let (viewers, error, win_open) = {
            let state = self.state.read(cx);
            (
                state.viewers,
                state.counter_error.clone(),
                state.counter_window.is_some(),
            )
        };
        let (summary, dot) = match (viewers, &error) {
            (Some(n), _) => (
                format!("{n} espectadores · #{}", settings.channel),
                Some(ui::success()),
            ),
            (None, Some(_)) => ("Sin conexión con decapi.me".to_string(), Some(ui::danger())),
            (None, None) => ("Buscando espectadores…".to_string(), Some(ui::warning())),
        };

        let mut group = ui::settings_group().child(self.group_header(
            cx,
            GROUP_COUNTER,
            "group-counter",
            "icons/users.svg",
            "Counter",
            summary,
            dot,
        ));

        if self.groups[GROUP_COUNTER] {
            group = group.child(
                ui::settings_group_body()
                    .child(self.counter_body(settings, viewers, error, win_open, cx)),
            );
        }
        group
    }

    #[allow(clippy::too_many_arguments)]
    fn counter_body(
        &self,
        settings: &Settings,
        viewers: Option<u64>,
        error: Option<String>,
        win_open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ct = &settings.counter;
        let refresh = ct.refresh_sec;
        let lower_refresh = refresh.saturating_sub(5).max(10);
        let higher_refresh = (refresh + 5).min(120);
        let font = ct.font_size;
        let font_down = font.saturating_sub(2).max(16);
        let font_up = (font + 2).min(80);
        let icon = ct.icon_size;
        let icon_down = icon.saturating_sub(4).max(24);
        let icon_up = (icon + 4).min(96);
        let radius = ct.border_radius;
        let radius_down = radius.saturating_sub(2);
        let radius_up = (radius + 2).min(48);
        let opacity = ct.bg_opacity;
        let opacity_down = (opacity - 0.05).clamp(0.0, 1.0);
        let opacity_up = (opacity + 0.05).clamp(0.0, 1.0);

        let (status_text, status_color) = match (viewers, &error) {
            (Some(n), _) => (format!("{n} espectadores ahora"), ui::success()),
            (None, Some(message)) => (message.clone(), ui::danger()),
            (None, None) => ("Consultando…".to_string(), ui::warning()),
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::settings_hint(format!(
                "Cuenta actual: #{}. Se escribe y se guarda en el botón de arriba a la derecha, siempre visible: ese único canal es al que se conectan el Counter, el chat y (en la fase 3) las mascotas.",
                settings.channel
            )))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_shrink_0().w(px(5.)).h(px(5.)).rounded_full().bg(status_color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(status_color)
                            .child(status_text),
                    )
                    .child(
                        ui::settings_ghost_button("ct-refresh-now", Some("icons/refresh.svg"), "Actualizar")
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    this.refresh_counter(cx);
                                }),
                            ),
                    ),
            )
            .child(
                ui::settings_button(
                    "ct-window-toggle",
                    Some("icons/eye.svg"),
                    if win_open { "Cerrar ventana del Counter" } else { "Abrir ventana del Counter" },
                )
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.toggle_counter_window(cx);
                    }),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(ui::settings_sub_label("icons/clock.svg", "Refrescar cada"))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::settings_icon_button("ct-refresh-down", "icons/minus.svg").on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                        this.update_state(cx, move |state| {
                                            state.set_counter_refresh_sec(lower_refresh);
                                        });
                                    }),
                                ),
                            )
                            .child(ui::settings_value_badge(format!("{refresh} s")))
                            .child(
                                ui::settings_icon_button("ct-refresh-up", "icons/plus.svg").on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                        this.update_state(cx, move |state| {
                                            state.set_counter_refresh_sec(higher_refresh);
                                        });
                                    }),
                                ),
                            ),
                    ),
            )
            .child(Self::stepper_u32_block(
                "icons/photo.svg",
                "Tamaño del número",
                "ct-font-down",
                "ct-font-up",
                format!("{font} px"),
                font_down,
                font_up,
                cx,
                |state, value| state.set_counter_font_size(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/users.svg",
                "Tamaño del icono",
                "ct-icon-down",
                "ct-icon-up",
                format!("{icon} px"),
                icon_down,
                icon_up,
                cx,
                |state, value| state.set_counter_icon_size(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/diamond.svg",
                "Radio de la pastilla",
                "ct-radius-down",
                "ct-radius-up",
                format!("{radius} px"),
                radius_down,
                radius_up,
                cx,
                |state, value| state.set_counter_border_radius(value),
            ))
            .child(Self::stepper_factor_block(
                "icons/eye.svg",
                "Opacidad del fondo",
                "ct-opacity-down",
                "ct-opacity-up",
                format!("{}%", (opacity * 100.0).round() as u32),
                opacity_down,
                opacity_up,
                cx,
                |state, value| state.set_counter_bg_opacity(value),
            ))
            .child(Self::switch_row(
                "ct-show-icon",
                "icons/users.svg",
                "Icono de espectadores",
                ct.show_icon,
                cx,
                |state, next| state.set_counter_show_icon(next),
            ))
            .child(Self::switch_row(
                "ct-show-bg",
                "icons/photo.svg",
                "Fondo de la pastilla",
                ct.show_background,
                cx,
                |state, next| state.set_counter_show_background(next),
            ))
            .child(Self::switch_row(
                "ct-show-border",
                "icons/diamond.svg",
                "Borde de la pastilla",
                ct.show_border,
                cx,
                |state, next| state.set_counter_show_border(next),
            ))
            .child(Self::switch_row(
                "ct-show-outline",
                "icons/crosshair.svg",
                "Contorno del número",
                ct.show_outline,
                cx,
                |state, next| state.set_counter_show_outline(next),
            ))
            .child(ui::settings_hint(
                "El contorno de texto de la web no tiene equivalente en GPUI: el ajuste se guarda por paridad.",
            ))
            .child(Self::hex_row("icons/color-picker.svg", "Color del número", &self.ct_text_input))
            .child(Self::hex_row("icons/color-picker.svg", "Color del icono", &self.ct_icon_input))
            .child(Self::hex_row("icons/color-picker.svg", "Color del fondo", &self.ct_bg_input))
            .child(Self::hex_row("icons/color-picker.svg", "Color del contorno", &self.ct_outline_input))
    }

    // ── Cuenta atrás ─────────────────────────────────────────────────────

    fn countdown_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let (running, finished, win_open) = {
            let state = self.state.read(cx);
            (
                state.countdown_running(),
                state.countdown_finished,
                state.countdown_window.is_some(),
            )
        };
        let (summary, dot) = if running {
            (
                format!("{} min · en marcha", settings.countdown.minutes),
                Some(ui::success()),
            )
        } else if finished {
            ("Terminó".to_string(), Some(ui::success()))
        } else {
            (format!("{} min · lista", settings.countdown.minutes), None)
        };

        let mut group = ui::settings_group().child(self.group_header(
            cx,
            GROUP_COUNTDOWN,
            "group-countdown",
            "icons/hourglass.svg",
            "Cuenta atrás",
            summary,
            dot,
        ));

        if self.groups[GROUP_COUNTDOWN] {
            group = group.child(
                ui::settings_group_body()
                    .child(self.countdown_body(settings, running, win_open, cx)),
            );
        }
        group
    }

    fn countdown_body(
        &self,
        settings: &Settings,
        running: bool,
        win_open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let cd = &settings.countdown;
        let minutes = cd.minutes;
        let font = cd.font_size;
        let radius = cd.border_radius;
        let opacity = cd.bg_opacity;

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                ui::settings_button(
                    "cd-start",
                    Some("icons/refresh.svg"),
                    if running { "Reiniciar cuenta" } else { "Iniciar cuenta" },
                )
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.restart_countdown(cx);
                    }),
                ),
            )
            .child(
                ui::settings_ghost_button(
                    "cd-window-toggle",
                    Some("icons/eye.svg"),
                    if win_open { "Cerrar ventana de la cuenta" } else { "Abrir ventana de la cuenta" },
                )
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.toggle_countdown_window(cx);
                    }),
                ),
            )
            .child(ui::settings_hint(
                "Abrir la ventana overlay también pone la cuenta en marcha, igual que mostrar la fuente en OBS.",
            ))
            .child(Self::stepper_u32_block(
                "icons/clock.svg",
                "Duración",
                "cd-min-down",
                "cd-min-up",
                format!("{minutes} min"),
                minutes.saturating_sub(1).max(1),
                (minutes + 1).min(180),
                cx,
                |state, value| state.set_countdown_minutes(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/photo.svg",
                "Tamaño del reloj",
                "cd-font-down",
                "cd-font-up",
                format!("{font} px"),
                font.saturating_sub(4).max(12),
                (font + 4).min(200),
                cx,
                |state, value| state.set_countdown_font_size(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/diamond.svg",
                "Radio de la pastilla",
                "cd-radius-down",
                "cd-radius-up",
                format!("{radius} px"),
                radius.saturating_sub(2),
                (radius + 2).min(48),
                cx,
                |state, value| state.set_countdown_border_radius(value),
            ))
            .child(Self::stepper_factor_block(
                "icons/eye.svg",
                "Opacidad del fondo",
                "cd-opacity-down",
                "cd-opacity-up",
                format!("{}%", (opacity * 100.0).round() as u32),
                (opacity - 0.05).clamp(0.0, 1.0),
                (opacity + 0.05).clamp(0.0, 1.0),
                cx,
                |state, value| state.set_countdown_bg_opacity(value),
            ))
            .child(ui::settings_sub_label("icons/message.svg", "Texto superior"))
            .child(Input::new(&self.cd_label_input))
            .child(ui::settings_sub_label("icons/check.svg", "Texto al terminar"))
            .child(Input::new(&self.cd_end_input))
            .child(Self::switch_row(
                "cd-show-label",
                "icons/message.svg",
                "Mostrar texto superior",
                cd.show_label,
                cx,
                |state, next| state.set_countdown_show_label(next),
            ))
            .child(Self::switch_row(
                "cd-show-bg",
                "icons/photo.svg",
                "Fondo de la pastilla",
                cd.show_background,
                cx,
                |state, next| state.set_countdown_show_background(next),
            ))
            .child(Self::switch_row(
                "cd-show-border",
                "icons/diamond.svg",
                "Borde de la pastilla",
                cd.show_border,
                cx,
                |state, next| state.set_countdown_show_border(next),
            ))
            .child(Self::hex_row("icons/color-picker.svg", "Color del texto", &self.cd_text_input))
            .child(Self::hex_row("icons/color-picker.svg", "Color del fondo", &self.cd_bg_input))
            .child(ui::settings_hint(
                "Desenfoque y sombra de la web aún no se replican en local; el resto sí.",
            ))
    }

    // ── Chat y Pets (fases siguientes) ────────────────────────────────────

    fn chat_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let (status, win_open) = {
            let state = self.state.read(cx);
            (state.chat_status.clone(), state.chat_window.is_some())
        };
        let (summary, dot) = match &status {
            ChatStatus::Connected => (
                format!("#{} · en vivo", settings.channel),
                Some(ui::success()),
            ),
            ChatStatus::Connecting => ("Conectando al chat…".to_string(), Some(ui::warning())),
            ChatStatus::Disconnected(_) => (
                format!("#{} · sin conexión", settings.channel),
                Some(ui::danger()),
            ),
        };

        let mut group = ui::settings_group().child(self.group_header(
            cx,
            GROUP_CHAT,
            "group-chat",
            "icons/message.svg",
            "Chat",
            summary,
            dot,
        ));

        if self.groups[GROUP_CHAT] {
            group = group.child(
                ui::settings_group_body().child(self.chat_body(settings, &status, win_open, cx)),
            );
        }
        group
    }

    fn chat_body(
        &self,
        settings: &Settings,
        status: &ChatStatus,
        win_open: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let ch = &settings.chat;
        let (status_text, status_color) = match status {
            ChatStatus::Connected => (
                format!("Conectado al chat de #{}", settings.channel),
                ui::success(),
            ),
            ChatStatus::Connecting => ("Conectando al chat…".to_string(), ui::warning()),
            ChatStatus::Disconnected(message) => (message.clone(), ui::danger()),
        };

        let font = ch.font_size;
        let width = ch.width;
        let radius = ch.border_radius;
        let max_messages = ch.max_messages;
        let timeout = ch.message_timeout;
        let emote_scale = ch.emote_scale;
        let anim_duration = ch.animation_duration;
        let opacity = ch.bg_opacity;

        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(div().flex_shrink_0().w(px(5.)).h(px(5.)).rounded_full().bg(status_color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(status_color)
                            .child(status_text),
                    ),
            )
            .child(
                ui::settings_button(
                    "ch-window-toggle",
                    Some("icons/eye.svg"),
                    if win_open { "Cerrar ventana del Chat" } else { "Abrir ventana del Chat" },
                )
                .w_full()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.toggle_chat_window(cx);
                    }),
                ),
            )
            .child(ui::settings_hint(format!(
                "Cuenta de Twitch: #{} (la del botón de arriba a la derecha, siempre visible y siempre la misma para todo).",
                settings.channel
            )))
            .child(Self::choice_row(
                "icons/photo.svg",
                "Tema",
                &[
                    ("ch-theme-dark", "dark", "Oscuro"),
                    ("ch-theme-light", "light", "Claro"),
                    ("ch-theme-purple", "purple", "Morado"),
                    ("ch-theme-transp", "transparent", "Transp."),
                ],
                &ch.theme,
                cx,
                AppState::set_chat_theme,
            ))
            .child(Self::cycle_row(
                "icons/message.svg",
                "Fuente",
                choice_label(FONT_CHOICES, &ch.font_family).to_string(),
                "ch-font-prev",
                "ch-font-next",
                cycle_choice(FONT_CHOICES, &ch.font_family, -1).to_string(),
                cycle_choice(FONT_CHOICES, &ch.font_family, 1).to_string(),
                cx,
                AppState::set_chat_font_family,
            ))
            .child(Self::stepper_u32_block(
                "icons/message.svg",
                "Tamaño de fuente",
                "ch-fontsize-down",
                "ch-fontsize-up",
                format!("{font} px"),
                font.saturating_sub(1).max(12),
                (font + 1).min(32),
                cx,
                |state, value| state.set_chat_font_size(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/diamond.svg",
                "Ancho del chat (OBS)",
                "ch-width-down",
                "ch-width-up",
                format!("{width} px"),
                width.saturating_sub(10).max(280),
                (width + 10).min(800),
                cx,
                |state, value| state.set_chat_width(value),
            ))
            .child(Self::hex_row("icons/color-picker.svg", "Color del texto", &self.ch_text_input))
            .child(Self::choice_row(
                "icons/users.svg",
                "Color de usuario",
                &[
                    ("ch-user-twitch", "twitch", "Twitch"),
                    ("ch-user-custom", "custom", "Personalizado"),
                    ("ch-user-white", "white", "Blanco"),
                ],
                &ch.username_color_mode,
                cx,
                AppState::set_chat_username_color_mode,
            ))
            .child(Self::hex_row(
                "icons/color-picker.svg",
                "Color personalizado de usuario",
                &self.ch_custom_user_input,
            ))
            .child(Self::switch_row(
                "ch-show-bg",
                "icons/photo.svg",
                "Fondo de la tarjeta",
                ch.show_background,
                cx,
                |state, next| state.set_chat_show_background(next),
            ))
            .child(Self::hex_row("icons/color-picker.svg", "Color del fondo (tema Oscuro)", &self.ch_bg_input))
            .child(Self::stepper_factor_block(
                "icons/eye.svg",
                "Opacidad del fondo",
                "ch-opacity-down",
                "ch-opacity-up",
                format!("{}%", (opacity * 100.0).round() as u32),
                (opacity - 0.05).clamp(0.0, 1.0),
                (opacity + 0.05).clamp(0.0, 1.0),
                cx,
                |state, value| state.set_chat_bg_opacity(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/diamond.svg",
                "Radio de la tarjeta",
                "ch-radius-down",
                "ch-radius-up",
                format!("{radius} px"),
                radius.saturating_sub(2),
                (radius + 2).min(24),
                cx,
                |state, value| state.set_chat_border_radius(value),
            ))
            .child(Self::switch_row(
                "ch-show-border",
                "icons/diamond.svg",
                "Borde de la tarjeta",
                ch.show_border,
                cx,
                |state, next| state.set_chat_show_border(next),
            ))
            .child(Self::switch_row(
                "ch-show-badges",
                "icons/check.svg",
                "Insignias (badges)",
                ch.show_badges,
                cx,
                |state, next| state.set_chat_show_badges(next),
            ))
            .child(Self::switch_row(
                "ch-show-emotes",
                "icons/photo.svg",
                "Mostrar emotes",
                ch.show_emotes,
                cx,
                |state, next| state.set_chat_show_emotes(next),
            ))
            .child(Self::stepper_factor_block(
                "icons/photo.svg",
                "Tamaño de emotes",
                "ch-emote-down",
                "ch-emote-up",
                format!("{emote_scale:.2}×"),
                (emote_scale - 0.05).clamp(0.75, 2.0),
                (emote_scale + 0.05).clamp(0.75, 2.0),
                cx,
                |state, value| state.set_chat_emote_scale(value),
            ))
            .child(Self::switch_row(
                "ch-show-timestamps",
                "icons/clock.svg",
                "Mostrar hora",
                ch.show_timestamps,
                cx,
                |state, next| state.set_chat_show_timestamps(next),
            ))
            .child(Self::choice_row(
                "icons/clock.svg",
                "Posición de la hora",
                &[
                    ("ch-ts-inline", "inline", "Junto al nombre"),
                    ("ch-ts-right", "right", "A la derecha"),
                    ("ch-ts-below", "below", "Debajo"),
                ],
                &ch.timestamp_position,
                cx,
                AppState::set_chat_timestamp_position,
            ))
            .child(Self::switch_row(
                "ch-show-system",
                "icons/message.svg",
                "Mensajes del sistema",
                ch.show_system_messages,
                cx,
                |state, next| state.set_chat_show_system_messages(next),
            ))
            .child(Self::switch_row(
                "ch-compact",
                "icons/diamond.svg",
                "Modo compacto",
                ch.compact,
                cx,
                |state, next| state.set_chat_compact(next),
            ))
            .child(Self::switch_row(
                "ch-stroke",
                "icons/message.svg",
                "Sombra en el texto",
                ch.stroke,
                cx,
                |state, next| state.set_chat_stroke(next),
            ))
            .child(Self::switch_row(
                "ch-lite",
                "icons/eye-off.svg",
                "Modo lite para OBS",
                ch.lite,
                cx,
                |state, next| state.set_chat_lite(next),
            ))
            .child(ui::settings_hint(
                "El modo lite apaga la animación y la sombra, activa el modo compacto y deja un máximo de 16 mensajes, como en la web.",
            ))
            .child(Self::stepper_u32_block(
                "icons/message.svg",
                "Máximo de mensajes",
                "ch-max-down",
                "ch-max-up",
                format!("{max_messages}"),
                max_messages.saturating_sub(5).max(10),
                (max_messages + 5).min(200),
                cx,
                |state, value| state.set_chat_max_messages(value),
            ))
            .child(Self::stepper_u32_block(
                "icons/clock.svg",
                "Ocultar tras unos segundos",
                "ch-timeout-down",
                "ch-timeout-up",
                if timeout == 0 { "Fijo".to_string() } else { format!("{timeout} s") },
                timeout.saturating_sub(10),
                (timeout + 10).min(300),
                cx,
                |state, value| state.set_chat_message_timeout(value),
            ))
            .child(Self::cycle_row(
                "icons/wave-sine.svg",
                "Animación de entrada",
                choice_label(ANIMATION_CHOICES, &ch.animation).to_string(),
                "ch-anim-prev",
                "ch-anim-next",
                cycle_choice(ANIMATION_CHOICES, &ch.animation, -1).to_string(),
                cycle_choice(ANIMATION_CHOICES, &ch.animation, 1).to_string(),
                cx,
                AppState::set_chat_animation,
            ))
            .child(Self::stepper_factor_block(
                "icons/clock.svg",
                "Duración de la animación",
                "ch-animdur-down",
                "ch-animdur-up",
                format!("{anim_duration:.2} s"),
                (anim_duration - 0.05).clamp(0.1, 2.0),
                (anim_duration + 0.05).clamp(0.1, 2.0),
                cx,
                |state, value| state.set_chat_animation_duration(value),
            ))
            .child(ui::settings_hint(
                "La animación de entrada y la sombra de texto de la web no tienen equivalente en GPUI todavía: los ajustes se guardan igual, por paridad.",
            ))
    }

    fn pets_group(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let mut group = ui::settings_group().child(self.group_header(
            cx,
            GROUP_PETS,
            "group-pets",
            "icons/paw.svg",
            "Pets",
            "Fase 3 · esquema listo".to_string(),
            Some(ui::warning()),
        ));
        if self.groups[GROUP_PETS] {
            let pt = &settings.pets;
            group = group.child(
                ui::settings_group_body()
                    .child(ui::settings_hint(
                        "Fase 3: sprites animados de Pokémon (GPUI reproduce GIF), comandos de reserva leídos del mismo chat.",
                    ))
                    .child(ui::settings_hint(format!(
                        "Guardado hoy: hasta {} mascotas, {} por defecto, reservar con «{}», liberar con «{}».",
                        pt.max_pets, pt.mascot_name, pt.reserve_command, pt.release_command,
                    ))),
            );
        }
        group
    }

    // ── Aplicación ───────────────────────────────────────────────────────

    fn app_group(&self, cx: &mut Context<Self>) -> Div {
        let open = self.groups[GROUP_APP];
        let mut group = ui::settings_group().child(
            ui::settings_group_header(
                "group-app",
                "icons/settings.svg",
                "Aplicación",
                "Ayuda de OBS y salida".to_string(),
                None,
                open,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.toggle_group(GROUP_APP, cx);
                }),
            ),
        );

        if open {
            group = group.child(
                ui::settings_group_body()
                    .child(
                        ui::settings_ghost_button("app-help", Some("icons/help.svg"), "Ayuda de OBS")
                            .w_full()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                    this.show_help = true;
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(ui::settings_hint(
                        "Cada widget es una ventana: abrila, capturala en OBS y cerrala desde acá o con su X.",
                    ))
                    .child(ui::settings_divider())
                    .child(
                        ui::settings_danger_button("app-quit", Some("icons/power.svg"), "Salir de la app")
                            .w_full()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|_, _: &MouseDownEvent, _, cx| {
                                    cx.quit();
                                }),
                            ),
                    ),
            );
        }
        group
    }

    // ── Piezas de fila ───────────────────────────────────────────────────

    /// Fila de opciones excluyentes (segmentado): tema, modo de color y
    /// posición de la hora del chat. `options` es `(id, valor, rótulo)`.
    fn choice_row(
        icon: &'static str,
        label: &'static str,
        options: &[(&'static str, &'static str, &'static str)],
        current: &str,
        cx: &mut Context<Self>,
        apply: fn(&mut AppState, &str),
    ) -> Div {
        let mut segmented = ui::settings_segmented();
        for (id, value, text) in options {
            let value = *value;
            let selected = value == current;
            segmented = segmented.child(ui::settings_segment(*id, *text, selected).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.update_state(cx, move |state| apply(state, value));
                }),
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(ui::settings_sub_label(icon, label))
            .child(segmented)
    }

    /// Fila −/+ para listas cíclicas (fuente y animación del chat): los
    /// valores ya vienen calculados desde `cycle_choice` del feature.
    #[allow(clippy::too_many_arguments)]
    fn cycle_row(
        icon: &'static str,
        label: &'static str,
        badge: String,
        down_id: &'static str,
        up_id: &'static str,
        down_value: String,
        up_value: String,
        cx: &mut Context<Self>,
        apply: fn(&mut AppState, &str),
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::settings_sub_label(icon, label))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::settings_icon_button(down_id, "icons/minus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                let value = down_value.clone();
                                this.update_state(cx, move |state| apply(state, &value));
                            }),
                        ),
                    )
                    .child(ui::settings_value_badge(badge))
                    .child(
                        ui::settings_icon_button(up_id, "icons/plus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                let value = up_value.clone();
                                this.update_state(cx, move |state| apply(state, &value));
                            }),
                        ),
                    ),
            )
    }

    /// Fila interruptor: rótulo a la izquierda, switch a la derecha. El
    /// `apply` recibe el valor nuevo ya negado.
    fn switch_row(
        id: &'static str,
        icon: &'static str,
        label: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        apply: fn(&mut AppState, bool),
    ) -> Div {
        let next = !on;
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(ui::settings_sub_label(icon, label))
            .child(ui::settings_switch(id, on).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.update_state(cx, move |state| apply(state, next));
                }),
            ))
    }

    /// Bloque −/+ para valores enteros: objetivo ya calculado (el setter
    /// de cada campo vuelve a acotar el rango).
    #[allow(clippy::too_many_arguments)]
    fn stepper_u32_block(
        icon: &'static str,
        label: &'static str,
        down_id: &'static str,
        up_id: &'static str,
        value_text: String,
        down_value: u32,
        up_value: u32,
        cx: &mut Context<Self>,
        apply: fn(&mut AppState, u32),
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::settings_sub_label(icon, label))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::settings_icon_button(down_id, "icons/minus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, move |state| apply(state, down_value));
                            }),
                        ),
                    )
                    .child(ui::settings_value_badge(value_text))
                    .child(
                        ui::settings_icon_button(up_id, "icons/plus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, move |state| apply(state, up_value));
                            }),
                        ),
                    ),
            )
    }

    /// Bloque −/+ para factores 0..=1 (opacidades).
    #[allow(clippy::too_many_arguments)]
    fn stepper_factor_block(
        icon: &'static str,
        label: &'static str,
        down_id: &'static str,
        up_id: &'static str,
        value_text: String,
        down_value: f32,
        up_value: f32,
        cx: &mut Context<Self>,
        apply: fn(&mut AppState, f32),
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(ui::settings_sub_label(icon, label))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        ui::settings_icon_button(down_id, "icons/minus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, move |state| apply(state, down_value));
                            }),
                        ),
                    )
                    .child(ui::settings_value_badge(value_text))
                    .child(
                        ui::settings_icon_button(up_id, "icons/plus.svg").on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.update_state(cx, move |state| apply(state, up_value));
                            }),
                        ),
                    ),
            )
    }

    /// Rótulo + campo hexadecimal a ancho completo.
    fn hex_row(icon: &'static str, label: &'static str, input: &Entity<InputState>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(ui::settings_sub_label(icon, label))
            .child(Input::new(input))
    }

    // ── Vista previa ─────────────────────────────────────────────────────

    fn preview(&self, settings: &Settings, cx: &mut Context<Self>) -> Div {
        let state = self.state.read(cx);

        // Con el grupo Chat abierto, el escenario es todo del chat (la caja
        // es alta y no cabe junto a las otras dos previews): mensajes
        // reales si ya llegaron; si no, los 8 ejemplos de la web.
        if self.groups[GROUP_CHAT] {
            let lines = if state.chat_lines.is_empty() {
                mock_messages()
            } else {
                state.chat_lines.clone()
            };
            return div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .p(px(24.))
                .bg(ui::stage_dark())
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui::settings_faint())
                        .child(if state.chat_lines.is_empty() {
                            "CHAT · EJEMPLOS (SIN TRÁFICO TODAVÍA)"
                        } else {
                            "CHAT · ASÍ SE VE EN OBS"
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .child(chat_box(
                            &settings.chat,
                            &lines,
                            &state.emote_images,
                            &state.badge_images,
                            now_ms(),
                        )),
                );
        }

        let cd_secs = state.countdown_display_secs();
        let cd_finished = state.countdown_finished;
        let viewers = state.viewers;

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(28.))
            .p(px(24.))
            .bg(ui::stage_dark())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::settings_faint())
                            .child("CUENTA ATRÁS · ASÍ SE VE EN OBS"),
                    )
                    .child(countdown_box(&settings.countdown, cd_secs, cd_finished)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui::settings_faint())
                            .child("COUNTER · ASÍ SE VE EN OBS"),
                    )
                    .child(counter_box(&settings.counter, viewers)),
            )
    }

    // ── Ayuda de OBS ─────────────────────────────────────────────────────

    fn obs_help(&self, cx: &mut Context<Self>) -> Div {
        div()
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000aa))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(360.))
                    .rounded(px(18.))
                    .bg(ui::settings_panel())
                    .border_1()
                    .border_color(ui::settings_panel_border())
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(9.))
                            .px(px(10.))
                            .py(px(9.))
                            .border_b_1()
                            .border_color(ui::settings_line())
                            .child(ui::settings_icon_tile("icons/help.svg"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(ui::settings_text())
                                            .child("Capturar en OBS"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(ui::settings_faint())
                                            .child("Cada widget, en su propia ventana"),
                                    ),
                            )
                            .child(
                                ui::settings_icon_button("help-close", "icons/x.svg").on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                        this.show_help = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p(px(9.))
                            .child(Self::help_step(
                                "1",
                                "Abrí la ventana del widget",
                                "En Counter, Cuenta atrás o Chat, tocá «Abrir ventana». La de la cuenta además empieza a correr.",
                            ))
                            .child(Self::help_step(
                                "2",
                                "Agregá la fuente en OBS",
                                "Tocá el + en Fuentes y elegí «Captura de ventana», método Windows 10 (1903+) (WGC).",
                            ))
                            .child(Self::help_step(
                                "3",
                                "Elegí su ventana",
                                "Seleccioná «Roldy · Counter», «Roldy · Cuenta atrás» o «Roldy · Chat» y marcá el área de cliente: no salen los bordes.",
                            ))
                            .child(Self::help_step(
                                "4",
                                "Sin filtro de chroma",
                                "El fondo es transparente de verdad: la ventana solo dibuja la pastilla sobre tu escena.",
                            ))
                            .child(ui::settings_divider())
                            .child(
                                ui::settings_button("help-ok", None, "Entendido")
                                    .w_full()
                                    .justify_center()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                                            this.show_help = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    ),
            )
    }

    fn help_step(number: &str, title: &str, body: &str) -> Div {
        div()
            .flex()
            .flex_row()
            .items_start()
            .gap_2()
            .py(px(2.))
            .child(ui::settings_step_number(number))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .flex_1()
                    .min_w_0()
                    .child(ui::settings_label(title))
                    .child(ui::settings_hint(body)),
            )
    }
}

impl Render for SettingsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.state.read(cx).settings.clone();
        let show_help = self.show_help;

        let mut root = div()
            .size_full()
            .relative()
            .flex()
            .flex_row()
            .bg(ui::window_bg())
            .text_color(ui::fg())
            .child(self.left_column(cx))
            .child(self.preview(&settings, cx))
            .child(self.channel_pill(cx));

        if show_help {
            root = root.child(self.obs_help(cx));
        }
        root
    }
}
