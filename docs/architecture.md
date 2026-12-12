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
| `shared/ui` | tokens y piezas visuales | conocer features |

## Ventanas

- **Ajustes** (`Twitch Roldy Local`, opaca): panel + vista previa. La X
  cierra toda la app.
- **Cuenta atrás** (`Roldy · Cuenta atrás`, transparente): abrirla la pone
  en marcha si no lo está o ya terminó (paridad con la web). Cerrarla con la
  X o desde ajustes la quita; el temporizador se conserva.
- **Counter** (`Roldy · Counter`, transparente).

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
```

- El hilo del Counter nunca toca GPUI; la UI nunca toca la red.
- En fase 2, el chat seguirá el mismo patrón: un hilo dueño con el
  WebSocket (bloqueante) alimentando el mismo canal de eventos, compartido
  con Pets.
- El ticker de la cuenta atrás duerme 500 ms sin temporizador en marcha y
  200 ms corriendo, y solo notifica si el segundo dibujado cambió.

## Persistencia

```text
%APPDATA%\twitch-roldy-local\
└── settings.json      esquema v1 (canal + countdown + counter + chat + pets)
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
