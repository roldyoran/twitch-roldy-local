# Twitch Roldy Local — plan ODD

- **Resultado:** overlays de Twitch para OBS (chat, contador, mascotas y cuenta atrás) sin navegador: un solo proceso Rust + GPUI, una ventana transparente por widget, una sola conexión de red compartida y caché local de imágenes.
- **Estado:** fase 1 en `checking` aprobado por el usuario («funcionó, todo bien») — CI en verde (fmt, clippy, 11 tests, release). Fase 2 (chat) implementada: falta CI en verde, prueba humana en OBS y la medición de RAM (`docs/benchmarks.md`, pendiente desde la fase 1).
- **Fecha:** 2026-12-12 · **Proyecto:** `twitch-roldy-local` (réplica local de `twitch-roldy-ext.vercel.app`)
- **Convenciones:** las de `pngtuber-lite` — no se compila en local; verificación solo por GitHub Actions.

## Por qué

Cada fuente de navegador de OBS es un Chromium completo (~110 MB por widget). Con cuatro overlays se pagan ~440 MB para dibujar cuatro pastillas. La web no se arregla con ajustes: hay que sacar el render de CEF. `pngtuber-lite` mide en este mismo equipo 31–39 MB de RAM privada con la misma técnica (ventana GPUI transparente + OBS/WGC), así que la réplica local es el camino probado.

## Decisiones firmadas (2026-12-12)

| Decisión | Elegido | Descartado y por qué |
| --- | --- | --- |
| Modelo de captura | **Ventana por widget** en un solo proceso (título único por ventana, captura OBS independiente, paridad con la web) | Escenario único estilo Veadotube: una sola captura, pero se pierde mostrar/mover cada widget por escena |
| Ubicación | **Proyecto nuevo** `twitch-roldy-local/`, reusando patrones de pngtuber-lite | Extender pngtuber-lite: mezcla dos productos y tensiona su `AGENTS.md` |
| Alcance | **Incremental por fases**, cada una verificada en CI antes de seguir | Paridad completa de golpe: imposible de depurar sin compilar en local |
| Framework | **GPUI** (el de PNGTuber Lite) | egui (solo era una prueba de transparencia) y WebView/Electron (reintroducen CEF) |
| Canal de Twitch | **Uno solo** en la raíz del esquema, compartido | Uno por módulo como en la web: duplicaría conexión y polling |

## Mapa de fases

| Fase | Contenido | Salida y evidencia | Estado |
| --- | --- | --- | --- |
| 1 | Esqueleto (settings atómico v1 con los 4 módulos, ventanas overlay, OBS/WGC) + Cuenta atrás + Counter contra decapi.me | CI verde; artefacto probado por el usuario en OBS | **Hecha** (falta anotar RAM) |
| 2 | Chat completo | Parser puro con tests en verde + ventana `Roldy · Chat` en OBS | Pendiente |
| 3 | Pets | Sprites animados + reserva/liberación desde el chat, en OBS | Pendiente |
| 4 | Pulido | Presupuesto medido con los 4 widgets; diferencias restantes documentadas | Pendiente |

### Fase 1 (hecha)

- `features/settings`: esquema v1 con los defaults exactos de la web (los cuatro módulos desde el inicio, para no migrar después), escritura atómica, `sanitize()` con los rangos de la web.
- `features/countdown`: reloj puro (`format_clock`, deadline con redondeo hacia arriba) + tick en tarea GPUI que solo notifica al cambiar el segundo.
- `features/counter`: URL/parseo puros + hilo dueño con `ureq` a decapi.me (mismo patrón que el audio de PNGTuber Lite: duerme en `recv_timeout`, publica por canal acotado).
- Ventana de ajustes con **vista previa compartida** (`box_view`): lo que se previsualiza es lo que sale en OBS.
- Correcciones que dejó el CI, incorporadas: re-export de `box_view`, préstamo único de `cx` al abrir ventanas, let-chains en setters de color, `icon_color` sanitizado.

### Fase 2 (chat) — plan

1. **Parser IRC puro primero** (sin red ni GPUI), con tests: tags `@…`, `PRIVMSG` (usuario, display-name, color, emotes por rangos `start-end:id`, badges `set:id`), `CLEARCHAT` (usuario/tiempo/global), `CLEARMSG` (`target-msg-id`), mensajes de sistema y `/me` (ACTION). Es el equivalente al `vad.rs` de PNGTuber: se demuestra en `cargo test` antes de dibujar nada.
2. **Hilo dueño WebSocket** a `wss://irc-ws.chat.twitch.tv:443`, anónimo como la web (`justinfan…`, `CAP REQ :twitch.tv/tags twitch.tv/commands`, `JOIN #canal`, `PING`→`PONG`, reconexión con espera). Decisión pendiente y a justificar en `Cargo.toml`: cliente bloqueante (p. ej. `tungstenite` + TLS) en el hilo dueño — nada de tokio en la UI, mismo patrón que el Counter. El `Ping` del servidor debe responderse también si el hilo está ocupado descargando imágenes: la descarga de emotes/badges va en su propio camino (caché en disco servida por el hilo de red o un segundo hilo), nunca bloqueando el socket.
3. **Badges**: el gist que ya usa la web (`twitch-badges.json`) se descarga una vez, se cachea en `%APPDATA%\twitch-roldy-local\cache\badges.json` y las imágenes PNG van a la misma caché por URL. Fallback si el gist falla: los 5 badges semilla por defecto que trae la web.
4. **Emotes**: cada `emote_id` se descarga de `static-cdn.jtvnw.net/emoticons/v2/{id}/default/dark/3.0` una sola vez a disco y se decodifica con `Arc<Image>` compartida (patrón `avatar` de PNGTuber). Caché acotada: tope de archivos/tamaño con expulsión simple (los menos recientes) para que un chat masivo no crezca sin límite.
5. **Vista `Roldy · Chat`**: cada mensaje es una fila de segmentos (badges `img` + nombre coloreado + segmentos texto/emote) con `flex_wrap`; `max_messages`, timeout de mensajes, timestamps, animación de entrada (versión simple si GPUI no da para el «pop» de la web: fundido o nada, documentado). `CLEARCHAT`/`CLEARMSG` quitan filas del estado, no de la vista.
6. **Los comandos de chat ya quedan expuestos** como eventos al estado global: Pets (fase 3) los consumirá del mismo hilo sin segunda conexión.
7. Evidencia: tests del parser en verde en CI + prueba humana con chat real y medición de RAM (ver `docs/benchmarks.md`).

**Implementación de la fase 2 (2026-12-12):** crate elegido `tungstenite 0.28` bloqueante con `rustls-tls-webpki-roots` (mismo rustls que `ureq`, sin tokio); timeout de lectura de 1 s sobre el `TcpStream` del TLS para aplicar cambios de canal sin esperar tráfico, con reintento de `WouldBlock` (la propia librería lo documenta como reintentable). Segundo hilo de imágenes con caché acotada (500 archivos / 32 MB por subcarpeta, expulsión por antigüedad) para que una descarga nunca retrase el PONG. Los rangos de emotes de Twitch vienen en unidades UTF-16: se mapean a bytes por carácter (un emoji antes de un emote no desplaza el corte; hay test). La hora `HH:MM` sale de `GetLocalTime` en el shim Win32 (sin crate nueva de fechas). Grupo Chat con los 25 ajustes de la web (segmentados, ciclos −/+ para fuente/animación, steppers, switches y hex) y botón «Guardar canal» en el grupo Counter (escrito y guardado explícito de la cuenta, con aviso). Animación de entrada, `stroke` y máscara de desvanecido: sin equivalente en GPUI por ahora; se guardan y está documentado en el README. Los `sanitize()` del chat se alinearon a los rangos exactos de `parseChatConfig` (el formato del esquema v1 no cambia).

**Ajuste posterior a la prueba del usuario (2026-12-12):** el campo de la cuenta se movió a un botón fijo arriba a la derecha de la ventana de ajustes, siempre visible — es la única fuente del canal (`settings.channel` alimenta Counter y Chat; no hay otro canal en el código, verificado por grep). Y los emotes animados no se veían porque el decodificador aceptaba solo PNG y Twitch devuelve GIF/WebP en la misma URL 3.0: ahora se detecta el formato por firma (los GIF ya cacheados en disco se aprovechan, manda el contenido y no la extensión). Segunda vuelta: aun decodificados, el GIF quedaba congelado en el frame 1 porque la animación interna de GPUI solo avanza si la ventana está *enfocada por el sistema operativo* (`is_window_active` en gpui-pre) y una overlay capturada en OBS nunca lo está. Solución: la app trocea el GIF/WebP en frames (`AnimatedEmote`, con la crate `image` que ya usa GPUI), la vista elige frame por reloj desde `received_ms` y el ticker repinta a 50 ms únicamente si hay emotes animados visibles (overlay abierta o preview del grupo Chat abierta, marcada desde Ajustes).

### Fase 3 (pets) — plan

1. **Lógica pura de selección** con tests: generaciones permitidas (1–8), excluir legendarios requiere lista de IDs (decidir fuente: lista mínima embebida o JSON cacheado de PokeAPI; la web lo resuelve en cliente), semilla/azar inyectable para tests.
2. **Sprites**: prioridad GIF animado Gen V (`…/generation-v/black-white/animated/{id}.gif`) con fallback a PNG estático; GPUI reproduce GIF por frames (verificado en `gpui-pre 0.3.14`, `elements/img.rs`). Caché en disco igual que emotes — el GIF de un Pokémon se descarga una vez.
3. **Estado de mascotas** (puro, testeable): mapa usuario → mascota, comandos `!reservar`/`!liberar` del esquema, `release_after_min` como expiración evaluada por tick (no por polling), `max_pets`. La mascota por defecto (`mascot_id`) aparece siempre disponible.
4. **Vista `Roldy · Pets`**: fondo transparente a pantalla de la ventana; cada mascota camina con temporizador solo mientras haya mascotas visibles (sin pets, cero ticks); nombre con los ajustes del esquema (fuente pixel → «Press Start 2P» si está instalada, si no fallback).
5. Evidencia: tests de selección/reserva en verde + prueba humana reservando desde el chat real.

### Fase 4 (pulido)

- Persistir posición/tamaño de ventanas overlay (hoy OBS coloca la fuente; la app no recuerda bounds).
- Medir y anotar RAM/CPU con los 4 widgets (presupuesto en `docs/benchmarks.md`: privada ≤ 60 MB).
- Cerrar diferencias documentadas: contorno de texto, desenfoque y sombra (hoy se guardan y se ignoran), fuentes web exactas.

## Criterios de aceptación (por fase)

- **S1.** CI en verde: fmt, clippy `-D warnings`, tests, release con artefacto.
- **S2.** Cada widget se captura en OBS por separado (WGC + Client Area) sin Chroma Key.
- **S3.** La vista previa de ajustes y el overlay comparten `box_view` (sin segunda implementación del dibujo).
- **S4.** Ningún trabajo de red en el hilo de UI; RAM privada total ≤ 60 MB con todo abierto (medido, anotado en benchmarks).
- **S5.** Errores de red (decapi caído, WS cortado) visibles en ajustes sin matar la app ni perder el último valor.
- **S6.** `settings.json` v1 no cambia de esquema entre fases; los ajustes de Chat/Pets ya guardados desde la fase 1 funcionan tal cual.

## Fuera de alcance

Cuenta de Twitch con OAuth, enviar mensajes (solo lectura, como la web), alertas de follow/sub, sonidos, bandeja del sistema, atajos globales, updater, i18n, perfiles múltiples, empaquetar fuentes de la web en el binario (se resuelve por nombre al sistema).

## Riesgos abiertos

- **Crate de WebSocket (fase 2):** resuelto — `tungstenite 0.28` bloqueante + `rustls-tls-webpki-roots`; firmas contrastadas en el registry local (`connect`, `get_ref`, `Message`) porque este PC no compila.
- **Layout de texto con imágenes inline (chat):** `flex_wrap` con segmentos cortos puede romper palabras largas de otra manera que la web; aceptar y documentar la diferencia si aparece.
- **Gist de badges:** fuente externa sin versionado; si cambia el formato, el fallback semilla mantiene los 5 badges básicos.
- **decapi.me:** si cae, el Counter conserva el último número y muestra el error (ya implementado en fase 1).
