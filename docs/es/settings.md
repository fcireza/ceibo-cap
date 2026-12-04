# Ajustes

Una sola ventana, con las mismas secciones en todos los sistemas y un **Guardar** explícito: los cambios no se aplican hasta que lo apretás, y **Cancelar** vuelve a lo último guardado. Se aplican desde la próxima grabación.

## Presets de calidad

| Preset | Resolución | Cuadros | Códec | Audio | Para qué |
| --- | --- | --- | --- | --- | --- |
| **Pequeña** | 720p | 15 fps | HEVC | 24 kHz estéreo | El archivo más liviano. |
| **Normal** | 1080p | 30 fps | H.264 | 48 kHz estéreo | Equilibrado. |
| **Alta** | Original | 30 fps | H.264 | 48 kHz estéreo | Máxima fidelidad. Una grabación medida en una Mac pesó cerca de 10 GB por hora; no es una garantía. |

Si cambiás a mano un valor de Video o Sonido, la calidad pasa a **Personalizada**. La calidad por defecto es **Alta**.

## Cada ajuste

| Sección | Ajuste | Valores | Por defecto |
| --- | --- | --- | --- |
| Video | Resolución | Original, 1080p, 720p | Original |
| Video | Fotogramas por segundo | 15, 30, 60 | 30 |
| Video | Códec | H.264 (el más compatible), HEVC (archivos más chicos) | H.264 |
| Sonido | Audio del sistema | sí / no | sí |
| Sonido | Micrófono | sí / no | no |
| Sonido | Calidad de audio | Alta (48 kHz estéreo), Media (24 kHz estéreo), Baja (16 kHz mono) | Alta |
| Avisos | Grabación guardada | sí / no | sí |
| Avisos | Grabación iniciada | sí / no | no |
| Avisos | Poco espacio en disco | sí / no (avisa con menos de 10 GB libres) | sí |
| Avisos | Archivo muy grande | sí / no, y el tamaño: 2, 5 o 10 GB | sí, 5 GB |
| Avisos | Falta un permiso (o `ffmpeg`) | siempre | siempre |
| General | Atajo | editable; ⌥⌘R en macOS, Ctrl+Alt+R en Windows y Linux. **macOS:** clic en la tecla, presioná la combinación nueva (hace falta ⌘, ⌥ o ⌃; Esc cancela) y **Guardar**; ⌘Q, ⌘W, ⌘H y ⌘M están reservados por el sistema. **Windows y Linux:** clic en la tecla y pulsá la combinación (al menos Ctrl, Alt o Super; Esc cancela), o `ceibo-app settings set shortcut "Ctrl+Shift+K"` (modificadores Ctrl, Alt, Shift, Super y una letra, un dígito o F1–F12; si no es válido sale con código 2). En GNOME la extensión lo sigue. **Restablecer** vuelve al predeterminado | ⌥⌘R (macOS), Ctrl+Alt+R (Windows y Linux) |
| General | Abrir al iniciar sesión | sí / no | no |
| General | Actualizaciones (automáticas: se instalan al cerrar la app) | sí / no | no |
| General | Guardar en | carpeta de destino: **Cambiar…** abre el selector de carpetas del sistema (macOS: Finder; Windows: el diálogo de carpetas; Linux: `zenity` o, si no está, `kdialog`; sin ninguno, la ventana ofrece escribir la ruta completa). Como los demás ajustes, se aplica con **Guardar** y **Cancelar** lo deshace. Se guarda como `recordingsPath` (macOS) o `saveDir` (Windows y Linux; vacío = la carpeta por defecto). `ceibo-app settings set save-dir "/ruta/completa"` (o `D:\Videos`); `""` vuelve a la carpeta por defecto; una ruta relativa sale con código 2 | `~/Movies/Grabaciones` (macOS), `Videos\Grabaciones` (Windows), la carpeta de Videos de XDG + `Grabaciones` (Linux) |
| General | Mostrar la carpeta al detener | al guardar la grabación abre su carpeta: Finder con el archivo seleccionado (macOS), el Explorador con el archivo seleccionado (Windows) o el gestor de archivos en la carpeta (Linux). `ceibo-app settings set reveal-on-stop on\|off` | activado |

La extensión de GNOME sigue estos mismos ajustes: también muestra la carpeta al detener, abre y vigila (poco espacio en disco) la carpeta de **Guardar en** y avisa de poco espacio en disco y de archivos muy grandes.

Si la carpeta elegida se borra, se desmonta o no se puede escribir, Ceibo Cap graba en la carpeta por defecto y avisa «Carpeta no disponible · La carpeta elegida no está disponible; se usa <carpeta por defecto>.»: una vez por apertura de la app en macOS, en la bandeja de Windows y Linux y en la extensión de GNOME (la extensión avisa otra vez si cambiás la carpeta); `ceibo-app record` lo escribe en stderr como `Aviso: …` en cada ejecución. El ajuste no se borra: cuando la carpeta vuelve, se usa otra vez. En Windows y Linux una carpeta que no existe no se crea (macOS sí la crea si puede): crear una ruta escrita a mano dejaría carpetas sueltas en el punto de montaje de un disco desconectado.

Los interruptores **Audio del sistema** y **Micrófono** del menú son atajos a los mismos ajustes.

## Experimental (Windows y Linux)

La última sección de Ajustes, **Experimental** (plegada), tiene un interruptor **apagado por defecto**. Desbloquea funciones que **existen pero no se verificaron en máquinas reales** (solo CI y simulaciones): pueden fallar o dejar grabaciones vacías. La sección las lista con el sistema de cada una:

| Función | Sistema | Qué hace |
| --- | --- | --- |
| **Audio por app** | Windows y Linux X11 | Graba solo el sonido de la app cuya ventana elegiste. Windows: process loopback de WASAPI (la versión mínima de Windows no está confirmada; se detecta en ejecución y, si no se puede, se graba el audio del sistema). Linux: `pactl` busca el sink input de la app y `parec --monitor-stream` lo captura; nunca cambia tu ruteo de audio, la app ya tiene que estar sonando y necesita `pulseaudio-utils` (fila opcional en **Faltan requisitos**). Si no se puede armar, se graba todo el audio del sistema. |
| **Ventana tapada en Windows** | Windows | Graba una ventana con Windows Graphics Capture, así que otra ventana encima no se ve; `gdigrab` sigue siendo el valor por defecto y el respaldo si no arranca (el arranque puede tardar unos segundos antes del respaldo). |
| **Captura de Wayland** | Linux | En una sesión Wayland graba con xdg-desktop-portal ScreenCast + PipeWire + `gst-launch-1.0`; el selector del sistema elige qué grabar (no hay lista de ventanas). Necesita `gst-launch-1.0` con el elemento `pipewiresrc` y `ffmpeg`, no X11. |

El aviso de la sección dice «Estas funciones no se verificaron en máquinas reales. Pueden fallar o dejar grabaciones vacías.» Se activa con el interruptor (y **Guardar**) o sin ventana con `ceibo-app settings set experimental true|false` (también `on|off`; otro valor sale con código 2). Se guarda como `experimental` (Windows y Linux; un valor que no es booleano se lee como apagado). La extensión de GNOME lo vuelve a leer al abrir el menú y antes de grabar en Wayland. macOS no tiene este ajuste. Si algo falla, mirá [qué reportar](troubleshooting.md#funciones-experimentales-qué-reportar-si-fallan).

## Permisos (macOS)

Al abrirse por primera vez, Ceibo Cap pide los permisos que necesita, en secuencia: **Grabación de pantalla**, **Micrófono** y **Notificaciones**. El aviso de pantalla no espera tu respuesta: Ceibo Cap la espera hasta 60 s (o hasta que la des) antes de pedir el micrófono, y después las notificaciones. Un permiso denegado no se vuelve a pedir (macOS lo ignora). Si falta alguno, Ajustes muestra arriba el bloque **Faltan permisos**, solo con una fila y un botón **Abrir Ajustes** por permiso (sin párrafo explicativo), que abre el panel correspondiente de Ajustes del Sistema. El micrófono solo se lista si activaste la opción **Micrófono**. El bloque se actualiza al abrir Ajustes y al volver a la app, y desaparece cuando están todos. Mientras falta un permiso, los ajustes que dependen de él están ocultos: sin **Grabación de pantalla**, las secciones **Calidad**, **Sonido** y **Video** (el selector Claro/Auto/Oscuro siempre se ve); sin permiso de **Micrófono**, la fila **Micrófono**; sin **Notificaciones**, esa sección. En el menú, **Audio del sistema** se oculta sin **Grabación de pantalla** y **Micrófono** sin su permiso. Vuelven a aparecer cuando lo das; ocultar nunca cambia los valores guardados. Windows y Linux no piden permisos del sistema.

## Faltan requisitos (Windows y Linux)

Ceibo Cap no puede instalar las herramientas del sistema que usa. Si falta alguna, Ajustes muestra arriba el bloque **Faltan requisitos**, con una fila por herramienta y cómo instalarla, sin botones:

| Fila | Cuándo aparece | Cómo se quita |
| --- | --- | --- |
| **ffmpeg** | Windows y Linux, si `ffmpeg` no está en el `PATH` | `winget install ffmpeg` (Windows) o el gestor de paquetes (Linux, por ejemplo `sudo apt install ffmpeg`) |
| **x11-utils** | Linux con X11, si falta `xprop` o `xwininfo` (la lista de ventanas de «Grabar una app» los necesita) | `sudo apt install x11-utils` |
| **Sesión X11** | Linux en una sesión Wayland con **Experimental** apagado (ahí la captura no funciona) | Cerrar sesión y entrar con X11, o activar **Experimental** |
| **GStreamer con PipeWire** | Linux en una sesión Wayland con **Experimental** encendido, si falta `gst-launch-1.0` o `gst-inspect-1.0` (reemplaza a la fila **Sesión X11**; el elemento `pipewiresrc` se comprueba al empezar a grabar) | `sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire` |
| **pulseaudio-utils (opcional)** | Linux X11 con **Experimental** encendido, si falta `pactl` o `parec` (opcional: sin él se graba todo el audio del sistema) | `sudo apt install pulseaudio-utils` |

El bloque se actualiza al abrir Ajustes y cada vez que la ventana recupera el foco (instalás `ffmpeg`, volvés a la ventana y la fila se va) y desaparece cuando no falta nada. A diferencia de **Faltan permisos** de macOS, no oculta ningún ajuste. Mientras la lista de ventanas sale vacía porque falta una herramienta, **Grabar una app** del menú muestra una sola línea deshabilitada: **Falta xprop (paquete x11-utils)** en Linux, **No se pudo listar ventanas** en Windows. `ceibo-app requirements --json` imprime lo mismo.

## Dónde se guardan

Ver [Cómo funciona](how-it-works.md#dónde-se-guardan-los-datos).
