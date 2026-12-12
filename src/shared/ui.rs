//! Tokens y piezas visuales compartidas.
//!
//! La paleta replica las variables de **shadcn/ui en modo oscuro** y la
//! composición sigue a `gentle-shell-gpui`: cabecera fija, cuerpo con scroll,
//! secciones con título y descripción, cards y pie con la acción principal.
//! Ningún feature inventa colores, radios ni alturas: todo sale de aquí.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

// ── Tokens (shadcn/ui · dark) ─────────────────────────────────────────────

/// `--background`: fondo de la ventana.
pub fn window_bg() -> Rgba {
    rgba(0x09090bff)
}

/// `--card`: superficie de las tarjetas, apenas por encima del fondo.
pub fn card_bg() -> Rgba {
    rgba(0x0c0c0eff)
}

/// `--secondary` / `--muted`: pozos, filas y fondos de control.
pub fn muted_bg() -> Rgba {
    rgba(0x18181bff)
}

/// Casilla oscura del tablero de cuadros.
pub fn checker_dark() -> Rgba {
    rgba(0x0d0d0fff)
}

/// Casilla clara del tablero de cuadros.
pub fn checker_light() -> Rgba {
    rgba(0x1c1c20ff)
}

/// `--accent`: hover de filas y botones fantasma.
pub fn hover_bg() -> Rgba {
    rgba(0x27272aff)
}

/// Fondo de un control pulsado.
pub fn active_bg() -> Rgba {
    rgba(0x3f3f46ff)
}

/// `--border` / `--input`.
pub fn border() -> Rgba {
    rgba(0x27272aff)
}

/// Separadores internos, un paso por debajo del borde.
pub fn border_subtle() -> Rgba {
    rgba(0x1f1f23ff)
}

/// `--foreground`.
pub fn fg() -> Rgba {
    rgb(0xfafafa)
}

/// `--muted-foreground`.
pub fn muted() -> Rgba {
    rgb(0xa1a1aa)
}

/// Texto terciario y placeholders.
pub fn faint() -> Rgba {
    rgb(0x71717a)
}

/// `--primary`.
pub fn primary() -> Rgba {
    rgb(0xfafafa)
}

/// `--primary-foreground`.
pub fn primary_fg() -> Rgba {
    rgb(0x18181b)
}

pub fn primary_hover() -> Rgba {
    rgb(0xe4e4e7)
}

pub fn primary_active() -> Rgba {
    rgb(0xd4d4d8)
}

/// Estado activo del micrófono.
pub fn success() -> Rgba {
    rgb(0x34d399)
}

/// Umbral y avisos.
pub fn warning() -> Rgba {
    rgb(0xfbbf24)
}

/// Errores de lectura, nunca para decorar.
pub fn danger() -> Rgba {
    rgb(0xf87171)
}

/// `--destructive`.
pub fn destructive() -> Rgba {
    rgb(0x7f1d1d)
}

pub fn destructive_hover() -> Rgba {
    rgb(0x991b1b)
}

pub fn destructive_active() -> Rgba {
    rgb(0x450a0a)
}

// ── Piezas ───────────────────────────────────────────────────────────────

/// Sección: título, descripción y la card que la acompaña.
pub fn section(title: impl Into<SharedString>, description: impl Into<SharedString>) -> Div {
    div().flex().flex_col().gap_3().child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px(px(2.))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg())
                    .child(title.into()),
            )
            .child(hint(description)),
    )
}

/// Tarjeta base, sin padding: las filas ponen el suyo.
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded_lg()
        .bg(card_bg())
        .border_1()
        .border_color(border())
        .overflow_hidden()
}

/// Cuerpo de card con aire uniforme.
pub fn card_body() -> Div {
    div().flex().flex_col().gap_4().p(px(16.))
}

/// Fila de lista o ajuste.
pub fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .h(px(52.))
        .px(px(12.))
        .rounded_md()
}

pub fn divider() -> Div {
    div().h(px(1.)).w_full().bg(border_subtle())
}

/// Tablero de transparencia: filas y columnas alternas, sin imágenes.
pub fn checkerboard(columns: usize, rows: usize) -> Div {
    let mut board = div().flex().flex_col().w_full().h_full();
    for row in 0..rows {
        let mut line = div().flex().flex_row().flex_1();
        for column in 0..columns {
            let color = if (row + column) % 2 == 0 {
                checker_dark()
            } else {
                checker_light()
            };
            line = line.child(div().flex_1().h_full().bg(color));
        }
        board = board.child(line);
    }
    board
}

/// Texto principal de un control.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(fg()).child(text.into())
}

/// Texto de apoyo.
pub fn hint(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(faint()).child(text.into())
}

/// Micro etiqueta en mayúsculas.
pub fn section_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(faint())
        .child(text.into().to_uppercase())
}

/// Base compartida por las variantes de botón, sin estados.
fn button_base(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(12.))
        .rounded_md()
        .cursor_pointer()
        .border_1()
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

/// Botón secundario: fondo oscuro y borde.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(card_bg())
        .border_color(border())
        .text_color(fg())
        .hover(|style| style.bg(hover_bg()).border_color(hover_bg()))
        .active(|style| style.bg(active_bg()).border_color(active_bg()))
}

/// Botón principal: claro sobre oscuro, como el `default` de shadcn.
pub fn primary_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(primary())
        .border_color(primary())
        .text_color(primary_fg())
        .hover(|style| style.bg(primary_hover()).border_color(primary_hover()))
        .active(|style| style.bg(primary_active()).border_color(primary_active()))
}

/// Botón fantasma para acciones discretas.
pub fn ghost_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(10.))
        .rounded_md()
        .cursor_pointer()
        .text_xs()
        .text_color(muted())
        .hover(|style| style.bg(hover_bg()).text_color(fg()))
        .active(|style| style.bg(active_bg()).text_color(fg()))
        .child(text.into())
}

/// Botón de icono cuadrado (cerrar, pasos −/+).
pub fn icon_button(id: impl Into<ElementId>, icon: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .w(px(32.))
        .h(px(32.))
        .rounded_md()
        .cursor_pointer()
        .text_lg()
        .text_color(muted())
        .hover(|style| style.bg(hover_bg()).text_color(fg()))
        .active(|style| style.bg(active_bg()).text_color(fg()))
        .child(icon.into())
}

/// Botón destructivo sólido.
pub fn destructive_button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    button_base(id, text)
        .bg(destructive())
        .border_color(destructive())
        .text_color(fg())
        .hover(|style| {
            style
                .bg(destructive_hover())
                .border_color(destructive_hover())
        })
        .active(|style| {
            style
                .bg(destructive_active())
                .border_color(destructive_active())
        })
}

/// Botón inactivo mientras falta un requisito (por ejemplo, un PNG).
pub fn disabled_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_base(id, text)
        .bg(muted_bg())
        .border_color(border())
        .text_color(faint())
        .cursor_not_allowed()
}

/// Switch de 36×20 con knob de 16.
pub fn switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(if on { primary() } else { muted_bg() })
        .border_1()
        .border_color(if on { primary() } else { border() })
        .hover(|style| {
            if on {
                style.bg(primary_hover()).border_color(primary_hover())
            } else {
                style.bg(hover_bg()).border_color(active_bg())
            }
        })
        .active(|style| {
            if on {
                style.bg(primary_active()).border_color(primary_active())
            } else {
                style.bg(active_bg())
            }
        })
        .when(on, |element| element.child(div().flex_1()))
        .child(div().w(px(16.)).h(px(16.)).rounded_full().bg(if on {
            primary_fg()
        } else {
            muted()
        }))
}

/// Fila seleccionable de una lista (micrófonos).
pub fn list_row(id: impl Into<ElementId>, is_selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .h(px(40.))
        .px(px(10.))
        .rounded_md()
        .cursor_pointer()
        .bg(if is_selected {
            muted_bg()
        } else {
            rgba(0x00000000)
        })
        .when(!is_selected, |element| {
            element.hover(|style| style.bg(muted_bg()))
        })
        .active(|style| style.bg(active_bg()))
}

/// Radio de 16 px: borde y punto interior cuando está elegido.
pub fn radio(is_selected: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.))
        .h(px(16.))
        .rounded_full()
        .border_1()
        .border_color(if is_selected { primary() } else { border() })
        .when(is_selected, |element| {
            element.child(div().w(px(8.)).h(px(8.)).rounded_full().bg(primary()))
        })
}

/// Chip de estado: color al 14 % de fondo y texto del mismo tono.
pub fn chip(text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .flex()
        .items_center()
        .h(px(22.))
        .px(px(8.))
        .rounded_full()
        .bg(color.opacity(0.14))
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(text.into())
}

/// Valor numérico compacto.
pub fn value_badge(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(px(32.))
        .px(px(10.))
        .rounded_md()
        .bg(muted_bg())
        .border_1()
        .border_color(border())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg())
        .child(text.into())
}

/// Contenedor del control segmentado.
pub fn segmented() -> Div {
    div()
        .flex()
        .flex_row()
        .gap(px(2.))
        .p(px(2.))
        .rounded_md()
        .bg(muted_bg())
        .border_1()
        .border_color(border())
}

/// Segmento de un control segmentado.
pub fn segment(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    is_selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .rounded_md()
        .cursor_pointer()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .bg(if is_selected {
            card_bg()
        } else {
            rgba(0x00000000)
        })
        .text_color(if is_selected { fg() } else { muted() })
        .border_1()
        .border_color(if is_selected {
            border()
        } else {
            rgba(0x00000000)
        })
        .when(!is_selected, |element| {
            element.hover(|style| style.bg(hover_bg()).text_color(fg()))
        })
        .active(|style| style.bg(active_bg()))
        .child(text.into())
}

/// Medidor de nivel con el umbral dibujado sobre la barra: la pista
/// recorta el relleno y la rayita va como hermana, a caballo de la
/// pista, para que nunca quede flotando ni recortada.
pub fn meter(fill: f32, threshold: f32, speaking: bool) -> Div {
    div()
        .relative()
        .w_full()
        .h(px(14.))
        .child(
            div()
                .absolute()
                .inset(px(0.))
                .my(px(3.))
                .rounded_full()
                .bg(muted_bg())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .bottom(px(0.))
                        .w(relative(fill.clamp(0., 1.)))
                        .rounded_full()
                        .bg(if speaking { success() } else { primary() }),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .w(px(3.))
                .ml(px(-1.5))
                .left(relative(threshold.clamp(0., 1.)))
                .rounded_full()
                .bg(warning()),
        )
}

/// Punto de estado.
pub fn status_dot(color: Rgba) -> Div {
    div().w(px(6.)).h(px(6.)).rounded_full().bg(color)
}

/// Fondo de chroma verde, pensado para `Chroma Key` en OBS.
pub fn chroma_green() -> Rgba {
    rgba(0x00b140ff)
}

/// Fondo de chroma azul, alternativa para ropa o pelo verde.
pub fn chroma_blue() -> Rgba {
    rgba(0x0044ffff)
}

/// Fondo de chroma magenta, alternativa para escenas azules.
pub fn chroma_magenta() -> Rgba {
    rgba(0xff2fd6ff)
}

/// Escenario oscuro neutro para previsualizar sin chroma.
pub fn stage_dark() -> Rgba {
    rgba(0x131316ff)
}

/// Panel flotante sobre el escenario: tarjeta casi opaca para que la
/// interfaz se lea sobre cualquier fondo, incluso transparente.
pub fn panel_float() -> Rgba {
    rgba(0x0c0c0ef2)
}

/// Línea de la rejilla del escenario, blanca al 14 %.
pub fn grid_line() -> Rgba {
    rgba(0xffffff24)
}

/// Botón de la barra lateral izquierda (icono + etiqueta).
///
/// `glyph` es una letra o símbolo ASCII para no depender de fuentes
/// de iconos; `active` lo resalta como en Veadotube Mini.
pub fn rail_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .w(px(56.))
        .py(px(7.))
        .rounded_md()
        .cursor_pointer()
        .bg(if active { hover_bg() } else { rgba(0x00000000) })
        .border_1()
        .border_color(if active { border() } else { rgba(0x00000000) })
        .hover(|style| style.bg(hover_bg()))
        .active(|style| style.bg(active_bg()))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(if active { fg() } else { muted() })
                .child(glyph.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(if active { fg() } else { faint() })
                .child(label.into()),
        )
}

/// Medidor vertical del panel: pista tenue, zona ámbar sobre el umbral,
/// relleno verde desde abajo y rombo ámbar en el umbral de apertura.
///
/// `fill` y `threshold` van en 0..=1 (0 abajo, 1 arriba). El rombo marca
/// el nivel al que la boca se abre; la vista lo arrastra para cambiar la
/// sensibilidad. `speaking` aclara el relleno al pasar el umbral.
pub fn settings_vertical_meter(fill: f32, threshold: f32, speaking: bool) -> Div {
    let fill = fill.clamp(0., 1.);
    let threshold = threshold.clamp(0., 1.);
    div()
        .relative()
        .w(px(14.))
        .h_full()
        .child(
            div()
                .absolute()
                .inset(px(0.))
                .rounded_full()
                .bg(settings_selected())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .top(px(0.))
                        .bottom(relative(threshold))
                        .bg(warning().opacity(0.16)),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .right(px(0.))
                        .bottom(px(0.))
                        .h(relative(fill))
                        .bg(if speaking { success() } else { chroma_green() }),
                ),
        )
        .child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .bottom(relative(threshold))
                .h(px(2.))
                .bg(warning()),
        )
        .child(
            div()
                .absolute()
                .left(px(-4.))
                .bottom(relative(threshold))
                .mb(px(-9.))
                .w(px(22.))
                .h(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .child(settings_icon("icons/diamond.svg", 18., warning())),
        )
}

/// Rejilla del escenario: líneas verticales y horizontales.
///
/// `columns` y `rows` son el número de celdas; las líneas se dibujan
/// encima del fondo sin capturar el ratón del avatar.
pub fn stage_grid(columns: usize, rows: usize) -> Div {
    let mut grid = div().absolute().top(px(0.)).left(px(0.)).w_full().h_full();
    for index in 1..columns {
        grid = grid.child(
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .left(relative(index as f32 / columns as f32))
                .w(px(1.))
                .bg(grid_line()),
        );
    }
    for index in 1..rows {
        grid = grid.child(
            div()
                .absolute()
                .left(px(0.))
                .right(px(0.))
                .top(relative(index as f32 / rows as f32))
                .h(px(1.))
                .bg(grid_line()),
        );
    }
    grid
}

/// Bloque de aviso descartable.
#[allow(dead_code)]
pub fn notice(message: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap_3()
        .p(px(12.))
        .bg(color.opacity(0.08))
        .border_t_1()
        .border_color(color.opacity(0.22))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(color)
                .child(message.into()),
        )
}

// ── Panel de ajustes (V1 Zinc) ─────────────────────────────────────
//
// Superficies translúcidas sobre el fondo del panel: el vidrio se logra
// con tarjetas y bordes, sin sombras. Los tokens globales de arriba
// siguen siendo los del menú, el medidor y la ayuda.

/// Fondo del panel de ajustes.
pub fn settings_panel() -> Rgba {
    rgba(0x09090bf2)
}

pub fn settings_panel_border() -> Rgba {
    rgba(0xffffff1a)
}

/// Tarjetas/grupos del panel.
pub fn settings_card() -> Rgba {
    rgba(0xffffff0a)
}

pub fn settings_card_border() -> Rgba {
    rgba(0xffffff17)
}

/// Separadores internos del panel.
pub fn settings_line() -> Rgba {
    rgba(0xffffff12)
}

pub fn settings_text() -> Rgba {
    rgb(0xfafafa)
}

pub fn settings_muted() -> Rgba {
    rgb(0xa1a1aa)
}

pub fn settings_faint() -> Rgba {
    rgb(0x71717a)
}

pub fn settings_accent() -> Rgba {
    rgb(0xfafafa)
}

pub fn settings_accent_ink() -> Rgba {
    rgb(0x18181b)
}

pub fn settings_ghost() -> Rgba {
    rgba(0xffffff0a)
}

pub fn settings_well() -> Rgba {
    rgba(0xffffff0b)
}

pub fn settings_selected() -> Rgba {
    rgba(0xffffff14)
}

pub fn settings_hover() -> Rgba {
    rgba(0xffffff0d)
}

pub fn settings_tile() -> Rgba {
    rgba(0xffffff0f)
}

pub fn settings_tile_border() -> Rgba {
    rgba(0xffffff1f)
}

pub fn settings_danger_bg() -> Rgba {
    rgba(0xf871710e)
}

pub fn settings_danger_border() -> Rgba {
    rgba(0xf8717147)
}

/// Icono Tabler teñido con `text_color` (los SVG usan `currentColor`).
pub fn settings_icon(path: &'static str, size: f32, color: Rgba) -> Svg {
    svg()
        .path(path)
        .w(px(size))
        .h(px(size))
        .flex_shrink_0()
        .text_color(color)
}

/// Pastilla de 28 px que enmarca el icono de cada grupo.
pub fn settings_icon_tile(path: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(28.))
        .h(px(28.))
        .rounded(px(8.))
        .bg(settings_tile())
        .border_1()
        .border_color(settings_tile_border())
        .child(settings_icon(path, 16., settings_text()))
}

/// Grupo desplegable: tarjeta de 12 px que contiene cabecera y cuerpo.
pub fn settings_group() -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(settings_card())
        .border_1()
        .border_color(settings_card_border())
        .overflow_hidden()
}

/// Cuerpo del grupo: aire uniforme y separador superior.
pub fn settings_group_body() -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .p(px(9.))
        .border_t_1()
        .border_color(settings_line())
}

/// Cabecera de 52 px: icono, título, resumen, punto opcional y chevron.
/// El clic va solo aquí, nunca en el cuerpo.
pub fn settings_group_header(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    title: impl Into<SharedString>,
    summary: impl Into<SharedString>,
    dot: Option<Rgba>,
    open: bool,
) -> Stateful<Div> {
    let chevron = if open {
        "icons/chevron-up.svg"
    } else {
        "icons/chevron-down.svg"
    };
    let mut summary_row = div().flex().flex_row().items_center().gap_1().min_w_0();
    if let Some(color) = dot {
        summary_row = summary_row.child(
            div()
                .flex_shrink_0()
                .w(px(5.))
                .h(px(5.))
                .rounded_full()
                .bg(color),
        );
    }
    summary_row = summary_row.child(
        div()
            .text_xs()
            .text_color(settings_faint())
            .truncate()
            .child(summary.into()),
    );
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(9.))
        .h(px(52.))
        .px(px(10.))
        .cursor_pointer()
        .hover(|style| style.bg(settings_hover()))
        .child(settings_icon_tile(icon_path))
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
                        .text_color(settings_text())
                        .child(title.into()),
                )
                .child(summary_row),
        )
        .child(settings_icon(chevron, 14., settings_faint()))
}

/// Rótulo de sub-bloque dentro de un grupo (Micrófono, Sensibilidad…).
pub fn settings_sub_label(icon_path: &'static str, text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_1()
        .child(settings_icon(icon_path, 12., settings_faint()))
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(settings_muted())
                .child(text.into()),
        )
}

/// Switch de 36×20 con knob de 16, en tonos del panel.
pub fn settings_switch(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .w(px(36.))
        .h(px(20.))
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .bg(if on {
            settings_accent()
        } else {
            rgba(0xffffff1a)
        })
        .border_1()
        .border_color(if on {
            settings_accent()
        } else {
            rgba(0xffffff1a)
        })
        .when(on, |element| element.child(div().flex_1()))
        .child(div().w(px(16.)).h(px(16.)).rounded_full().bg(if on {
            settings_accent_ink()
        } else {
            settings_muted()
        }))
}

/// Fila base de dispositivo/fondo: la vista añade radio, nombre y check.
pub fn settings_device_row(id: impl Into<ElementId>, selected: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .h(px(36.))
        .px(px(8.))
        .rounded(px(14.))
        .cursor_pointer()
        .bg(if selected {
            settings_selected()
        } else {
            rgba(0x00000000)
        })
        .when(!selected, |element| {
            element.hover(|style| style.bg(settings_hover()))
        })
}

/// Radio de 13 px para filas del panel.
pub fn settings_radio(selected: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(13.))
        .h(px(13.))
        .rounded_full()
        .border_1()
        .border_color(if selected {
            settings_accent()
        } else {
            settings_tile_border()
        })
        .when(selected, |element| {
            element.child(
                div()
                    .w(px(6.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(settings_accent()),
            )
        })
}

/// Check de 13 px a la derecha de la fila elegida.
pub fn settings_check(color: Rgba) -> Svg {
    settings_icon("icons/check.svg", 13., color)
}

/// Botón principal del panel: claro sobre oscuro, con icono opcional.
pub fn settings_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(30.))
        .px(px(10.))
        .rounded_full()
        .cursor_pointer()
        .bg(settings_accent())
        .border_1()
        .border_color(settings_accent())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(settings_accent_ink())
        .hover(|style| style.bg(primary_hover()).border_color(primary_hover()))
        .active(|style| style.bg(primary_active()).border_color(primary_active()));
    if let Some(path) = icon_path {
        button = button.child(settings_icon(path, 13., settings_accent_ink()));
    }
    button.child(text.into())
}

/// Botón fantasma del panel para acciones discretas.
pub fn settings_ghost_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(28.))
        .px(px(9.))
        .rounded(px(8.))
        .cursor_pointer()
        .bg(settings_ghost())
        .border_1()
        .border_color(settings_card_border())
        .text_xs()
        .text_color(settings_muted())
        .hover(|style| style.text_color(settings_text()))
        .active(|style| style.bg(settings_selected()));
    if let Some(path) = icon_path {
        button = button.child(settings_icon(path, 12., settings_muted()));
    }
    button.child(text.into())
}

/// Botón cuadrado de icono (pasos −/+).
pub fn settings_icon_button(id: impl Into<ElementId>, icon_path: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(30.))
        .h(px(30.))
        .rounded(px(8.))
        .cursor_pointer()
        .bg(settings_ghost())
        .border_1()
        .border_color(settings_card_border())
        .text_color(settings_muted())
        .hover(|style| style.text_color(settings_text()))
        .active(|style| style.bg(settings_selected()))
        .child(settings_icon(icon_path, 14., settings_muted()))
}

/// Botón de peligro a ancho completo (salir): borde y texto en rojo.
pub fn settings_danger_button(
    id: impl Into<ElementId>,
    icon_path: Option<&'static str>,
    text: impl Into<SharedString>,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .w_full()
        .h(px(34.))
        .rounded(px(10.))
        .cursor_pointer()
        .bg(rgba(0x00000000))
        .border_1()
        .border_color(settings_danger_border())
        .text_sm()
        .text_color(danger())
        .hover(|style| style.bg(settings_danger_bg()))
        .active(|style| style.bg(settings_danger_bg()));
    if let Some(path) = icon_path {
        button = button.child(settings_icon(path, 13., danger()));
    }
    button.child(text.into())
}

/// Contenedor del control segmentado.
pub fn settings_segmented() -> Div {
    div()
        .flex()
        .flex_row()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(10.))
        .bg(settings_ghost())
        .border_1()
        .border_color(settings_card_border())
}

/// Segmento del control segmentado.
pub fn settings_segment(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    selected: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .h(px(28.))
        .rounded(px(8.))
        .cursor_pointer()
        .bg(if selected {
            settings_accent()
        } else {
            rgba(0x00000000)
        })
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(if selected {
            settings_accent_ink()
        } else {
            settings_muted()
        })
        .when(!selected, |element| {
            element.hover(|style| style.text_color(settings_text()))
        })
        .active(|style| style.bg(settings_selected()))
        .child(text.into())
}

/// Medidor de nivel con el umbral dibujado sobre la barra: pista tenue,
/// relleno claro (o éxito al hablar) y rayita ámbar con punto arriba.
pub fn settings_meter(fill: f32, threshold: f32, speaking: bool) -> Div {
    div()
        .relative()
        .w_full()
        .h(px(14.))
        .child(
            div()
                .absolute()
                .inset(px(0.))
                .my(px(3.))
                .rounded_full()
                .bg(settings_selected())
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(px(0.))
                        .top(px(0.))
                        .bottom(px(0.))
                        .w(relative(fill.clamp(0., 1.)))
                        .rounded_full()
                        .bg(if speaking { success() } else { settings_text() }),
                ),
        )
        .child(
            div()
                .absolute()
                .top(px(0.))
                .bottom(px(0.))
                .w(px(2.))
                .ml(px(-1.))
                .left(relative(threshold.clamp(0., 1.)))
                .child(
                    div()
                        .absolute()
                        .top(px(0.))
                        .left(px(-2.))
                        .w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(warning()),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(0.))
                        .bottom(px(0.))
                        .left(px(2.))
                        .w(px(2.))
                        .rounded_full()
                        .bg(warning()),
                ),
        )
}

/// Valor numérico compacto del panel.
pub fn settings_value_badge(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_1()
        .h(px(30.))
        .rounded(px(9.))
        .bg(settings_ghost())
        .border_1()
        .border_color(settings_card_border())
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .text_color(settings_text())
        .child(text.into())
}

/// Separador de 1 px del panel.
pub fn settings_divider() -> Div {
    div().h(px(1.)).w_full().bg(settings_line())
}

/// Texto principal de un control del panel.
pub fn settings_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(settings_text())
        .child(text.into())
}

/// Texto de apoyo del panel.
pub fn settings_hint(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(settings_faint())
        .child(text.into())
}

/// Micro etiqueta en mayúsculas del panel.
pub fn settings_panel_label(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(settings_faint())
        .child(text.into().to_uppercase())
}

// ── Esquinas flotantes (V1 Zinc) ───────────────────────────────────
//
// Mismo vidrio que el panel de ajustes: fondo `settings_panel()`, borde
// `settings_panel_border()` y acento claro. La posición absoluta sigue en
// la vista; aquí solo va el estilo.

/// Marca "P" de 24 px: pastilla de acento como la del panel.
pub fn settings_brand() -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(24.))
        .h(px(24.))
        .rounded(px(8.))
        .bg(settings_accent())
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(settings_accent_ink())
        .child("P")
}

/// Número de paso de la ayuda: pastilla de acento de 24 px.
pub fn settings_step_number(text: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .w(px(24.))
        .h(px(24.))
        .rounded(px(8.))
        .bg(settings_accent())
        .text_xs()
        .font_weight(FontWeight::BOLD)
        .text_color(settings_accent_ink())
        .child(text.into())
}

/// Botón de esquina sobre el escenario: icono Tabler de 18 px + etiqueta.
///
/// Vive bajo el menú (izquierda, ocultar interfaz) o bajo el medidor
/// vertical (derecha, micrófono). El ancho lo fija la vista; `active`
/// solo resalta: el estado real lo dice el color del icono.
pub fn settings_corner_button(
    id: impl Into<ElementId>,
    icon_path: &'static str,
    label: impl Into<SharedString>,
    icon_color: Rgba,
    active: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1()
        .h(px(52.))
        .px(px(12.))
        .rounded(px(14.))
        .cursor_pointer()
        .bg(if active {
            settings_selected()
        } else {
            settings_panel()
        })
        .border_1()
        .border_color(if active {
            settings_card_border()
        } else {
            settings_panel_border()
        })
        .text_xs()
        .text_color(settings_text())
        .hover(|style| style.bg(settings_hover()))
        .active(|style| style.bg(settings_selected()))
        .child(settings_icon(icon_path, 18., icon_color))
        .child(label.into())
}
