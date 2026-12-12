# AGENTS.md

Overlays locales de Twitch para OBS en Rust + GPUI (réplica sin navegador de
`twitch-roldy-ext.vercel.app`). **Este PC no compila**: la verificación es
siempre GitHub Actions: `fmt --check` en cada push; `clippy -D warnings` y
`test` solo si cambia `src/`, `Cargo.toml` o `Cargo.lock`; `build --release`
siempre. No ejecutes `cargo check`, `clippy` ni `build` en local.

## Dónde va cada cosa

| Necesitas… | Va en |
| --- | --- |
| Un widget nuevo | `src/features/<nombre>/` (`mod.rs` = API y lógica pura, `view.rs` = Render) |
| Lógica pura testeable | `features/<nombre>/mod.rs`, sin GPUI, con tests junto al módulo |
| Un ajuste nuevo | `features/settings/mod.rs` (esquema v1 completo desde el inicio) y su control en `features/settings/view.rs` |
| Hilo de red (hilo dueño) | `features/<nombre>/mod.rs` o submódulo sin GPUI; la UI nunca toca la red |
| Una pieza visual de varios features | `src/shared/ui.rs` (sin lógica de producto) |
| Una llamada nativa de Windows | `src/win32.rs`, con `#[cfg(windows)]` y comentario `SAFETY` |
| Abrir/cerrar ventanas overlay | `src/window.rs` (un título único por ventana para OBS) |
| Documentar una frontera | `docs/` |

## Reglas

- **Build:** prohibido compilar en local. El ciclo de corrección es el runner;
  antes de cada push, contrasta las firmas con `~/.cargo/registry` o docs.rs.
- **Diseño:** tokens y piezas de `src/shared/ui.rs`; nada de colores, radios
  o alturas sueltas. La vista previa de ajustes y la ventana overlay comparten
  el mismo `box_view`: lo que se previsualiza es lo que sale en OBS.
- **Iconos SVG:** todo icono viene de Tabler Icons (https://tabler.io/icons),
  tal cual se descarga (24×24, `stroke="currentColor"`); prohibido dibujar
  paths SVG a mano. Se guarda en `assets/icons/` y se registra en
  `src/assets.rs`.
- **Sin componentes de terceros:** `gpui-kit` va con `default-features = false`.
  Los campos de texto y hexadecimales usan el `Input` base, sin
  `gpui-component`. No añadas `gpui-kit-assets`, `tray-icon` ni frameworks UI.
- **`unsafe`:** solo en `win32.rs`, aislado por función y con justificación.
- **Red:** ningún `fetch`, WebSocket ni DNS en el hilo de UI. Cada fuente de
  datos tiene un hilo dueño que duerme en `recv`/`recv_timeout` y publica
  eventos por `async-channel` acotado; la UI solo drena y notifica por lotes.
- **Persistencia:** esquema v1 completo (los cuatro módulos, como en la web),
  escritura temporal + `rename`, sin migraciones. Un canal solo en la raíz:
  localmente hay una conexión compartida, no una por módulo.
- **Paridad web:** los valores por defecto y los rangos salen de
  `twitch-roldy-ext.vercel.app`. Si algo de la web no tiene equivalente en
  GPUI (contorno de texto, desenfoque, sombra), el ajuste se guarda igual y
  se documenta la diferencia en el README; no se inventa un sustituto.
- **Dependencias:** solo crates.io, versión fijada y motivo en `Cargo.toml`.
  Nada de dependencias «por comodidad». Cada fase justifica las suyas antes
  de añadirlas (p. ej. el WebSocket de la fase 2).
- **Tests:** la lógica pura vive junto a su módulo; no repitas la implementación
  en el test. Parser IRC, rangos de emotes, badges y selección de mascotas se
  prueban sin red ni ventana.
