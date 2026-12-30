# Instalación

Las versiones están en [GitHub Releases](https://github.com/fcireza/ceibo-cap/releases); también se puede compilar desde el código. Para publicar una versión, ver [Lanzar una versión](../RELEASING.md).

En los ejemplos, cambiá `0.9.26` por la versión que bajes.

## Verificar una descarga

Cada versión trae `SHA256SUMS` (las sumas de todos los archivos) y su firma `SHA256SUMS.sig` (la verifica el actualizador de Windows y Linux). `appcast.xml` y el `.dSYM.zip` son para las actualizaciones y la depuración en macOS: no hace falta bajarlos. Bajá `SHA256SUMS` a la misma carpeta y:

```sh
shasum -a 256 -c --ignore-missing SHA256SUMS      # macOS; en Linux: sha256sum -c --ignore-missing SHA256SUMS
```

```powershell
# Windows: True si coincide
$f = 'ceibo-0.9.26-windows-x86_64.zip'
(Get-FileHash $f -Algorithm SHA256).Hash -eq (Select-String -Path SHA256SUMS -SimpleMatch $f).Line.Split(' ')[0]
```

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
./Builds/macos/install.sh
```

El script compila, firma (ad-hoc), copia `CeiboCap.app` a `~/Applications` y la abre. Si había una `Ceibo.app` de una instalación anterior, la mueve a la papelera para que no queden dos copias con el mismo identificador.

La primera vez macOS pide el permiso de **Grabación de pantalla y audio del sistema** (Ajustes del Sistema → Privacidad y seguridad). Aceptalo y, si hace falta, reiniciá la app.

### Que macOS no vuelva a pedir el permiso

Con la firma ad-hoc, macOS trata cada compilación como una app distinta y vuelve a pedir el permiso. Para evitarlo, creá una vez una identidad de firma local. Tenés que correr el script vos en tu terminal: usa un llavero propio y no toca el de tu sesión.

```sh
./Builds/macos/setup-signing.sh
```

Al terminar imprime el comando exacto para compilar con esa identidad (con las variables `CEIBO_SIGN_IDENTITY` y `CEIBO_KEYCHAIN`); usalo con `./Builds/macos/install.sh`.

### Un `.dmg` para instalar arrastrando

```sh
./Builds/macos/build.sh && ./Builds/macos/make-dmg.sh      # Builds/out/macos/CeiboCap.dmg
```

### La primera vez que abrís la app desde el `.dmg`

La app no está notarizada por Apple, así que macOS la bloquea la primera vez («no se puede verificar…»). En macOS 15 el clic derecho → Abrir ya no la deja pasar. Para permitirla:

1. Intentá abrir **Ceibo Cap** una vez y cerrá el aviso con **Listo**.
2. Abrí **Ajustes del Sistema → Privacidad y seguridad**, bajá hasta el mensaje sobre «Ceibo Cap» y tocá **Abrir igual**.
3. Confirmá con tu contraseña o Touch ID y volvé a abrirla. Después de esto no te lo vuelve a pedir.

Por Terminal: `xattr -dr com.apple.quarantine "/Applications/Ceibo Cap.app"`. Con Homebrew (`brew install --cask ceibo-cap`) no hace falta nada de esto: el cask quita la marca de cuarentena. Los permisos de grabación son otra cosa: la app los pide después, al abrirse.

## Windows

Requisitos: Windows 11 y `ffmpeg` en el `PATH` (por ejemplo `winget install ffmpeg`). La ventana de Ajustes usa WebView2, que ya viene con Windows 11.

### Con el archivo de Releases

El `.zip` trae una carpeta con `ceibo-app.exe` y un `README.txt`; no hace falta instalador.

```powershell
Expand-Archive ceibo-0.9.26-windows-x86_64.zip -DestinationPath .
.\ceibo-0.9.26-windows-x86_64\ceibo-app.exe      # bandeja + Ajustes
```

### Desde el código

Además hace falta [Rust](https://rustup.rs).

```powershell
git clone https://github.com/fcireza/ceibo-cap.git; cd ceibo-cap
.\Builds\windows\build.ps1          # arma el .zip en Builds\out\dist
# o solo compilar y abrir:
cd Source\Desktop
cargo build --release -p ceibo-app
.\target\release\ceibo-app.exe        # bandeja + Ajustes
```

### Audio

El audio del sistema se captura con WASAPI loopback (si no se puede abrir, se graba sin él y la app avisa). El micrófono usa el primer dispositivo `dshow` que lista `ffmpeg`; para elegir otro, definí la variable `CEIBO_MIC_DEVICE`.

## Linux

Requisitos: `ffmpeg` y, para la app de bandeja, `libwebkit2gtk-4.1` y `libayatana-appindicator`, además de `x11-utils` (trae `xprop` y `xwininfo`, que necesita la lista de ventanas). Necesitás una sesión de **X11**: en Wayland la app avisa y no graba, salvo que actives la captura experimental de Wayland (apagada por defecto, no verificada en máquinas reales; pide `gst-launch-1.0` con el elemento `pipewiresrc` en vez de X11; ver [Ajustes](settings.md#experimental-windows-y-linux)).

### Con Homebrew

Hay una fórmula `ceibo-cap` (el mismo tap que el cask de macOS) para Linux x86_64 con **X11**. Linux ARM (aarch64): todavía no hay una versión publicada para aarch64, así que en ARM `brew install` se detiene con el error de arquitectura de Homebrew; la fórmula suma ARM sola con la primera versión que publique `ceibo-<versión>-linux-aarch64.tar.gz` (sin verificar en hardware ARM real). Es nueva y todavía no se probó en una máquina Linux, un GNOME ni un Homebrew reales: la primera prueba real está pendiente.

```sh
brew tap fcireza/ceibo-cap https://github.com/fcireza/ceibo-cap
brew trust fcireza/ceibo-cap     # Homebrew 7 o posterior
brew install ceibo-cap           # sin --cask: en Linux es una fórmula
```

Instala `ceibo-app` y el ayudante `ceibo-gnome-extension`. Las bibliotecas del sistema no vienen con Homebrew: instalá `ffmpeg`, `libwebkit2gtk-4.1`, `libayatana-appindicator` y `x11-utils` con el gestor de paquetes de tu distribución. Si falta una biblioteca con la que `ceibo-app` está enlazado (como `libwebkit2gtk-4.1`), no arranca y en cambio lista (en inglés) las que faltan y el paquete que provee cada una (apt, dnf o pacman, según la distribución). La biblioteca del indicador de bandeja (`libayatana-appindicator`, que se carga al ejecutarse), `ffmpeg` y `x11-utils` no se comprueban: ese mensaje solo los recuerda. Se actualiza con `brew upgrade ceibo-cap` y se quita con `brew uninstall ceibo-cap`.

En GNOME, Homebrew no escribe en tu carpeta personal: la extensión la instalás (o actualizás, después de cada `brew upgrade`) vos corriendo

```sh
ceibo-gnome-extension
```

En X11 recargá GNOME con Alt+F2 → `r`; en Wayland hay que cerrar sesión y volver a entrar (en Wayland solo se graba con la opción experimental activada).

### Con el archivo de Releases

El `.tar.gz` trae una carpeta con `ceibo-app` y un `README.txt`.

```sh
tar -xzf ceibo-0.9.26-linux-x86_64.tar.gz
./ceibo-0.9.26-linux-x86_64/ceibo-app      # bandeja + Ajustes
```

### Desde el código

Además hace falta [Rust](https://rustup.rs).


```sh
git clone https://github.com/fcireza/ceibo-cap.git && cd ceibo-cap
./Builds/linux/build.sh               # arma el .tar.gz y el .zip de la extensión en Builds/out/dist
# o solo compilar y abrir:
cd Source/Desktop
cargo build --release -p ceibo-app
./target/release/ceibo-app            # bandeja + Ajustes
```

## Extensión de GNOME

GNOME no muestra íconos de bandeja sin una extensión. La extensión de Ceibo Cap agrega un indicador nativo en la barra superior donde el clic izquierdo graba y el derecho abre el menú.

Con el `.zip` de Releases (con la fórmula de Homebrew, corré `ceibo-gnome-extension`):

```sh
install -Dm755 ceibo-0.9.26-linux-x86_64/ceibo-app ~/.local/bin/ceibo-app   # si no lo tenés en el PATH
gnome-extensions install --force ceibo-0.9.26-gnome-extension.zip
gnome-extensions enable ceibo@fcireza.github.io
```

Desde el código:

```sh
./Extensions/GNOME/install.sh
gnome-extensions enable ceibo@fcireza.github.io
```

En Wayland hay que cerrar sesión y volver a entrar. Necesita `ceibo-app` en el `PATH` (o en `~/.local/bin`) y `ffmpeg`. Más detalles en el [README de la extensión](../../Extensions/GNOME/README.md), en inglés.

## Actualizar

- **macOS:** **Buscar actualizaciones…** (Sparkle) en el menú, `brew upgrade --cask ceibo-cap`, o bajá el `.dmg` nuevo de [Releases](https://github.com/fcireza/ceibo-cap/releases/latest). Con la firma estable los permisos se conservan.
- **Windows y Linux:** el ítem **Actualizar a X** de la bandeja (ver [Uso](usage.md)), o bajá el `.zip` (Windows) o `.tar.gz` (Linux) nuevo de [Releases](https://github.com/fcireza/ceibo-cap/releases/latest), o recompilá desde el código. Con Homebrew en Linux: `brew upgrade ceibo-cap`.
- **GNOME:** volvé a instalar el `ceibo-<versión>-gnome-extension.zip` nuevo; la extensión no se actualiza sola. Con la fórmula de Homebrew: `ceibo-gnome-extension` después de `brew upgrade ceibo-cap`.

## Quitar

- **macOS:** mové la app a la papelera (`/Applications/Ceibo Cap.app`, o `~/Applications/CeiboCap.app` si la compilaste vos). Para borrar también los ajustes: `defaults delete dev.fcireza.ceibo`. Tus videos no se tocan.
- **Windows y Linux:** borrá los binarios. Los ajustes están en `ceibo/settings.json` dentro de la carpeta de configuración del sistema (ver [Cómo funciona](how-it-works.md)).
- **GNOME:** `gnome-extensions disable ceibo@fcireza.github.io` y borrá la carpeta `ceibo@fcireza.github.io` dentro de `~/.local/share/gnome-shell/extensions`.
