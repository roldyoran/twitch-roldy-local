# Arquitectura

Monolito modular por features, con la misma forma que `pngtuber-lite`
(que a su vez sigue a `gentle-shell-gpui`): estado en `app`, plataforma en
`win32`, vista por feature, lógica pura junto a su módulo.

## Componentes

| Pieza | Responsabilidad | No hace |
| --- | --- | --- |
| `src/main.rs` | `application().run`, rutas, ajustes y apertura de la ventana de ajustes | lógica de producto |
| `src/app.rs` | `AppState`: ajustes, espectadores, temporizador, handles de ventanas; bomba canal → lotes con una sola `notify`; ticker de la cuenta atrás | dibujar, tocar red ni Win32 |
| `src/window.rs` | `WindowOptions` de ajustes y de cada overlay (título único, `prepare_capture`) | controles |
| `src/win32.rs` | `unsafe` aislado: icono y preparación para OBS/WGC | reglas de negocio |
| `features/settings` | esquema v1 completo (4 módulos), rutas, escritura atómica y la ventana de ajustes con vista previa | abrir ventanas overlay |
| `features/countdown` | formato de reloj y deadline puros con tests; `box_view` compartida | red |
| `features/counter` | URL y parseo puros; **hilo dueño** con polling a decapi.me | tocar GPUI |
| `features/chat` | parser IRC, badges y segmentos puro con tests; **hilo dueño** WebSocket (una conexión) + **hilo de imágenes** (gist de badges y PNG a caché acotada en disco); `box_view` compartida | tocar GPUI desde los hilos (mandan bytes; decodifica la UI) |
| `shared/ui` | tokens y piezas visuales | conocer features |

## Ventanas

- **Ajustes** (`Twitch Roldy Local`, opaca): panel + vista previa. La X
  cierra toda la app. La cuenta de Twitch vive en un botón fijo arriba a
  la derecha (siempre visible, fuera del scroll de grupos): es el mismo
  `channel_input` y la única fuente del canal — `settings.channel`
  alimenta el polling del Counter y el WebSocket del chat/Pets.
- **Cuenta atrás** (`Roldy · Cuenta atrás`, transparente): abrirla la pone
  en marcha si no lo está o ya terminó (paridad con la web). Cerrarla con la
  X o desde ajustes la quita; el temporizador se conserva.
- **Counter** (`Roldy · Counter`, transparente).
- **Chat** (`Roldy · Chat`, transparente, ancho inicial del ajuste `width`):
  anclado abajo como el overlay web (`column-reverse`); con el grupo Chat
  abierto en ajustes, la vista previa ocupa el escenario.

La vista previa y la ventana overlay usan el mismo `box_view` del feature:
no hay dos implementaciones del dibujo.

## Hilos

```text
Hilo principal (GPUI)
  ajustes + overlays
        ▲
        │ async-channel acotado (8) — solo cambios del contador
        │
Tarea GPUI ── recv().await ── AppState::on_counter_event → notify por lotes
        ▲
        │
Hilo dueño del Counter ── dormido en recv_timeout(intervalo)
        │  Apply(config) despierta al instante y consulta
        ▼
  ureq GET → decapi.me/twitch/viewercount/{canal}

Tarea GPUI (ticker) ── timer 200/500 ms ── AppState::tick_countdown → notify
        solo cuando cambia el segundo mostrado
        └── mismo ticker: expire_chat (message_timeout, 0 = fijo)

Hilo dueño del Chat ── tungstenite bloqueante (timeout de lectura 1 s para
        │                aplicar cambios de canal en canales quietos)
        │  PING→PONG en el acto · reconexión 5 s interrumpible por canal nuevo
        ▼  PRIVMSG/CLEARCHAT/CLEARMSG ya parseados
Hilo de imágenes ── pide emotes/badges, descarga una vez a cache/ (tope
        │            500 archivos / 32 MB por subcarpeta, expulsa los antiguos)
        ▼  PNG en bytes

Tarea GPUI ── async-channel (256) ── AppState::on_chat_event (recorta,
             decodifica PNG una vez, deduplica) → notify por lotes
```

- El hilo de imágenes va separado del WebSocket a propósito: una
  descarga lenta nunca retrasa el PONG. Los hilos mandan bytes; la UI
  decodifica (`decode_image` para badges; `decode_emote` trocea los
  GIF/WebP animados en `RenderImage` de GPUI por frame, con la crate
  `image` — el mismo camino que GPUI usa por dentro, sin re-codificar).
- Los emotes animados no usan la animación interna de GPUI (exige la
  ventana enfocada por el SO y una overlay en OBS nunca lo está): la
  vista elige el frame por reloj desde `received_ms`, los segmentos de
  cada mensaje se precomputan una sola vez al recibirlo, y el ticker
  duerme hasta el próximo cambio de frame de los animados visibles
  (overlay abierta o preview del grupo Chat), repintando solo si el
  sello de frames cambió — nada de cadencia fija de repintado.

- El hilo del Counter nunca toca GPUI; la UI nunca toca la red.
- El chat sigue el mismo patrón desde la fase 2: un hilo dueño con el
  WebSocket bloqueante (`tungstenite`, mismo rustls que `ureq`) y un
  segundo hilo para las imágenes, ambos publicando al canal de eventos
  del chat. La conexión es única y la fase 3 (Pets) consumirá los mismos
  eventos sin abrir otra.
- El ticker de la cuenta atrás duerme 500 ms sin temporizador en marcha y
  200 ms corriendo, y solo notifica si el segundo dibujado cambió.

## Persistencia

```text
%APPDATA%\twitch-roldy-local\
├── settings.json      esquema v1 (canal + countdown + counter + chat + pets)
└── cache\             (fase 2: una descarga por imagen, tope por subcarpeta)
    ├── badges.json        gist de badges (mapa set→versión→URL)
    ├── badges\*.png      insignias por set-version
    └── emotes\*.png      emotes por id
```

- JSON corrupto o `schema_version != 1` → valores por defecto de la web.
- Escritura en `settings.json.tmp` + `fs::rename` (en Windows reemplaza).
- El esquema incluye Chat y Pets desde la fase 1 para no migrar después.
- La posición/tamaño de las ventanas overlay no se persiste todavía: OBS
  coloca cada fuente en la escena, no la app.

## Flujo de datos

```mermaid
flowchart LR
    Decapi["decapi.me"] -->|GET text plano| Owner["Hilo dueño Counter"]
    Owner -->|async-channel| Pump["AppState.on_counter_event"]
    Pump -->|notify| Views["ajustes (previa) + overlay Counter"]
    Clock["reloj del sistema"] --> Tick["ticker → tick_countdown"]
    Tick -->|notify al cambiar el segundo| Views2["ajustes + overlay Countdown"]
    Views --> Box1["counter::box_view"]
    Views2 --> Box2["countdown::box_view"]
    Twitch["Twitch IRC (WS)"] -->|PRIVMSG ya parseado| Owner2["Hilo dueño Chat"]
    Owner2 -->|async-channel (256)| Pump2["AppState.on_chat_event"]
    Owner2 -->|pide emote/badge| Img["Hilo de imágenes (caché en disco)"]
    Img -->|PNG en bytes| Pump2
    Pump2 -->|notify por lotes| Views3["ajustes (previa) + overlay Chat"]
    Views3 --> Box3["chat::box_view"]
```

## Reglas de dependencia

1. La lógica pura (`countdown/mod.rs` sin vista, parseos de `counter`,
   `settings/mod.rs`) no depende de GPUI.
2. El hilo dueño depende de `ureq`/red, nunca de GPUI.
3. Las vistas dependen de `AppState` y `shared`; nunca al revés.
4. `shared` no conoce ningún feature. `rgba_of` vive en `countdown::view`
   (fase 1) y se moverá a `shared` cuando un tercer consumidor lo necesite.
5. `unsafe` solo en `win32.rs` (plataforma) y aislado por función.
6. Los tipos se quedan privados salvo que crucen una frontera real.
