//! Un feature por carpeta: `mod.rs` guarda la API pública y los submódulos
//! añaden `impl`. `view.rs` es GPUI; el resto es lógica pura o de sistema.
//!
//! Fase 1: `settings` (esquema + ventana de ajustes), `countdown` y
//! `counter`. Fase 2: `chat` (parser IRC puro + hilo dueño WebSocket +
//! caché de badges/emotes). Pets llega en la fase 3 sobre el mismo hilo.

pub mod chat;
pub mod countdown;
pub mod counter;
pub mod settings;
