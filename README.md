<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, grabador de pantalla de un clic" width="760"></p>

Español | [English](README.en.md)

**Un clic y graba.** **Ceibo Cap** (Ceibo Capture) vive en la barra de menú (o en la bandeja) y graba tu pantalla completa, una app o una sola ventana, con el audio del sistema, tu micrófono o ninguno. Sin cuentas, sin nube, sin ventanas de más: los videos quedan en tu carpeta de Videos.

<p align="center">
  <a href="https://github.com/fcireza/ceibo-cap/releases/latest"><img src="https://img.shields.io/github/v/release/fcireza/ceibo-cap?style=flat-square&color=EC3A22&label=release" alt="Latest release"></a>
  <a href="https://github.com/fcireza/ceibo-cap/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/fcireza/ceibo-cap/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fcireza/ceibo-cap?style=flat-square" alt="MIT license"></a>
</p>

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

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap en macOS: el menú de la barra y la ventana de Ajustes" width="760"></p>

## Instalación rápida

```sh
# macOS (Apple Silicon e Intel)
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7 o posterior
brew install --cask ceibo-cap
```

Los paquetes de Windows y Linux están en [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases/latest); más detalles en [Instalación](docs/es/install.md). Si bajás el `.dmg` de macOS en vez de usar Homebrew, la primera vez hay que permitir la app en Ajustes del Sistema → Privacidad y seguridad → **Abrir igual** (está explicado en la [Instalación](docs/es/install.md)).

## Documentación

- [Índice](docs/es/README.md): punto de partida de la documentación en español.
- [Instalación](docs/es/install.md): macOS, Windows, Linux y GNOME; actualizar y quitar.
- [Uso](docs/es/usage.md): grabar, el menú, los atajos y dónde quedan los videos.
- [Ajustes](docs/es/settings.md): cada ajuste, los presets y los valores por defecto.
- [Cómo funciona](docs/es/how-it-works.md): arquitectura, captura por sistema, datos y privacidad.
- [Solución de problemas](docs/es/troubleshooting.md): síntomas, causas y soluciones.
- [Desarrollo](docs/es/development.md): compilar, probar, CI, releases, marca y diseño.
- [Lanzar una versión](docs/RELEASING.md), [Linux y Windows](docs/PLATFORMS.md), [Extensión de GNOME](Extensions/GNOME/README.md), [Diseño](design/ceibo-cap/README.md) y [Seguridad](SECURITY.md).

## Cómo se usa

1. **Clic en el ícono** de la barra: empieza a grabar. Otro clic: se detiene y te avisa dónde quedó el archivo.
2. **Clic derecho** (o el menú en Linux): elegís pantalla completa, una app o una ventana, activás el audio del sistema o el micrófono, y abrís **Ajustes…**.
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

El menú es el mismo en todos los sistemas: **Grabar pantalla completa**, **Grabar una app** (cada app una vez; si tiene varias ventanas se despliega y elegís una), **Audio del sistema**, **Micrófono**, **Abrir carpeta de grabaciones**, **Apariencia**, **Ajustes…** y **Salir**. Si salís mientras grabás, Ceibo Cap detiene y guarda antes de cerrar.

## Ajustes

Una sola ventana, con las mismas secciones en todos los sistemas y un **Guardar** explícito (con **Cancelar** para volver atrás):

| Sección | Qué configurás |
| --- | --- |
| **Calidad** | Tres presets: **Pequeña** (720p · 15 fps · HEVC), **Normal** (1080p · 30 fps · H.264) y **Alta** (resolución original). Si tocás un valor a mano pasa a «Personalizada». |
| **Video** | Resolución, fotogramas por segundo y códec. |
| **Sonido** | Audio del sistema, micrófono y calidad del audio. |
| **Avisos** | Grabación guardada, grabación iniciada, poco espacio en disco, archivo muy grande, falta un permiso. |
| **General** | Atajo, abrir al iniciar sesión y carpeta de destino (macOS). |

<p align="center"><img src="docs/images/design-macos.png" alt="Ceibo Cap en macOS: barra de menú, menú con el atajo y «Grabar una app» desplegado, y Ajustes con «Faltan permisos»" width="860"><br><sub>macOS: menú con el atajo y «Grabar una app» desplegado (Chrome con dos ventanas, con «Todas las ventanas»), y Ajustes con el aviso «Faltan permisos».</sub></p>

<p align="center"><img src="docs/images/design-windows.png" alt="Ceibo Cap en Windows: bandeja, menú con el atajo y «Grabar una app» desplegado, y Ajustes" width="860"><br><sub>Windows: menú con el atajo y «Grabar una app» desplegado (una entrada por ventana, con «Todas las ventanas»: el área que cubre todas las ventanas de la app), y Ajustes.</sub></p>

<p align="center"><img src="docs/images/design-linux.png" alt="Ceibo Cap en Linux: panel de GNOME, menú con el atajo y «Grabar una app» desplegado, y Ajustes" width="860"><br><sub>Linux (GNOME): extensión con indicador en el panel superior; el menú lista una entrada por ventana, con «Todas las ventanas» (el área que cubre todas las ventanas de la app, en X11).</sub></p>

> Estas imágenes son del **diseño**: demos funcionales que simulan en el navegador la barra o la bandeja, el menú y los Ajustes (con pesos y disco simulados). No son capturas de las apps corriendo (el aviso «Faltan permisos» solo existe en macOS); la app de macOS usa la misma disposición con controles nativos.

## Estado por sistema

| Sistema | App | Captura | Audio del sistema | Estado |
| --- | --- | --- | --- | --- |
| **macOS 15+** (Apple Silicon e Intel) | Swift nativo, barra de menú | ScreenCaptureKit | Sí | La más completa. Pantalla completa, una app o una ventana, sistema y micrófono. Pide los permisos al abrir y deja un aviso en Ajustes si falta alguno. |
| **Windows 11** | Tauri 2 (Rust), bandeja | `ffmpeg` + `gdigrab` | Sí (WASAPI loopback; si no se puede abrir, graba sin él y avisa) | Pantalla completa, una app o una ventana. Compila y pasa los tests en CI; sin probar en una PC real. |
| **Linux** | Tauri 2 (Rust), bandeja | `ffmpeg` + `x11grab` | Sí (PulseAudio / PipeWire) | **Solo X11** (pantalla completa o una ventana); **Wayland todavía no** (la app avisa y no graba). Sin probar en una máquina real. |
| **GNOME** | Extensión de Shell | igual que Linux | igual que Linux | Indicador nativo con clic izquierdo y derecho; sin probar en un GNOME real. |

Pendiente: captura por Wayland (portal + PipeWire), prueba real del audio del sistema en Windows (WASAPI loopback, ya implementado), probar la lista de ventanas en Windows y Linux reales y la firma/notarización de las builds.

## Instalar

Las versiones se publican en [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); en macOS también se instala con Homebrew.

### macOS

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap   # Homebrew 7+
brew install --cask ceibo-cap
```

O desde el código:

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/macos/install.sh     # compila y copia CeiboCap.app a ~/Applications
```

Aceptá el permiso de **Grabación de pantalla y audio del sistema** la primera vez. Sin una identidad de firma estable macOS vuelve a pedirlo en cada compilación: ver [`Builds/macos/setup-signing.sh`](Builds/macos/setup-signing.sh) y [Lanzar una versión](docs/RELEASING.md).

### Windows y Linux

Requisitos: `ffmpeg` en el `PATH` y [Rust](https://rustup.rs). En Linux también `libwebkit2gtk-4.1` y `libayatana-appindicator`.

```sh
cd Source/Desktop && cargo build --release -p ceibo-app
./target/release/ceibo-app          # bandeja + Ajustes
```

### Extensión de GNOME

```sh
./Extensions/GNOME/install.sh
gnome-extensions enable ceibo@fcireza.github.io   # en Wayland: cerrá sesión y volvé a entrar
```

## Licencia

Copyright © 2026 Federico Cireza. [MIT](LICENSE): usalo, modificalo y compartilo, conservando el aviso de copyright. La extensión de GNOME (`Extensions/GNOME`) es GPL-2.0-or-later, como exige la tienda de extensiones.

---

<p align="center">
  <strong>Un clic y graba.</strong><br>
  Hecho para grabar la pantalla sin pensar en nada más.<br>
  Si te sirvió, dejá una ⭐ en <a href="https://github.com/fcireza/ceibo-cap">GitHub</a>.
</p>
<p align="center"><img src="brand/svg/mark-color.svg" alt="Ceibo Cap" width="120"></p>

<p align="center"><sub>By <a href="https://github.com/fcireza">@fcireza</a></sub></p>
