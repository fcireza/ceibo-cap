<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, grabador de pantalla de un clic" width="760"></p>

Español | [English](README.en.md)

**Un clic y graba.** **Ceibo Cap** (Ceibo Capture) vive en la barra de menú (o en la bandeja) y graba tu pantalla completa o una sola app, con el audio del sistema, tu micrófono o ninguno. Sin cuentas, sin nube, sin ventanas de más: los videos quedan en tu carpeta de Videos.

<p align="center">
  <img src="https://img.shields.io/badge/macOS-15%2B-1A1218?labelColor=1A1218&color=EC3A22&style=for-the-badge" alt="macOS 15+">
  <img src="https://img.shields.io/badge/Windows-11-1A1218?labelColor=1A1218&color=FF7A3A&style=for-the-badge" alt="Windows 11">
  <img src="https://img.shields.io/badge/Linux-X11%20%C2%B7%20GNOME-1A1218?labelColor=1A1218&color=B8161C&style=for-the-badge" alt="Linux X11 y GNOME">
  <img src="https://img.shields.io/badge/sin%20cuentas%20%C2%B7%20sin%20nube-1A1218?labelColor=1A1218&color=8E8E93&style=for-the-badge" alt="Sin cuentas, sin nube">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Swift-macOS-1A1218?labelColor=1A1218&color=F05138&style=flat-square" alt="Swift">
  <img src="https://img.shields.io/badge/Rust-Windows%20%C2%B7%20Linux-1A1218?labelColor=1A1218&color=DEA584&style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-2-1A1218?labelColor=1A1218&color=24C8DB&style=flat-square" alt="Tauri 2">
  <img src="https://img.shields.io/badge/ScreenCaptureKit-%C2%B7-1A1218?labelColor=1A1218&color=0A84FF&style=flat-square" alt="ScreenCaptureKit">
</p>

<p align="center">
  <a href="https://github.com/Gentleman-Programming/gentle-ai"><img src="https://raw.githubusercontent.com/Gentleman-Programming/gentle-ai/main/docs/assets/brand/built-with-gentle-ai.png" height="64" alt="Built with Gentle-AI"></a>
</p>

## Documentación

- [Índice](docs/es/README.md): punto de partida de la documentación en español.
- [Instalación](docs/es/install.md): macOS, Windows, Linux y GNOME; actualizar y quitar.
- [Uso](docs/es/usage.md): grabar, el menú, los atajos y dónde quedan los videos.
- [Ajustes](docs/es/settings.md): cada ajuste, los presets y los valores por defecto.
- [Línea de comandos](docs/es/cli.md): el comando `ceibo` de Windows y Linux.
- [Cómo funciona](docs/es/how-it-works.md): arquitectura, captura por sistema, datos y privacidad.
- [Solución de problemas](docs/es/troubleshooting.md): síntomas, causas y soluciones.
- [Desarrollo](docs/es/development.md): compilar, probar, CI, releases, marca y diseño.
- [Lanzar una versión](docs/RELEASING.md), [Linux y Windows](docs/PLATFORMS.md), [Extensión de GNOME](gnome-extension/README.md), [Diseño](design/ceibo-cap/README.md) y [Seguridad](SECURITY.md).

## Cómo se usa

1. **Clic en el ícono** de la barra: empieza a grabar. Otro clic: se detiene y te avisa dónde quedó el archivo.
2. **Clic derecho** (o el menú en Linux): elegís pantalla completa o una app, activás el audio del sistema o el micrófono, y abrís **Ajustes…**.
3. El ícono te dice el estado de un vistazo: **gris** cuando no graba; **a color con un punto rojo** y el cronómetro cuando graba.

<p align="center">
  <img src="brand/png/menubar-idle@2x.png" alt="Ceibo Cap en reposo, gris" height="48">
  &nbsp;&nbsp;➜&nbsp;&nbsp;
  <img src="brand/png/menubar-recording@2x.png" alt="Ceibo Cap grabando, a color con punto rojo" height="48">
</p>

| Acción | macOS | Windows | Linux / GNOME |
| --- | --- | --- | --- |
| Grabar o detener | clic en el ícono | clic en el ícono | clic en el ícono (extensión) o primer ítem del menú |
| Menú | clic derecho | clic derecho | clic derecho (extensión) o clic |
| Atajo global | ⌥⌘R | Ctrl+Alt+R | Ctrl+Alt+R |
| Ajustes | menú → Ajustes… (⌘,) | menú → Ajustes… | menú → Ajustes… |

El menú es el mismo en todos los sistemas: **Grabar pantalla completa**, **Grabar una app / ventana**, **Audio del sistema**, **Micrófono**, **Ajustes…**, **Abrir carpeta de grabaciones** y **Salir**. Si salís mientras grabás, Ceibo Cap detiene y guarda antes de cerrar.

<p align="center"><img src="docs/images/design-plataformas.png" alt="Ceibo Cap en macOS, Windows y Linux: ícono en la barra, menú y ventana de Ajustes" width="860"><br><sub>El diseño de Ceibo Cap en cada sistema: el mismo menú y los mismos Ajustes; cambian el marco y la bandeja.</sub></p>

## Ajustes

Una sola ventana, con las mismas secciones en todos los sistemas y un **Guardar** explícito (con **Cancelar** para volver atrás):

| Sección | Qué configurás |
| --- | --- |
| **Calidad** | Tres presets: **Pequeña** (720p · 15 fps · HEVC), **Normal** (1080p · 30 fps · H.264) y **Alta** (resolución original). Si tocás un valor a mano pasa a «Personalizada». |
| **Video** | Resolución, fotogramas por segundo y códec. |
| **Sonido** | Audio del sistema, micrófono y calidad del audio. |
| **Avisos** | Grabación guardada, grabación iniciada, poco espacio en disco, archivo muy grande, falta un permiso. |
| **General** | Atajo, abrir al iniciar sesión y carpeta de destino (macOS). |

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap en macOS: barra de menú grabando, menú y Ajustes" width="860"><br><sub>macOS: grabando, con el menú abierto y la ventana de Ajustes.</sub></p>

<p align="center"><img src="docs/images/design-windows.png" alt="Ceibo Cap en Windows: bandeja grabando, menú, aviso y Ajustes" width="860"><br><sub>Windows: el audio del sistema todavía no está disponible, y la app lo avisa.</sub></p>

<p align="center"><img src="docs/images/design-linux.png" alt="Ceibo Cap en Linux: panel de GNOME grabando, menú y Ajustes" width="860"><br><sub>Linux (GNOME): extensión con indicador en el panel superior.</sub></p>

> Estas imágenes son del **diseño**: demos funcionales que simulan en el navegador la barra o la bandeja, el menú y los Ajustes (con pesos y disco simulados). No son capturas de las apps corriendo; la app de macOS usa la misma disposición con controles nativos.

## Estado por sistema

| Sistema | App | Captura | Audio del sistema | Estado |
| --- | --- | --- | --- | --- |
| **macOS 15+** (Apple Silicon) | Swift nativo, barra de menú | ScreenCaptureKit | Sí | La más completa. Pantalla completa o una app, sistema y micrófono. |
| **Windows 11** | Tauri 2 (Rust), bandeja | `ffmpeg` + `gdigrab` | **Todavía no** (graba sin él y avisa) | Compila y pasa los tests en CI; sin probar en una PC real. |
| **Linux** | Tauri 2 (Rust), bandeja | `ffmpeg` + `x11grab` | Sí (PulseAudio / PipeWire) | **Solo X11**; **Wayland todavía no**. Sin probar en una máquina real. |
| **GNOME** | Extensión de Shell | igual que Linux | igual que Linux | Indicador nativo con clic izquierdo y derecho; sin probar en un GNOME real. |

Pendiente: captura por Wayland (portal + PipeWire), audio del sistema en Windows (WASAPI), lista de ventanas y firma/notarización de las builds.

## Instalar

Todavía no hay versiones publicadas: por ahora se compila desde el código.

### macOS

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./scripts/install.sh     # compila y copia CeiboCap.app a ~/Applications
```

Aceptá el permiso de **Grabación de pantalla y audio del sistema** la primera vez. Sin una identidad de firma estable macOS vuelve a pedirlo en cada compilación: ver [`scripts/setup-signing.sh`](scripts/setup-signing.sh) y [Lanzar una versión](docs/RELEASING.md).

### Windows y Linux

Requisitos: `ffmpeg` en el `PATH` y [Rust](https://rustup.rs). En Linux también `libwebkit2gtk-4.1` y `libayatana-appindicator`.

```sh
cd rust && cargo build --release -p ceibo-app -p ceibo-cli
./target/release/ceibo-app          # bandeja + Ajustes
./target/release/ceibo --help       # línea de comandos: settings, record, dry-run
```

### Extensión de GNOME

```sh
./gnome-extension/install.sh
gnome-extensions enable ceibo@fcireza.github.io   # en Wayland: cerrá sesión y volvé a entrar
```

## Privacidad

Todo ocurre en tu equipo. Ceibo Cap no sube nada, no pide cuentas y no tiene telemetría. Los videos se guardan en `~/Movies/Grabaciones` (macOS) o en tu carpeta de Videos, dentro de `Grabaciones`. Solo pide los permisos de pantalla y, si activás el micrófono, el de micrófono.

## Estructura

```
Sources/ceibo/        app de macOS (Swift: barra de menú, Ajustes, grabación)
rust/                 núcleo compartido, CLI `ceibo` y app de bandeja `ceibo-app` (Windows y Linux)
gnome-extension/      extensión de GNOME Shell
brand/                logo y assets generados desde una sola geometría
docs/                 documentación (es y en), releases, plataformas y capturas
design/ceibo-cap/     diseño: Ajustes, menú, demos por sistema y logo
scripts/  linux/  windows/    instalación, empaquetado y firma
.github/workflows/    CI, release en borrador y escaneos
```

## La marca

El logo es un ramo de pétalos en C de la flor del ceibo, casi pegados y cada vez más transparentes, como sombras que se arrastran desde el mismo punto: el punto rojo de grabar. `python3 brand/gen_assets.py` regenera todos los archivos (`brand/svg`, `brand/png`) y `./scripts/make-icns.sh` actualiza los recursos de macOS.

## Desarrollo

```sh
swift build -c release                         # app de macOS
cd rust && cargo test --workspace --locked      # núcleo, CLI y app de bandeja
```

El CI corre en cada pull request y a mano: compilación y empaquetado en macOS, Rust en Ubuntu y Windows, validación de la extensión, escaneo de secretos y auditoría de los workflows. Las releases salen como **borrador** para que las publiques vos.

## Licencia

Todavía sin definir.
