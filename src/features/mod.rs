//! Un feature por carpeta: `mod.rs` guarda la API pública y los submódulos
//! añaden `impl`. `view.rs` es GPUI; el resto es lógica pura o de sistema.
//!
//! Fase 1: `settings` (esquema + ventana de ajustes), `countdown` y
//! `counter`. Chat y Pets llegan en fases 2 y 3 sobre el esquema ya fijo.

pub mod countdown;
pub mod counter;
pub mod settings;
