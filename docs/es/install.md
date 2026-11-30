# Instalación

Las versiones están en [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); también se puede compilar desde el código. Para publicar una versión, ver [Lanzar una versión](../RELEASING.md).

## macOS

Requisitos: macOS 15 o superior (Apple Silicon o Intel) y las herramientas de línea de comandos de Xcode (`xcode-select --install`).

### Con Homebrew

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7 o posterior pide confiar en taps de terceros; las versiones anteriores no tienen este comando
brew install --cask ceibo-cap
```

Instala la última versión publicada (la app va firmada ad hoc, sin notarizar; el cask evita el aviso de la primera apertura). Se actualiza con `brew upgrade --cask ceibo-cap`, y `brew uninstall --cask --zap ceibo-cap` la quita con sus preferencias.

### Desde el código

```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./scripts/install.sh
```

El script compila, firma (ad-hoc), copia `CeiboCap.app` a `~/Applications` y la abre. Si había una `Ceibo.app` de una instalación anterior, la mueve a la papelera para que no queden dos copias con el mismo identificador.

La primera vez macOS pide el permiso de **Grabación de pantalla y audio del sistema** (Ajustes del Sistema → Privacidad y seguridad). Aceptalo y, si hace falta, reiniciá la app.

### Que macOS no vuelva a pedir el permiso

Con la firma ad-hoc, macOS trata cada compilación como una app distinta y vuelve a pedir el permiso. Para evitarlo, creá una vez una identidad de firma local. Tenés que correr el script vos en tu terminal: usa un llavero propio y no toca el de tu sesión.

```sh
./scripts/setup-signing.sh
```

Al terminar imprime el comando exacto para compilar con esa identidad (con las variables `CEIBO_SIGN_IDENTITY` y `CEIBO_KEYCHAIN`); usalo con `./scripts/install.sh`.

### Un `.dmg` para instalar arrastrando

```sh
./build.sh && ./scripts/make-dmg.sh      # build/CeiboCap.dmg
```

En otra Mac, macOS bloquea la primera apertura de una app sin notarizar: abrila con clic derecho → Abrir.

## Windows

Requisitos: Windows 11, [Rust](https://rustup.rs) y `ffmpeg` en el `PATH` (por ejemplo `winget install ffmpeg`). La ventana de Ajustes usa WebView2, que ya viene con Windows 11.

```powershell
cd rust
cargo build --release -p ceibo-app -p ceibo-cli
.\target\release\ceibo-app.exe        # bandeja + Ajustes
.\target\release\ceibo.exe --help     # línea de comandos
```

El audio del sistema todavía no está disponible: se graba sin él y la app avisa. Para el micrófono hay que indicar el dispositivo (`--mic-device` en la CLI o la variable `CEIBO_MIC_DEVICE` para la app).

## Linux

Requisitos: `ffmpeg`, Rust y, para la app de bandeja, `libwebkit2gtk-4.1` y `libayatana-appindicator`. Necesitás una sesión de **X11**: Wayland todavía no está soportado.

```sh
cd rust
cargo build --release -p ceibo-app -p ceibo-cli
./target/release/ceibo-app            # bandeja + Ajustes
./target/release/ceibo --help         # línea de comandos
```

## Extensión de GNOME

GNOME no muestra íconos de bandeja sin una extensión. La extensión de Ceibo Cap agrega un indicador nativo en la barra superior donde el clic izquierdo graba y el derecho abre el menú.

```sh
./gnome-extension/install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

En Wayland hay que cerrar sesión y volver a entrar. Necesita `ceibo` y `ceibo-app` en el `PATH` (o en `~/.local/bin`) y `ffmpeg`. Más detalles en el [README de la extensión](../../gnome-extension/README.md), en inglés.

## Actualizar

Volvé a ejecutar el instalador (macOS) o recompilá (Windows y Linux). En macOS, con la firma estable los permisos se conservan.

## Quitar

- **macOS:** mové `~/Applications/CeiboCap.app` a la papelera. Para borrar también los ajustes: `defaults delete dev.fcireza.ceibo`. Tus videos no se tocan.
- **Windows y Linux:** borrá los binarios. Los ajustes están en `ceibo/settings.json` dentro de la carpeta de configuración del sistema (ver [Cómo funciona](how-it-works.md)).
- **GNOME:** `gnome-extensions disable ceibo@fcireza.github.io` y borrá la carpeta `ceibo@fcireza.github.io` dentro de `~/.local/share/gnome-shell/extensions`.
