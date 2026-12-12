#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Punto de entrada: arranque y composición, sin lógica.
//!
//! Abre siempre la ventana de ajustes. Las ventanas overlay (cuenta atrás
//! y contador) se abren desde ahí, con título único para OBS.
//!
//! En release el binario usa el subsistema `windows`: al abrir el `.exe` no
//! aparece ninguna consola. En debug se conserva para ver los mensajes.

use gpui_kit::*;

use twitch_roldy_local::app::AppState;
use twitch_roldy_local::features::settings::{Paths, Settings};
use twitch_roldy_local::window;

fn main() {
    gpui_kit::application()
        .with_assets(twitch_roldy_local::assets::Embedded)
        .run(|cx| {
            gpui_kit::init(cx);

            let paths = Paths::discover();
            let settings = Settings::load(&paths);

            let state = cx.new(|cx| AppState::new(cx, paths, settings));
            let _ = window::open_control(state, cx);
        });
}
