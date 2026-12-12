//! Shim Win32: arrastre manual, redimensionado, icono y modo OBS.
//!
//! GPUI 0.3.14 no expone arrastre en Windows. Todo el
//! `unsafe` de la aplicación vive en este módulo y tiene una justificación por
//! llamada. Ni el arrastre ni el redimensionado usan el bucle modal de
//! `WM_NCLBUTTONDOWN`: consultan el cursor y mueven con `SetWindowPos`, así un
//! clic derecho nunca anida eventos de GPUI.
//!
//! En plataformas no-Windows todas las funciones son no-ops para que el resto
//! del crate siga compilando.

/// Resultado de un paso del arrastre manual.
#[derive(Clone, Copy, Debug)]
pub enum DragStep {
    /// El botón izquierdo sigue pulsado; la ventana ya se movió.
    Active,
    /// Se soltó el botón; estas son las bounds lógicas finales.
    Finished {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
}

/// Borde o esquina desde la que se redimensiona el overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResizeEdge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl ResizeEdge {
    fn moves_left(self) -> bool {
        matches!(self, Self::Left | Self::TopLeft | Self::BottomLeft)
    }

    fn moves_right(self) -> bool {
        matches!(self, Self::Right | Self::TopRight | Self::BottomRight)
    }

    fn moves_top(self) -> bool {
        matches!(self, Self::Top | Self::TopLeft | Self::TopRight)
    }

    fn moves_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomLeft | Self::BottomRight)
    }
}

#[cfg(windows)]
mod imp {
    use core::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use gpui_kit::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DwmSetWindowAttribute,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetCursorPos, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HWND_TOP,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON,
        SM_CXVIRTUALSCREEN, SM_CYICON, SM_CYSMICON, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
        SetWindowLongPtrW, SetWindowPos, WM_SETICON, WS_EX_TOOLWINDOW,
    };
    use windows::core::PCWSTR;

    use super::{DragStep, ResizeEdge};

    /// Separación a la derecha del escritorio virtual para aparcar el avatar.
    const PARK_GAP: i32 = 240;
    /// Tamaño mínimo lógico al redimensionar con el ratón.
    const MIN_RESIZE: f32 = 120.0;

    #[derive(Clone, Copy)]
    struct DragState {
        hwnd: isize,
        start_cursor: (i32, i32),
        start_window: (i32, i32),
        logical: (f32, f32, f32, f32),
        scale: f32,
    }

    #[derive(Clone, Copy)]
    struct ResizeState {
        hwnd: isize,
        edge: ResizeEdge,
        start_cursor: (i32, i32),
        start_rect: RECT,
        logical: (f32, f32, f32, f32),
        scale: f32,
    }

    static DRAG: Mutex<Option<DragState>> = Mutex::new(None);
    static RESIZE: Mutex<Option<ResizeState>> = Mutex::new(None);
    static PARKED: AtomicBool = AtomicBool::new(false);
    static VISIBLE: Mutex<Option<(i32, i32)>> = Mutex::new(None);

    fn hwnd_from(raw: isize) -> HWND {
        HWND(raw as *mut c_void)
    }

    /// Obtiene el `HWND` nativo de la ventana de GPUI.
    fn hwnd(window: &Window) -> Option<HWND> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::Win32(win32) => Some(HWND(win32.hwnd.get() as *mut c_void)),
            _ => None,
        }
    }

    fn cursor_pos() -> Option<(i32, i32)> {
        let mut point = POINT::default();
        // SAFETY: `point` es una variable local válida y `GetCursorPos` solo
        // escribe en ella.
        unsafe { GetCursorPos(&mut point).ok()? };
        Some((point.x, point.y))
    }

    fn window_rect(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        // SAFETY: `rect` es una variable local válida y `hwnd` pertenece a
        // una ventana viva.
        unsafe { GetWindowRect(hwnd, &mut rect).ok()? };
        Some(rect)
    }

    fn set_visible_origin(rect: &RECT) {
        if let Ok(mut visible) = VISIBLE.lock() {
            *visible = Some((rect.left, rect.top));
        }
    }

    /// Empieza un arrastre manual; no bloquea ni abre bucles modales.
    pub fn begin_drag(window: &Window, scale: f32, x: f32, y: f32, width: f32, height: f32) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        let Some((cursor_x, cursor_y)) = cursor_pos() else {
            return;
        };
        let Some(rect) = window_rect(hwnd) else {
            return;
        };
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if let Ok(mut drag) = DRAG.lock() {
            *drag = Some(DragState {
                hwnd: hwnd.0 as isize,
                start_cursor: (cursor_x, cursor_y),
                start_window: (rect.left, rect.top),
                logical: (x, y, width, height),
                scale,
            });
        }
    }

    /// Avanza el arrastre; `None` si no hay ninguno activo.
    pub fn drag_step() -> Option<DragStep> {
        let mut guard = DRAG.lock().ok()?;
        let state = *guard.as_ref()?;
        let (cursor_x, cursor_y) = cursor_pos()?;
        // SAFETY: `GetAsyncKeyState` solo consulta el estado global del teclado
        // y del ratón; no retiene punteros.
        let pressed = (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;

        let window_x = state.start_window.0 + (cursor_x - state.start_cursor.0);
        let window_y = state.start_window.1 + (cursor_y - state.start_cursor.1);
        // SAFETY: el `HWND` se guardó de una ventana viva; `SWP_NOSIZE |
        // SWP_NOZORDER | SWP_NOACTIVATE` solo cambia la posición y no roba el
        // foco.
        unsafe {
            let _ = SetWindowPos(
                hwnd_from(state.hwnd),
                None,
                window_x,
                window_y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }

        if pressed {
            return Some(DragStep::Active);
        }

        *guard = None;
        if let Ok(mut visible) = VISIBLE.lock() {
            *visible = Some((window_x, window_y));
        }
        let dx = (cursor_x - state.start_cursor.0) as f32 / state.scale;
        let dy = (cursor_y - state.start_cursor.1) as f32 / state.scale;
        Some(DragStep::Finished {
            x: state.logical.0 + dx,
            y: state.logical.1 + dy,
            width: state.logical.2,
            height: state.logical.3,
        })
    }

    /// Empieza un redimensionado manual desde un borde o esquina.
    pub fn begin_resize(
        window: &Window,
        edge: ResizeEdge,
        scale: f32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        let Some((cursor_x, cursor_y)) = cursor_pos() else {
            return;
        };
        let Some(rect) = window_rect(hwnd) else {
            return;
        };
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        if let Ok(mut resize) = RESIZE.lock() {
            *resize = Some(ResizeState {
                hwnd: hwnd.0 as isize,
                edge,
                start_cursor: (cursor_x, cursor_y),
                start_rect: rect,
                logical: (x, y, width, height),
                scale,
            });
        }
    }

    /// Avanza el redimensionado; `None` si no hay ninguno activo.
    pub fn resize_step() -> Option<DragStep> {
        let mut guard = RESIZE.lock().ok()?;
        let state = *guard.as_ref()?;
        let (cursor_x, cursor_y) = cursor_pos()?;
        // SAFETY: `GetAsyncKeyState` solo consulta el estado global del ratón;
        // no retiene punteros.
        let pressed = (unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000) != 0;

        let min = (MIN_RESIZE * state.scale).round() as i32;
        let mut left = state.start_rect.left;
        let mut top = state.start_rect.top;
        let mut right = state.start_rect.right;
        let mut bottom = state.start_rect.bottom;
        let dx = cursor_x - state.start_cursor.0;
        let dy = cursor_y - state.start_cursor.1;
        if state.edge.moves_left() {
            left = (state.start_rect.left + dx).min(right - min);
        }
        if state.edge.moves_right() {
            right = (state.start_rect.right + dx).max(left + min);
        }
        if state.edge.moves_top() {
            top = (state.start_rect.top + dy).min(bottom - min);
        }
        if state.edge.moves_bottom() {
            bottom = (state.start_rect.bottom + dy).max(top + min);
        }

        // SAFETY: el `HWND` se guardó de una ventana viva; el rectángulo sale
        // de `GetWindowRect` y `SWP_NOZORDER | SWP_NOACTIVATE` no roba el foco.
        unsafe {
            let _ = SetWindowPos(
                hwnd_from(state.hwnd),
                None,
                left,
                top,
                right - left,
                bottom - top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }

        if pressed {
            return Some(DragStep::Active);
        }

        *guard = None;
        if let Ok(mut visible) = VISIBLE.lock() {
            *visible = Some((left, top));
        }
        let scale = state.scale;
        Some(DragStep::Finished {
            x: state.logical.0 + (left - state.start_rect.left) as f32 / scale,
            y: state.logical.1 + (top - state.start_rect.top) as f32 / scale,
            width: (right - left) as f32 / scale,
            height: (bottom - top) as f32 / scale,
        })
    }

    fn park_hwnd(hwnd: HWND) {
        if PARKED.swap(true, Ordering::Relaxed) {
            return;
        }
        let Some(rect) = window_rect(hwnd) else {
            return;
        };
        set_visible_origin(&rect);
        // Derecha de todos los monitores: sigue renderizando, pero no ocupa
        // espacio visible. OBS puede capturarla con Window Capture.
        // SAFETY: `GetSystemMetrics` solo lee métricas del sistema.
        let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let width = unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) };
        // SAFETY: `hwnd` es válido; no se cambia tamaño ni orden Z.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                left + width + PARK_GAP,
                top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    fn show_hwnd(hwnd: HWND) {
        if !PARKED.swap(false, Ordering::Relaxed) {
            return;
        }
        let origin = VISIBLE.lock().ok().and_then(|visible| *visible);
        let (x, y) = origin.unwrap_or_else(|| {
            // SAFETY: `GetSystemMetrics` solo lee métricas del sistema.
            unsafe {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN) + 40,
                    GetSystemMetrics(SM_YVIRTUALSCREEN) + 40,
                )
            }
        });
        // SAFETY: `hwnd` es válido; solo se restaura la posición guardada.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Saca el avatar de todos los monitores sin dejar de renderizar.
    pub fn park(window: &Window) {
        if let Some(hwnd) = hwnd(window) {
            park_hwnd(hwnd);
        }
    }

    /// Devuelve el avatar a su última posición visible.
    pub fn show(window: &Window) {
        if let Some(hwnd) = hwnd(window) {
            show_hwnd(hwnd);
        }
    }

    /// Sube la ventana al frente sin robar el foco.
    ///
    /// `HWND_TOP` respeta la banda de orden Z: queda por encima de las
    /// demás ventanas normales sin volverse siempre-visible.
    pub fn raise(window: &Window) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        // SAFETY: `hwnd` es válido mientras la ventana exista; solo cambia el
        // orden Z y `SWP_NOACTIVATE` mantiene el foco en ajustes.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Prepara el overlay para que OBS lo liste en Captura de ventana.
    ///
    /// Quita `WS_EX_TOOLWINDOW` (OBS filtra esas ventanas al poblar el
    /// desplegable) y quita el borde y las esquinas redondeadas de DWM que WGC
    /// entrega como reborde grisáceo. Mantiene el botón de la barra de tareas
    /// para que la ventana se gestione como una ventana normal. No cambia
    /// el aspecto ni el orden Z: quien llama reaplica `raise` después.
    pub fn prepare_capture(window: &Window) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        // SAFETY: `hwnd` pertenece a una ventana viva de este proceso;
        // leer y reescribir el estilo extendido no retiene punteros.
        unsafe {
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let stripped = ex & !(WS_EX_TOOLWINDOW.0 as isize);
            if stripped != ex {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, stripped);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        // SAFETY: `hwnd` es válido y los punteros apuntan a variables locales
        // que siguen vivas durante cada llamada; `size_of_val` describe su
        // tamaño exacto. En Windows 10 estos atributos no existen y la llamada
        // devuelve error, que se ignora.
        unsafe {
            let sin_borde: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &sin_borde as *const _ as *const c_void,
                std::mem::size_of_val(&sin_borde) as u32,
            );
            let sin_curva = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &sin_curva as *const _ as *const c_void,
                std::mem::size_of_val(&sin_curva) as u32,
            );
        }
    }

    /// Fija el icono de la ventana (barra de tareas y Alt+Tab) desde el
    /// recurso `1` que `build.rs` embebe con `winresource`. Carga por separado
    /// el tamaño grande y el pequeño que indica el sistema.
    pub fn set_window_icon(window: &Window) {
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        // SAFETY: `hwnd` y el módulo pertenecen a este proceso;
        // `GetSystemMetrics` solo lee métricas del sistema; `LoadImageW`
        // devuelve `HANDLE` compartidos (`LR_SHARED`) que no se destruyen.
        // `PCWSTR(1)` es el ID del recurso que escribe `set_icon`.
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            // ID 1 del recurso que escribe `set_icon`: puntero sin procedencia
            // con valor 1 (`dangling` daría 2 y `as` desde entero dispara
            // `manual_dangling_ptr`).
            let icon_id = PCWSTR(std::ptr::without_provenance::<u16>(1));
            let grande = LoadImageW(
                Some(HINSTANCE(module.0)),
                icon_id,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXICON),
                GetSystemMetrics(SM_CYICON),
                LR_SHARED,
            );
            let pequeno = LoadImageW(
                Some(HINSTANCE(module.0)),
                icon_id,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            );
            let (Ok(grande), Ok(pequeno)) = (grande, pequeno) else {
                return;
            };
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_BIG as usize)),
                Some(LPARAM(grande.0 as isize)),
            );
            let _ = SendMessageW(
                hwnd,
                WM_SETICON,
                Some(WPARAM(ICON_SMALL as usize)),
                Some(LPARAM(pequeno.0 as isize)),
            );
        }
    }

    /// Hora local como `(hora, minuto)` para las marcas del chat (fase 2).
    /// Solo lectura: no retiene punteros ni toca el estado del sistema.
    pub fn local_hhmm() -> Option<(u32, u32)> {
        // SAFETY: `GetLocalTime` devuelve el `SYSTEMTIME` por valor y no
        // recibe punteros; solo consulta el reloj local.
        let time = unsafe { GetLocalTime() };
        Some((u32::from(time.wHour), u32::from(time.wMinute)))
    }

    /// Guarda la posición visible inicial para poder aparcar y volver.
    pub fn remember_origin(window: &Window) {
        PARKED.store(false, Ordering::Relaxed);
        let Some(hwnd) = hwnd(window) else {
            return;
        };
        let Some(rect) = window_rect(hwnd) else {
            return;
        };
        set_visible_origin(&rect);
    }
}

#[cfg(windows)]
pub use imp::{
    begin_drag, begin_resize, drag_step, local_hhmm, park, prepare_capture, raise, remember_origin,
    resize_step, set_window_icon, show,
};

#[cfg(not(windows))]
pub fn begin_drag(
    _window: &gpui_kit::Window,
    _scale: f32,
    _x: f32,
    _y: f32,
    _width: f32,
    _height: f32,
) {
}

#[cfg(not(windows))]
pub fn begin_resize(
    _window: &gpui_kit::Window,
    _edge: ResizeEdge,
    _scale: f32,
    _x: f32,
    _y: f32,
    _width: f32,
    _height: f32,
) {
}

#[cfg(not(windows))]
pub fn drag_step() -> Option<DragStep> {
    None
}

#[cfg(not(windows))]
pub fn resize_step() -> Option<DragStep> {
    None
}

#[cfg(not(windows))]
pub fn set_window_icon(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn prepare_capture(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn remember_origin(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn park(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn raise(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn show(_window: &gpui_kit::Window) {}

#[cfg(not(windows))]
pub fn local_hhmm() -> Option<(u32, u32)> {
    None
}
