# Fases del proyecto

Plan de construcción de Twitch Roldy Local (réplica sin navegador de
[twitch-roldy-ext.vercel.app](https://twitch-roldy-ext.vercel.app)).
El detalle técnico y las decisiones están en
[`odd/tasks/2026-12-12-twitch-roldy-local.md`](odd/tasks/2026-12-12-twitch-roldy-local.md).

Regla de todas las fases: no se compila en local; una fase no se da por
buena hasta que el CI de GitHub Actions está en verde (fmt, clippy,
tests, release) y la prueba en OBS funciona.

---

## Fase 1 — Esqueleto + Cuenta atrás + Counter ✅ Hecha

- [x] Proyecto nuevo `twitch-roldy-local` (Rust + GPUI, estructura de pngtuber-lite)
- [x] `settings.json` atómico (esquema v1) con los ajustes de los 4 módulos de la web
- [x] Ventana de ajustes con grupos y vista previa en vivo (misma `box_view` que el overlay)
- [x] Ventana overlay transparente «Roldy · Cuenta atrás» (arranca al abrirse)
- [x] Ventana overlay transparente «Roldy · Counter» (hilo dueño contra decapi.me)
- [x] Captura en OBS lista (WGC + Client Area, sin Chroma Key)
- [x] 11 tests de lógica pura en verde · CI release con artefacto

Pendiente menor: anotar la medición de RAM en `docs/benchmarks.md`.

## Fase 2 — Chat ⏳ Implementada (pendiente CI + prueba en OBS)

Objetivo: ventana «Roldy · Chat» con el chat real de Twitch, sin navegador.

- [x] Parser IRC puro con tests: tags, `PRIVMSG`, emotes por rangos (UTF-16→bytes), badges, `CLEARCHAT`/`CLEARMSG`, `/me`
- [x] Hilo dueño WebSocket a `wss://irc-ws.chat.twitch.tv:443` (anónimo, una sola conexión compartida; `tungstenite` bloqueante + rustls, sin tokio)
- [x] Badges: descarga del gist de la web + caché local en disco (con fallback semilla)
- [x] Emotes: descarga una sola vez por `emote_id` a caché local acotada (hilo de imágenes separado: nunca bloquea el PONG)
- [x] Vista del chat: filas con badges, nombre coloreado, emotes inline, timestamps, `max_messages`
- [x] Comandos del chat expuestos como eventos (los usará la Fase 3)
- [x] Botón «Guardar canal» siempre visible arriba a la derecha de la ventana de ajustes: escribe la cuenta de Twitch, la valida y la persiste con aviso (además del auto-guardado al escribir). Es la única fuente del canal para Counter, Chat y Pets.
- [x] Emotes animados: el CDN de Twitch devuelve GIF/WebP en la misma URL 3.0; se decodifican los frames (`AnimatedEmote`) y la vista los elige por reloj — la animación interna de GPUI solo corre con la ventana enfocada y una overlay en OBS nunca lo está. El ticker duerme hasta el próximo cambio de frame (CPU medida 4,6 % antes de esta optimización; re-medir)
- [ ] Prueba humana en OBS con chat real + medición de RAM
- [ ] Animación de entrada y sombra de texto: sin equivalente en GPUI por ahora (se guardan; documentado en el README)

## Fase 3 — Pets ⏳ Pendiente

Objetivo: ventana «Roldy · Pets» con mascotas Pokémon animadas que caminan por la pantalla.

- [ ] Selección pura con tests: generaciones permitidas (1–8), excluir legendarios, azar con semilla inyectable
- [ ] Sprites: GIF animado Gen V con fallback a PNG, caché local (una descarga por Pokémon)
- [ ] Estado de mascotas: reservar/liberar con `!reservar`/`!liberar`, expiración `release_after_min`, tope `max_pets`
- [ ] Mascota por defecto siempre disponible (fuente y nombre del esquema)
- [ ] Vista con movimiento (temporizador solo mientras haya mascotas visibles)
- [ ] Prueba humana reservando desde el chat real

## Fase 4 — Pulido y medición final ⏳ Pendiente

- [ ] Medir RAM/CPU con los 4 widgets abiertos y anotarlo en `docs/benchmarks.md` (objetivo: ≤ 60 MB privada)
- [ ] Persistir posición/tamaño de las ventanas overlay
- [ ] Cerrar diferencias con la web que GPUI no cubre: contorno de texto, desenfoque, sombra (documentadas en el README)
- [ ] Revisión final de paridad de ajustes módulo por módulo
