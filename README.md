<p align="center"><img src="brand/png/banner.png" alt="Ceibo Cap, grabador de pantalla de un clic para macOS, Windows y Linux" width="760"></p>

Español | [English](README.en.md)

**Un clic y graba.** **Ceibo Cap** (Ceibo Capture) es un grabador de pantalla de código abierto para **macOS, Windows y Linux** (X11 y GNOME). Vive en la barra de menú o la bandeja: hacés clic y graba tu pantalla completa, una app o una sola ventana, con el audio del sistema, tu micrófono o ninguno. Sin cuentas, sin nube: los videos quedan en tu carpeta de Videos.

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

<p align="center"><img src="docs/images/design-macos.png" alt="Diseño de Ceibo Cap en macOS: el menú de la barra con «Grabar una app» desplegado y la ventana de Ajustes" width="760"><br><sub>Imagen del diseño, no una captura de la app.</sub></p>

Hermana de [Ceibo Shot](https://github.com/fcireza/ceibo-shot), las capturas de pantalla de un atajo. Swift nativo en macOS; Rust + Tauri 2 en Windows y Linux.

## Instalación

Elegí tu sistema y la forma que prefieras: Homebrew o los archivos de [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases/latest) (cada versión trae su `SHA256SUMS`).

| Sistema | Con Homebrew | Con los archivos de Releases |
| --- | --- | --- |
| **macOS 15+** (Apple Silicon e Intel) | `brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap`<br>`brew trust fcireza/ceibo-cap` (Homebrew 7+)<br>`brew install --cask ceibo-cap` | `CeiboCap-<versión>.dmg` |
| **Linux** (x86_64, X11) | las mismas dos primeras líneas y `brew install ceibo-cap` | `linux-x86_64.tar.gz` |
| **Windows 11** | | `windows-x86_64.zip` (portable) |
| **GNOME 46 a 51** | con la fórmula de Linux, `ceibo-gnome-extension` | `gnome-extension.zip` |

En Windows y Linux hace falta `ffmpeg`. Los pasos, los requisitos, la verificación de la descarga y qué hacer la primera vez en cada sistema están en [Instalación](docs/es/install.md).

## Cómo se usa

1. **Clic en el ícono** (o el atajo: ⌥⌘R en macOS, Ctrl+Alt+R en Windows y Linux): empieza a grabar.
2. **Otro clic** detiene y guarda, y te avisa dónde quedó el archivo.
3. **Clic derecho** abre el menú: pantalla completa, una app o una ventana, audio del sistema y micrófono. En Linux sin la extensión de GNOME, el menú se abre con un clic.

El ícono te dice el estado de un vistazo: gris en reposo; a color, con un punto rojo y el cronómetro, cuando graba.

<p align="center">
  <img src="brand/png/menubar-idle@2x.png" alt="Ceibo Cap en reposo, gris" height="48">
  &nbsp;&nbsp;➜&nbsp;&nbsp;
  <img src="brand/png/menubar-recording@2x.png" alt="Ceibo Cap grabando, a color con punto rojo" height="48">
</p>

Más en [Uso](docs/es/usage.md).

## Ajustes

<p align="center"><img src="docs/images/settings.png" alt="Ajustes de Ceibo Cap en macOS: calidad Pequeña, Normal o Alta, apariencia, y la sección General con el atajo, las actualizaciones y la carpeta de destino" width="480"></p>

Desde el menú del ícono (**Ajustes…**) podés:

- elegir la **calidad**: Pequeña, Normal o Alta, o ajustar a mano resolución, fotogramas y códec;
- cambiar el **atajo**, la **carpeta** donde se guardan los videos y si la app **abre al iniciar sesión**;
- grabar el **audio del sistema** y el **micrófono**, y elegir la calidad del audio;
- activar los **avisos** de grabación guardada o iniciada, poco espacio en disco y archivo muy grande;
- cambiar la **apariencia**: claro, oscuro o el del sistema.

Cada ajuste está explicado en [Ajustes](docs/es/settings.md).

## Plataformas

- **macOS 15+** (Apple Silicon e Intel): la más completa.
- **Windows 11** y **Linux X11**: compilan y pasan los tests en CI, sin probar en máquinas reales.
- **GNOME**: una extensión agrega el botón en el panel, con clic izquierdo y derecho; sin probar en un GNOME real. Desde GNOME 50 todas las sesiones son Wayland.
- **Experimental**, apagado por defecto y sin probar en máquinas reales: captura en **Wayland**, audio por app (Windows y Linux X11) y ventana tapada en Windows. Se activa en [Ajustes → Experimental](docs/es/settings.md#experimental-windows-y-linux).

El detalle y la deuda técnica están en [Estado por sistema](docs/PLATFORMS.md).

## Documentación

- [Índice](docs/es/README.md), [Instalación](docs/es/install.md), [Uso](docs/es/usage.md) y [Ajustes](docs/es/settings.md).
- [Cómo funciona](docs/es/how-it-works.md), [Solución de problemas](docs/es/troubleshooting.md) y [Desarrollo](docs/es/development.md).
- [Estado por sistema](docs/PLATFORMS.md), [Lanzar una versión](docs/RELEASING.md), [Extensión de GNOME](Extensions/GNOME/README.md) y [Diseño](design/ceibo-cap/README.md).
- [Contribuir](CONTRIBUTING.md) y [Seguridad](SECURITY.md).

## Licencia

Copyright © 2026 Federico Cireza. [MIT](LICENSE): usalo, modificalo y compartilo, conservando el aviso de copyright. La extensión de GNOME (`Extensions/GNOME`) es GPL-2.0-or-later, como exige la tienda de extensiones.

---

<p align="center">
  <strong>Un clic y graba.</strong><br>
  Si te sirvió, dejá una ⭐ en <a href="https://github.com/fcireza/ceibo-cap">GitHub</a>.
</p>
<p align="center"><img src="brand/svg/mark-color.svg" alt="Ceibo Cap" width="120"></p>

<p align="center"><sub>By <a href="https://github.com/fcireza">@fcireza</a></sub></p>
