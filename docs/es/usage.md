# Uso

## Grabar y detener

1. **Clic en el ícono** de la barra de menú (o de la bandeja): empieza a grabar lo último que elegiste (la primera vez, la pantalla completa).
2. El ícono pasa de **gris** a **color con un punto rojo** y muestra el cronómetro.
3. **Otro clic** detiene y guarda. Si activaste el aviso, llega una notificación con el nombre y el peso del archivo.

El atajo global también alterna: **⌥⌘R** en macOS y **Ctrl+Alt+R** en Windows y Linux.

En Windows y Linux hay un solo ícono por usuario: si abrís la app otra vez mientras ya está en la bandeja, se abre **Ajustes**.

## El menú

Clic derecho sobre el ícono (en Linux, sin la extensión de GNOME, un clic). Es el mismo en todos los sistemas:

| Ítem | Qué hace |
| --- | --- |
| **Grabar pantalla completa** | Graba toda la pantalla (en macOS con varios monitores, el que tiene el puntero). Lleva una ✓ si es el destino actual. En todos los sistemas muestra a la derecha el atajo guardado (por ejemplo `⌥⌘R` en macOS o `Ctrl+Alt+R` en Windows y Linux), y lo mismo hace **Detener grabación**. |
| **Grabar una app** | Elige una app (macOS) o una ventana (Windows y Linux). En macOS cada app abierta aparece una sola vez; una app con más de una ventana abre un submenú con **Todas las ventanas** (graba la app entera) y una entrada por título de ventana (hasta 15, los títulos largos se acortan). El título de una ventana de navegador es su pestaña activa. La app lleva una ✓ cuando ella o una de sus ventanas es el destino actual. Una sola ventana se graba como esa ventana, pero el audio sigue siendo de toda la app (limitación de ScreenCaptureKit: captura el sonido de la app, no el de la ventana). Si la ventana ya no existe al volver a grabar, se graba la app; si la app ya no está, la pantalla. Solo se listan las ventanas a la vista: las de otros Spaces o minimizadas no aparecen. En Windows y Linux (X11) cada app aparece una sola vez; una app con más de una ventana abre un submenú con una entrada por título de ventana (hasta 15), y una app con una sola ventana la graba directamente. En Windows y Linux el submenú empieza además con **Todas las ventanas**, que graba el área de pantalla que cubre todas las ventanas visibles de la app, así que también se captura lo que haya dentro de esa área (ffmpeg no puede grabar solo las ventanas de una app). Una ventana se graba con gdigrab en Windows y con x11grab en Linux. En Wayland la lista está vacía (con la captura experimental de Wayland activada, elige el selector del sistema). La lista se actualiza al abrir o reconstruir el menú. |
| **Audio del sistema** | Activa o desactiva lo que suena en el equipo. En macOS aparece solo con el permiso de **Grabación de pantalla**. |
| **Micrófono** | Activa o desactiva tu voz. En macOS aparece solo con el permiso de **Micrófono**. |
| **Actualizar a X ●** | Solo aparece cuando hay una versión nueva (con un punto naranja), justo después de **Ajustes…**, y no mientras grabás. En macOS lo muestra Sparkle cuando encuentra una versión nueva (al abrirse la app y una vez al día, si la búsqueda automática está activada); un clic abre el diálogo de Sparkle para instalarla, que sale en español en un sistema en español y en inglés en los demás. Desaparece cuando la versión ya está instalada. En macOS además está siempre **Buscar actualizaciones…** (Sparkle), deshabilitado mientras grabás. En Windows y Linux la app busca al abrirse y una vez al día, y avisa una sola vez por versión; en Ajustes figura la versión instalada y la nueva. Busca en la API pública de GitHub y descarga del release con `curl` (en Windows `curl.exe`, que viene desde Windows 10, o PowerShell si no está), sin cuenta ni sesión. Si GitHub limita las consultas o no hay conexión, ese día no avisa. **Actualizar a X** descarga el paquete, verifica la firma del release (`SHA256SUMS.sig`) y el SHA-256 contra `SHA256SUMS`, instala y reinicia la app (no mientras grabás: si empezás a grabar durante la descarga, se instala al cerrar la app). Con el switch **Actualizaciones** activado, la descarga se hace sola y se instala al cerrar la app. Si algo falla (sin `curl` ni PowerShell, sin conexión, firma o suma que no coincide, carpeta sin permiso de escritura), avisa y abre la página de descarga; una descarga automática que falla se reintenta en la próxima búsqueda. Si lo que falla es la instalación, queda la versión que tenías y la app avisa al volver a abrirse. La copia instalada con Homebrew en Linux no se actualiza desde la app: te pide correr `brew upgrade ceibo-cap`. La extensión de GNOME no se actualiza sola: se instala a mano desde el release. |
| **Abrir carpeta de grabaciones** | Abre la carpeta de destino. |
| **Ajustes…** | Abre la ventana de [Ajustes](settings.md). Siempre disponible, también grabando; en macOS la ventana no sale en el video. |
| **Salir** | Cierra Ceibo Cap. Si estás grabando, primero detiene y guarda. |

Mientras graba, el menú muestra **Detener grabación mm:ss** (con el atajo guardado a la derecha, como en **Grabar pantalla completa**) en lugar de las opciones de grabar, y esconde **Audio del sistema** y **Micrófono** (se eligen antes de empezar). En Windows y Linux, después de detener, durante unos segundos dice **Guardando…** hasta que el archivo se cierra del todo; macOS no muestra ese ítem.

Cómo se ve en Windows y Linux (imágenes del diseño, no capturas de la app; los requisitos que faltan son simulados):

<p align="center"><img src="../images/design-windows.png" alt="Ceibo Cap en Windows: bandeja, menú con «Grabar una app» desplegado, y Ajustes con «Faltan requisitos»" width="760"></p>

<p align="center"><img src="../images/design-linux.png" alt="Ceibo Cap en GNOME: panel superior, menú con «Falta xprop (paquete x11-utils)», y Ajustes con «Faltan requisitos»" width="760"></p>

## Dónde quedan los videos

| Sistema | Carpeta por defecto |
| --- | --- |
| macOS | `~/Movies/Grabaciones` |
| Windows | `Videos\Grabaciones` |
| Linux | la carpeta de Videos de XDG, dentro de `Grabaciones` |

En los tres sistemas se puede cambiar en Ajustes → General → Guardar en (**Cambiar…**). **Abrir carpeta de grabaciones** abre esa carpeta; si no está disponible, la por defecto con un aviso.

Los archivos se llaman `ceibo-AAAA-MM-DD_HH-mm-ss.mp4`.

## Avisos

Se configuran en Ajustes → Avisos: grabación guardada, grabación iniciada, poco espacio en disco (menos de 10 GB libres), archivo muy grande (2, 5 o 10 GB) y falta de un permiso o de `ffmpeg`. Los de espacio y tamaño se muestran una sola vez por grabación.
