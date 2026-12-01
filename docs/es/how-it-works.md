# Cómo funciona

## Piezas

```
macOS                         Windows y Linux                      GNOME
Source/macOS/                 Source/Desktop/crates/ceibo-core     Extensions/GNOME/
  app nativa en Swift           lógica pura y comando ffmpeg         indicador en la barra superior
  (barra de menú, Ajustes,    Source/Desktop/crates/ceibo-app      (ejecuta `ceibo-app record`)
   grabación)                   bandeja + Ajustes (Tauri 2)
```

- **macOS** es una app nativa en Swift: la barra de menú es AppKit, la ventana de Ajustes es SwiftUI y la grabación usa ScreenCaptureKit.
- **Windows y Linux** comparten un núcleo en Rust (ajustes, presets, reglas de avisos, carpeta de destino y armado del comando `ffmpeg`). Encima hay una app de bandeja con Tauri 2 (`ceibo-app`) que usa la misma ventana de Ajustes del diseño.
- **GNOME** suma una extensión que dibuja el indicador en la barra superior y le delega la grabación a `ceibo-app record`.

## Captura por sistema

| Sistema | Cómo captura | Audio del sistema | Micrófono |
| --- | --- | --- | --- |
| macOS 15+ | ScreenCaptureKit y su grabador de archivos: pantalla completa o una app, y escribe el MP4 con el audio. | Sí, sin drivers | Sí |
| Linux (X11) | `ffmpeg` con `x11grab`; una ventana con `-window_id`. | Sí, la fuente monitor de PulseAudio o PipeWire | Sí, `default` |
| Windows | `ffmpeg` con `gdigrab`. | Sí (WASAPI loopback; si no se puede abrir, graba sin él y avisa) | Sí, `dshow`: el primer dispositivo que lista `ffmpeg`, o el de `CEIBO_MIC_DEVICE` |

En Windows y Linux la codificación es H.264 (`libx264`, `veryfast`, `crf 23`) o HEVC (`libx265`, `crf 28`), siempre `yuv420p`, con audio AAC y el MP4 **fragmentado**, de modo que una detención brusca deje un archivo reproducible. Para detener, la app le escribe `q` a `ffmpeg` y espera hasta 10 segundos; si no termina, lo cierra a la fuerza.

La resolución se limita manteniendo la proporción y sin agrandar nunca la imagen, y siempre en números pares.

## Qué pasa al grabar y detener

1. Se arma el plan de grabación con los ajustes guardados.
2. Se guarda el último destino elegido solo cuando la grabación arrancó bien.
3. Mientras graba, un temporizador de 30 segundos revisa el espacio libre y el tamaño del archivo para los avisos, una sola vez por grabación.
4. Al detener, el estado pasa por **Guardando** hasta que `ffmpeg` cierra el archivo; recién entonces vuelve a reposo y llega el aviso de guardado. Un `ffmpeg` que falla al arrancar se informa como error, no como grabación guardada.

En macOS la ventana de Ajustes se excluye de la captura de pantalla completa para que no salga en el video.

## Dónde se guardan los datos

| Qué | macOS | Windows y Linux |
| --- | --- | --- |
| Ajustes | preferencias del sistema, dominio `dev.fcireza.ceibo` (`~/Library/Preferences/dev.fcireza.ceibo.plist`) | `ceibo/settings.json` en la carpeta de configuración: `~/.config` en Linux, `%APPDATA%` en Windows (se puede cambiar con `CEIBO_SETTINGS_PATH`) |
| Videos | `~/Movies/Grabaciones` o la carpeta elegida | `Grabaciones` dentro de la carpeta de Videos |

Los valores guardados son los de la tabla de [Ajustes](settings.md), más el último destino elegido. Un archivo de ajustes ilegible o con valores inválidos no rompe nada: cada campo vuelve a su valor por defecto.

## Privacidad

Todo ocurre en tu equipo. Ceibo Cap no sube nada, no pide cuentas y no tiene telemetría. Solo pide el permiso de grabación de pantalla y, si activás el micrófono, el de micrófono; en macOS también pide enviar notificaciones.

## Identificadores que conviene conocer

| Qué | Valor |
| --- | --- |
| Identificador de la app de macOS | `dev.fcireza.ceibo` |
| Extensión de GNOME | `ceibo@fcireza.github.io` |
| App de macOS | `CeiboCap.app` |
| Binarios de Windows y Linux | `ceibo-app` (bandeja y subcomandos sin ventana) |
