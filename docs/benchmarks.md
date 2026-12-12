# Benchmarks

> **Estado:** pendiente la primera medición. El protocolo es el mismo que
> el de `pngtuber-lite/docs/benchmarks.md`, del que se hereda la línea base
> del piso de GPUI en Windows.

## Presupuesto

| Métrica | Límite | Cómo se mide |
| --- | --- | --- |
| RAM privada (4 widgets) | ≤ 60 MB | `PrivateMemorySize64` |
| Working set (4 widgets) | ≤ 90 MB | `WorkingSet64` |
| CPU en reposo (60 s) | ≤ 1,5 % de un núcleo | delta de `TotalProcessorTime` |
| CPU con chat activo | ≤ 3 % de un núcleo | ídem, con chat en movimiento |
| Arranque | < 600 ms | `Measure-Command` hasta ventana visible |
| Binario | ≤ 18 MB | `target/release/twitch-roldy-local.exe` |

Referencia a batir: una fuente de navegador de OBS ≈ 110 MB **cada una**.
Con cuatro fuentes son ~440 MB; aquí el objetivo es que el proceso completo
(no por widget) quepa en 60 MB privados.

## Línea base conocida (heredada de pngtuber-lite)

| Métrica | Valor |
| --- | --- |
| Working set | 47–57 MB |
| Memoria privada | 31–39 MB |
| CPU en reposo | 1,20–1,41 % de un núcleo |

El piso lo marca el hilo de VSync de GPUI en Windows (`DwmFlush()` +
`RedrawWindow(RDWM_INVALIDATE)` en cada refresco, para todas las ventanas
visibles del proceso). Es coste por proceso, no por ventana: añadir
overlays al mismo proceso es mucho más barato que añadir fuentes CEF.

## Protocolo

Descarga el `.exe` del artefacto del CI, colócalo en una carpeta propia y
ejecuta en PowerShell:

```powershell
# RAM + hilos (con los overlays abiertos y visibles)
$p = Start-Process .\twitch-roldy-local.exe -PassThru
Start-Sleep 5; $p.Refresh()
"WS $([math]::Round($p.WorkingSet64/1MB,1)) MB | Priv $([math]::Round($p.PrivateMemorySize64/1MB,1)) MB | Hilos $($p.Threads.Count)"

# CPU en reposo (60 s)
$p.Refresh(); $c1 = $p.TotalProcessorTime.TotalMilliseconds
Start-Sleep 60; $p.Refresh(); $c2 = $p.TotalProcessorTime.TotalMilliseconds
"CPU % de un núcleo: $([math]::Round(($c2-$c1)/60000*100,3))"
```

Mide en tres escenarios y anota cada registro aquí con fecha, versión y
comando: (1) solo ajustes, (2) ajustes + Counter + Cuenta atrás, (3) todo
lo disponible en la fase vigente.

## Registro

| Fecha | Versión | Escenario | WS | Privada | CPU | Notas |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-12-12 | `968a4c3` | Chat con emotes animados (OBS) | — | 38,6 MB | 4,6 % (picos 6 %) | Task Manager (usuario). Era el repintado fijo a 50 ms del ticker + re-parseo de segmentos por render; optimizado en el commit siguiente, falta re-medir |
| — | — | pendiente de primera medición | — | — | — | Fase 1 construida; falta descargar el artefacto y medir |
