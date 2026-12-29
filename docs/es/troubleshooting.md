# Solución de problemas

## macOS

| Síntoma | Causa probable | Solución |
| --- | --- | --- |
| macOS vuelve a pedir el permiso de grabación después de cada compilación | La firma ad-hoc cambia en cada compilación y macOS la toma por otra app | Crear la identidad de firma local una vez: [Instalación](install.md#que-macos-no-vuelva-a-pedir-el-permiso). |
| No aparece el ícono en la barra | La barra está llena (sobre todo con notch) | Cerrá alguna app de la barra o reordená los íconos con ⌘ + arrastrar. |
| El video sale vacío o negro | Falta el permiso de grabación | Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla y audio del sistema: activá Ceibo Cap y reiniciá la app. |
| No se oye el audio del sistema | Falta el permiso o la opción está apagada | Revisá que **Audio del sistema** esté activado en el menú o en Ajustes. |
| Hay dos apps parecidas en Aplicaciones | Queda una `Ceibo.app` vieja | Volvé a correr `./Builds/macos/install.sh`, que la mueve a la papelera, o borrala a mano. |
| «Carpeta no disponible · La carpeta elegida no está disponible; se usa …» | La carpeta de **Guardar en** se borró, se desmontó (disco externo, red) o no tiene permiso de escritura; una carpeta en un montaje inalcanzable (red caída, disco que no responde) cuenta como no disponible a los ~2 s | Se graba en la carpeta por defecto (`~/Movies/Grabaciones`, `Videos\Grabaciones` o Videos de XDG + `Grabaciones`) y el ajuste se conserva: reconectá el disco o elegí otra en Ajustes → General → **Cambiar…**. En Windows y Linux también pasa con una ruta relativa escrita a mano. El aviso sale una vez por apertura de la app (en GNOME, otra vez si cambiás la carpeta); `ceibo-app record` lo repite en cada ejecución. |
| **Cambiar…** dice «No se encontró un selector de carpetas» (Linux) | No están instalados `zenity` ni `kdialog` | Instalá uno (`sudo apt install zenity`) o escribí la ruta completa en el campo que aparece y **Guardar**. |
| «No se pudo usar ese atajo: ya lo usa otra app o el sistema.» | Otra app o macOS ya tiene registrada esa combinación | Se mantiene el atajo anterior. Elegí otra combinación en Ajustes → General → Atajo, o **Restablecer** para volver a ⌥⌘R. |
| Aparece un círculo blanco con un cuadrado junto al ícono de Ceibo mientras grabo | Es el indicador propio de macOS (ScreenCaptureKit): toda app que graba la pantalla con ScreenCaptureKit obtiene un ítem «Video» en la barra de menús con un control para detener | Ceibo no puede ocultarlo. Para detener, usá el ícono de Ceibo o el atajo. |
| No se ve la ventana de Ajustes | Está detrás de otra | Menú → **Ajustes…** la trae al frente. |
| No llegan las notificaciones | macOS las tiene desactivadas para Ceibo Cap, o hay dos copias de la app (`~/Applications/CeiboCap.app` y `/Applications/Ceibo Cap.app` comparten el identificador) | Ajustes del Sistema → Notificaciones → Ceibo Cap (Ajustes → Notificaciones tiene un botón que lo abre). Dejá una sola copia de la app y reabrila. |

## Windows

| Síntoma | Causa probable | Solución |
| --- | --- | --- |
| «No se encontró ffmpeg» | `ffmpeg` no está en el `PATH` | `winget install ffmpeg` y reabrí la terminal o la app. |
| Ajustes muestra **Faltan requisitos → ffmpeg** | `ffmpeg` no está en el `PATH` | `winget install ffmpeg`; al volver a la ventana de Ajustes la fila desaparece (si no, reabrí la app para que tome el `PATH` nuevo). |
| «Grabar una app» dice **No se pudo listar ventanas** | Falló el listado de ventanas (PowerShell) | Probá de nuevo en unos segundos; si sigue, ejecutá `ceibo-app windows --json` en una terminal para ver si PowerShell está disponible. |
| La grabación no tiene el audio del sistema | Windows: no había una salida de audio predeterminada o no se pudo abrir la captura | La app avisa y graba sin él (el audio del sistema usa WASAPI loopback). Revisá que haya una salida de audio activa y volvé a grabar. El audio de Windows todavía no se probó en una máquina real. |
| «En Windows hace falta indicar el micrófono.», o graba con otro micrófono | La app usa sola el primer dispositivo de audio `dshow` que lista `ffmpeg`; este aviso sale solo si no encontró ninguno | Conectá o activá un micrófono, o definí `CEIBO_MIC_DEVICE` con el nombre exacto del dispositivo `dshow` que querés (también sirve para elegir otro que no sea el primero). Ver los nombres con `ffmpeg -list_devices true -f dshow -i dummy`. |
| El ícono no se ve en la bandeja | Windows lo esconde bajo la flecha ⌃ | Arrastralo a la barra o fijalo desde la configuración de la barra de tareas. |

## Linux

| Síntoma | Causa probable | Solución |
| --- | --- | --- |
| No graba y dice que la captura en Wayland es experimental | La captura en Wayland es experimental y está apagada por defecto (la app de bandeja y la extensión lo avisan y no graban) | Iniciá sesión con X11, o activá **Ajustes → Experimental** (no verificado en máquinas reales; ver [qué reportar](#funciones-experimentales-qué-reportar-si-fallan)). |
| «No se encontró ffmpeg» | `ffmpeg` no está instalado | Instalalo con el gestor de paquetes de tu distribución. |
| `ceibo-app` no arranca: `error while loading shared libraries: libwebkit2gtk-4.1.so.0: cannot open shared object file` | Falta una biblioteca del sistema (WebKitGTK, ayatana-appindicator, libxdo) | Instalala con el gestor de paquetes (Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-0 libayatana-appindicator3-1 libxdo3`). Con la fórmula de Homebrew, si falta una biblioteca enlazada (como WebKitGTK), en lugar de este error sale un mensaje (en inglés) que la nombra junto con el paquete a instalar según tu distribución (apt, dnf o pacman); la biblioteca del indicador de bandeja se carga al ejecutarse y ahí no se comprueba. |
| Ajustes muestra **Faltan requisitos** | Falta `ffmpeg`, `x11-utils` (`xprop`, `xwininfo`) o la sesión es Wayland (con **Experimental** encendido se pide GStreamer con PipeWire en vez de X11) | Instalá lo que dice cada fila (`sudo apt install ffmpeg x11-utils`) o entrá con X11; la fila se va al volver a la ventana. Ver [Ajustes](settings.md#faltan-requisitos-windows-y-linux). |
| «Grabar una app» dice **Falta xprop (paquete x11-utils)** | No están `xprop` o `xwininfo` | `sudo apt install x11-utils` y volvé a abrir el menú. |
| No se ve el ícono en GNOME | GNOME no muestra íconos de bandeja | Instalá la [extensión de GNOME](install.md#extensión-de-gnome) o la extensión «AppIndicator». |
| El atajo Ctrl+Alt+R no hace nada | En Wayland los atajos globales pueden no funcionar | Con la extensión de GNOME el atajo lo registra el propio shell; si no, usá el menú. |
| Al guardar un atajo nuevo dice «No se pudo usar ese atajo: ya lo usa otra app o el sistema.» | Otra app o el sistema ya tiene esa combinación | Elegí otra, o **Restablecer** para volver a Ctrl+Alt+R. Se mantiene el atajo anterior. |
| `ceibo-app` no arranca | Faltan `libwebkit2gtk-4.1` o `libayatana-appindicator` | Instalá esos paquetes. |

## Funciones experimentales: qué reportar si fallan

El audio por app, la ventana tapada en Windows y la captura de Wayland (se activan en **Ajustes → Experimental** o con `ceibo-app settings set experimental true`) nunca corrieron en una máquina real con Windows, con audio de Linux ni con Wayland. Si una falla o deja una grabación vacía, abrí un issue con:

- El sistema operativo, el escritorio (GNOME, KDE…), la sesión (X11 o Wayland), la versión de Ceibo Cap y, para el audio, si usás PulseAudio o PipeWire.
- Las líneas `ceibo:` que `ceibo-app` escribe en stderr (corré `ceibo-app record --verbose` desde una terminal, o abrí la app de bandeja desde una): dicen qué capa falló y si hubo respaldo (por ejemplo, todo el audio del sistema o `gdigrab`).
- En Wayland, el archivo `wayland-last.log`, junto al archivo de ajustes (`~/.config/ceibo/` en Linux): los últimos errores de GStreamer y de ffmpeg, se trunca en cada arranque. Se crea con permisos `0600` y las líneas que mencionan el `restore_token` se omiten, pero leelo antes de adjuntarlo. El token de restauración vive en `wayland-portal.json`, en la misma carpeta: **no adjuntes ese archivo**; borrarlo hace volver al selector.
- La extensión de GNOME lee el ajuste `experimental` al abrir el menú y antes de grabar en Wayland: tras activarlo o apagarlo, abrí el menú de nuevo (no hace falta recargar GNOME).
- En la ventana tapada de Windows, si el resultado salió negro, vacío o mostró la ventana que estaba encima.

Para volver al comportamiento anterior, apagá **Experimental**.

## En cualquier sistema

| Síntoma | Causa probable | Solución |
| --- | --- | --- |
| «ffmpeg terminó con error; el archivo puede faltar o estar incompleto» | `ffmpeg` falló al arrancar (pantalla, ventana o dispositivo inválidos) | Probá de nuevo con `--verbose` para ver el motivo. |
| «ya existe; usa --force» | El `--output` apunta a un archivo existente | Elegí otro nombre o agregá `--force`. |
| Los archivos pesan demasiado | La calidad **Alta** ronda 10 GB por hora en una Mac | Usá el preset **Normal** o **Pequeña** en Ajustes → Calidad. |
| El aviso de espacio o de archivo grande no aparece | El aviso está apagado, o ya se mostró en esa grabación | Revisá Ajustes → Avisos. Se muestran una sola vez por grabación. |
| Un ajuste no se aplicó | Falta apretar **Guardar** | Los cambios valen desde la próxima grabación y solo después de guardar. |
| macOS: no graba, no suena el micrófono o no llegan avisos | Permisos denegados en el primer arranque (macOS no los vuelve a pedir) | Ajustes → **Faltan permisos** → **Abrir Ajustes** y activá Ceibo Cap en el panel que se abre. |

Si el problema no está acá, abrí un issue en el repositorio con el sistema operativo, la versión y lo que dice el registro de `ffmpeg` con `--verbose`.
