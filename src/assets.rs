//! Assets embebidos: iconos Tabler para ajustes y overlays.
//!
//! GPUI carga `svg().path("icons/...")` a través de un `AssetSource`.
//! Los bytes van con `include_bytes!`: sin `gpui-kit-assets` ni crates
//! nuevas. Todo icono viene de Tabler Icons (https://tabler.io/icons),
//! tal cual se descarga; prohibido dibujar paths SVG a mano.

use std::borrow::Cow;

use gpui_kit::{AssetSource, SharedString};

/// Assets del binario.
pub struct Embedded;

const ICONS: &[(&str, &[u8])] = &[
    ("icons/help.svg", include_bytes!("../assets/icons/help.svg")),
    ("icons/x.svg", include_bytes!("../assets/icons/x.svg")),
    ("icons/eye.svg", include_bytes!("../assets/icons/eye.svg")),
    (
        "icons/eye-off.svg",
        include_bytes!("../assets/icons/eye-off.svg"),
    ),
    ("icons/plus.svg", include_bytes!("../assets/icons/plus.svg")),
    (
        "icons/minus.svg",
        include_bytes!("../assets/icons/minus.svg"),
    ),
    (
        "icons/refresh.svg",
        include_bytes!("../assets/icons/refresh.svg"),
    ),
    (
        "icons/check.svg",
        include_bytes!("../assets/icons/check.svg"),
    ),
    (
        "icons/palette.svg",
        include_bytes!("../assets/icons/palette.svg"),
    ),
    (
        "icons/power.svg",
        include_bytes!("../assets/icons/power.svg"),
    ),
    (
        "icons/chevron-down.svg",
        include_bytes!("../assets/icons/chevron-down.svg"),
    ),
    (
        "icons/chevron-up.svg",
        include_bytes!("../assets/icons/chevron-up.svg"),
    ),
    (
        "icons/layout-sidebar.svg",
        include_bytes!("../assets/icons/layout-sidebar.svg"),
    ),
    (
        "icons/users.svg",
        include_bytes!("../assets/icons/users.svg"),
    ),
    (
        "icons/hourglass.svg",
        include_bytes!("../assets/icons/hourglass.svg"),
    ),
    (
        "icons/message.svg",
        include_bytes!("../assets/icons/message.svg"),
    ),
    ("icons/paw.svg", include_bytes!("../assets/icons/paw.svg")),
    (
        "icons/settings.svg",
        include_bytes!("../assets/icons/settings.svg"),
    ),
    (
        "icons/clock.svg",
        include_bytes!("../assets/icons/clock.svg"),
    ),
    (
        "icons/color-picker.svg",
        include_bytes!("../assets/icons/color-picker.svg"),
    ),
    (
        "icons/grid-3x3.svg",
        include_bytes!("../assets/icons/grid-3x3.svg"),
    ),
    (
        "icons/diamond.svg",
        include_bytes!("../assets/icons/diamond.svg"),
    ),
    (
        "icons/crosshair.svg",
        include_bytes!("../assets/icons/crosshair.svg"),
    ),
    (
        "icons/wave-sine.svg",
        include_bytes!("../assets/icons/wave-sine.svg"),
    ),
    (
        "icons/microphone.svg",
        include_bytes!("../assets/icons/microphone.svg"),
    ),
    (
        "icons/photo.svg",
        include_bytes!("../assets/icons/photo.svg"),
    ),
    (
        "icons/photo-plus.svg",
        include_bytes!("../assets/icons/photo-plus.svg"),
    ),
];

impl AssetSource for Embedded {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
