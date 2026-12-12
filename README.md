<p align="center"><img src="assets/icon.svg" width="96" height="96" alt="Icono de Twitch Roldy Local"></p>

# Twitch Roldy Local

[![Build](https://github.com/roldyoran/twitch-roldy-local/actions/workflows/build.yml/badge.svg)](https://github.com/roldyoran/twitch-roldy-local/actions/workflows/build.yml)

Réplica **local y sin navegador** de
[Twitch Roldy Ext](https://twitch-roldy-ext.vercel.app): los mismos overlays
para OBS (chat, contador de espectadores, mascotas y cuenta atrás), pero
como ventanas transparentes de una sola aplicación Rust + GPUI.

El motivo es la RAM: cada fuente de navegador de OBS es un Chromium completo
(~110 MB por widget solo para dibujar una pastilla). Aquí todos los widgets
viven en **un solo proceso**, comparten **una sola conexión** a Twitch y una
**caché local** de imágenes. El proyecto hermano
[`pngtuber-lite`](../pngtuber-lite) mide 30–39 MB de RAM privada en este
mismo equipo; el presupuesto de este proyecto está en
[`docs/benchmarks.md`](docs/benchmarks.md).

**Estado: Fase 2 implementada** — Cuenta atrás, Counter y Chat funcionales
(pendiente: CI en verde y prueba humana en OBS). El esquema de ajustes ya
incluye Pets con los valores de la web, para que la fase 3 no cambie el
formato.

## Instalación

Este repositorio **no se compila en local**: el único verificador es GitHub
Actions.

1. Haz push a `main` (o lanza el workflow `Build` a mano).
2. Abre la pestaña **Actions → Build → último run → Artifacts**.
3. Descarga `twitch-roldy-local-windows-x86_64` y descomprime
   `twitch-roldy-local.exe`.

> `cargo build --release` ya produce el binario final. El `.exe` usa el
> subsistema de Windows: al abrirlo **no** aparece una ventana de consola.

## Uso (Fases 1–2)

La app abre la ventana de ajustes: a la izquierda el panel de grupos y a la
derecha la vista previa en vivo, tal y como salen en OBS. Con el grupo
**Chat** abierto, la vista previa es la caja del chat (mensajes reales, o
los 8 ejemplos de la web si todavía no llegó ninguno).

1. En el botón de la cuenta de Twitch, **siempre visible arriba a la
   derecha**, escribe tu cuenta y pulsa **«Guardar canal»** (un canal
   válido también se aplica solo al escribir). Ese único canal es al que
   se conecta todo: el contador (`decapi.me`, cada `refreshSec` de
   10–120 s), el chat (`irc-ws.chat.twitch.tv`) y, en la fase 3, las
   mascotas.
2. En **Counter**, **Cuenta atrás** o **Chat**, pulsa **«Abrir ventana»**.
   La ventana de la cuenta atrás además **empieza a correr** al abrirse,
   igual que la fuente de navegador al hacerse visible.
3. Ajusta colores (`#RRGGBB`), tamaños, opacidad, radios e interruptores.
   Todo se guarda solo en `%APPDATA%\twitch-roldy-local\settings.json`;
   los badges y emotes del chat se descargan una sola vez a
   `%APPDATA%\twitch-roldy-local\cache\`.
4. En la cuenta atrás, **Reiniciar** vuelve a empezar desde los minutos
   configurados; cambiar los minutos en marcha también reinicia.

## Captura en OBS

Cada widget es una ventana con título único. En OBS:

1. Añade una fuente **Captura de ventana**.
2. Método **Windows 10 (1903 y posteriores)** (WGC).
3. Ventana: **«Roldy · Counter»**, **«Roldy · Cuenta atrás»** o
   **«Roldy · Chat»**, marcando **Client Area** (recorta la barra de
   título: solo sale la pastilla).
4. No hace falta filtro Chroma Key: el fondo es transparente de verdad.
5. Recorta la fuente si quieres encuadrar solo la pastilla.

> Si captures la ventana mientras está minimizada, OBS puede mostrarla en
> negro: mantenla restaurada (detrás del juego no pasa nada).

## Diferencias con la web

- **Contorno del número** (`showOutline`/`outlineColor` del Counter): GPUI
  no dibuja trazo de texto. El ajuste se guarda, pero no se replica por
  ahora.
- **Desenfoque y sombra** del fondo (Counter y Cuenta atrás): sin
  equivalente directo en GPUI; se guardan y se ignoran al dibujar.
- **Chat: animación de entrada, sombra de texto (`stroke`) y máscara de
  desvanecido superior**: tampoco tienen equivalente directo en GPUI por
  ahora; los ajustes se guardan igual y los mensajes aparecen sin animar.
- **Chat: palabras larguísimas** (URLs sin espacios) pueden desbordar la
  tarjeta en vez de partirse como en la web.
- **Fuentes**: la web carga Inter, Fira Code, Press Start 2P, etc. En local
  se piden por nombre al sistema (Arial, Consolas, Cascadia Code…); si no
  están instaladas, DirectWrite usa un fallback. Los identificadores del
  esquema son los mismos de la web.
- **Identificadores de fuente desconocidos** caen a Segoe UI.

## Fases

| Fase | Contenido | Estado |
| --- | --- | --- |
| 1 | Esqueleto (settings atómico, ventanas overlay, OBS/WGC) + Cuenta atrás + Counter | **Hecha** |
| 2 | Chat: hilo dueño WebSocket a `irc-ws.chat.twitch.tv`, parser IRC puro con tests, badges/emotes con caché local | Implementada (pendiente CI + prueba en OBS) |
| 3 | Pets: sprites animados de PokeAPI con caché, comandos de reserva compartiendo el WebSocket del chat | Pendiente |

## Estructura

```text
src/
├── main.rs          arranque: abre la ventana de ajustes
├── app.rs           AppState + bombas de eventos (Counter y Chat) + ticker
├── window.rs        ventana de ajustes y overlay por widget (título único)
├── win32.rs         shim aislado: icono, prepare_capture para OBS/WGC, hora local
├── shared/ui.rs     tokens y controles propios (compartido con pngtuber-lite)
└── features/
    ├── settings/    esquema v1 (los 4 módulos) y ventana de ajustes
    ├── countdown/   reloj puro (formato, deadline) + vista overlay
    ├── counter/     URL/parseo puros + hilo dueño decapi.me + vista overlay
    └── chat/        parser IRC/badges puros + hilo dueño WebSocket + hilo de imágenes con caché + vista overlay
```

## Documentación

- `docs/architecture.md`: módulos, hilos y flujo de datos.
- `docs/benchmarks.md`: presupuesto de RAM/CPU y cómo medirlo.

## Licencia

MIT — ver [LICENSE](LICENSE).
