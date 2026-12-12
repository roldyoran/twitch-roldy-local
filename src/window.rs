//! Ventanas: la de ajustes y una overlay transparente por widget.
//!
//! Cada overlay es su propia ventana con título único, para capturarla en
//! OBS con «Captura de ventana» igual que una fuente de navegador — pero
//! todas viven en el mismo proceso, con una sola conexión de red y una
//! sola caché. Abrir la cuenta atrás la pone en marcha (paridad con la
//! web: el temporizador arranca al hacerse visible).

use gpui_kit::*;

use crate::app::AppState;
use crate::features::chat::ChatOverlayView;
use crate::features::countdown::CountdownOverlayView;
use crate::features::counter::CounterOverlayView;
use crate::features::settings::SettingsView;

/// Título único de la ventana de ajustes.
pub const CONTROL_TITLE: &str = "Twitch Roldy Local";
/// Título único de la ventana de la cuenta atrás en OBS.
pub const COUNTDOWN_TITLE: &str = "Roldy · Cuenta atrás";
/// Título único de la ventana del contador en OBS.
pub const COUNTER_TITLE: &str = "Roldy · Counter";
/// Título único de la ventana del chat en OBS.
pub const CHAT_TITLE: &str = "Roldy · Chat";

fn options(
    title: &'static str,
    width: f32,
    height: f32,
    min_width: f32,
    min_height: f32,
    transparent: bool,
    cx: &mut App,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(width), px(height)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        window_min_size: Some(size(px(min_width), px(min_height))),
        window_background: if transparent {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Opaque
        },
        ..Default::default()
    }
}

/// Abre la ventana de ajustes o la reactiva si ya existe.
pub fn open_control(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let already_open = state.read(cx).main_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    let view_state = state.clone();
    let opts = options(CONTROL_TITLE, 1120., 720., 900., 600., false, cx);
    let handle = cx.open_window(opts, move |window, cx| {
        cx.new(|cx| SettingsView::new(view_state, window, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    let _ = handle.update(cx, |_, window, cx| {
        // La X nativa cierra toda la app, igual que «Salir de la app».
        window.on_window_should_close(cx, |_, cx| {
            cx.quit();
            true
        });
        window.set_window_title(CONTROL_TITLE);
        crate::win32::set_window_icon(window);
    });
    state.update(cx, |state, _| state.main_window = Some(handle));
    Ok(())
}

/// Abre la ventana de la cuenta atrás (o la trae al frente) y la pone en
/// marcha si no lo está o ya terminó.
pub fn open_countdown(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let already_open = state.read(cx).countdown_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    state.update(cx, |state, _| {
        if state.countdown_timer.is_none() || state.countdown_finished {
            state.start_countdown();
        }
    });

    let view_state = state.clone();
    let clear_state = state.clone();
    let opts = options(COUNTDOWN_TITLE, 640., 240., 340., 150., true, cx);
    let handle = cx.open_window(opts, move |_, cx| {
        cx.new(|cx| CountdownOverlayView::new(view_state, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    let _ = handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, move |_, cx| {
            clear_state.update(cx, |state, _| state.countdown_window = None);
            true
        });
        window.set_window_title(COUNTDOWN_TITLE);
        crate::win32::set_window_icon(window);
        crate::win32::prepare_capture(window);
    });
    state.update(cx, |state, _| state.countdown_window = Some(handle));
    Ok(())
}

/// Cierra la ventana de la cuenta atrás si estaba abierta.
pub fn close_countdown(state: &Entity<AppState>, cx: &mut App) {
    let handle = state.update(cx, |state, _| state.countdown_window.take());
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// Abre la ventana del contador (o la trae al frente).
pub fn open_counter(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let already_open = state.read(cx).counter_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    let view_state = state.clone();
    let clear_state = state.clone();
    let opts = options(COUNTER_TITLE, 440., 180., 280., 120., true, cx);
    let handle = cx.open_window(opts, move |_, cx| {
        cx.new(|cx| CounterOverlayView::new(view_state, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    let _ = handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, move |_, cx| {
            clear_state.update(cx, |state, _| state.counter_window = None);
            true
        });
        window.set_window_title(COUNTER_TITLE);
        crate::win32::set_window_icon(window);
        crate::win32::prepare_capture(window);
    });
    state.update(cx, |state, _| state.counter_window = Some(handle));
    Ok(())
}

/// Cierra la ventana del contador si estaba abierta.
pub fn close_counter(state: &Entity<AppState>, cx: &mut App) {
    let handle = state.update(cx, |state, _| state.counter_window.take());
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// Abre la ventana del chat (o la trae al frente). El ancho inicial sale
/// del ajuste `width` del esquema, como el ancho de la fuente en la web.
pub fn open_chat(state: Entity<AppState>, cx: &mut App) -> anyhow::Result<()> {
    let already_open = state.read(cx).chat_window.is_some_and(|handle| {
        handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
    });
    if already_open {
        return Ok(());
    }

    let width = f32::from(state.read(cx).settings.chat.width.max(280));
    let view_state = state.clone();
    let clear_state = state.clone();
    let opts = options(CHAT_TITLE, width, 600., 280., 220., true, cx);
    let handle = cx.open_window(opts, move |_, cx| {
        cx.new(|cx| ChatOverlayView::new(view_state, cx))
    })?;
    let handle: AnyWindowHandle = handle.into();
    let _ = handle.update(cx, |_, window, cx| {
        window.on_window_should_close(cx, move |_, cx| {
            clear_state.update(cx, |state, _| state.chat_window = None);
            true
        });
        window.set_window_title(CHAT_TITLE);
        crate::win32::set_window_icon(window);
        crate::win32::prepare_capture(window);
    });
    state.update(cx, |state, _| state.chat_window = Some(handle));
    Ok(())
}

/// Cierra la ventana del chat si estaba abierta.
pub fn close_chat(state: &Entity<AppState>, cx: &mut App) {
    let handle = state.update(cx, |state, _| state.chat_window.take());
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}
