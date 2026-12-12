//! Twitch Roldy Local: overlays de Twitch para OBS sin navegador.
//!
//! Réplica local de `twitch-roldy-ext.vercel.app`: un proceso nativo con la
//! ventana de ajustes y una ventana transparente por widget (cuenta atrás,
//! contador, chat y, en la fase siguiente, mascotas), cada una capturable
//! en OBS por separado. La red vive en hilos dueños que publican eventos
//! por canales acotados; la UI nunca hace polling.

pub mod app;
pub mod assets;
pub mod features;
pub mod shared;
pub mod win32;
pub mod window;
