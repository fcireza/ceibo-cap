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
| General | Guardar en | carpeta de destino (solo macOS) | `~/Movies/Grabaciones` |
| General | Mostrar la carpeta al detener | al guardar la grabación abre su carpeta: Finder con el archivo seleccionado (macOS), el Explorador con el archivo seleccionado (Windows) o el gestor de archivos en la carpeta (Linux). `ceibo-app settings set reveal-on-stop on\|off` | activado |

La extensión de GNOME sigue estos mismos ajustes: también muestra la carpeta al detener y avisa de poco espacio en disco y de archivos muy grandes.

Si la carpeta elegida en macOS se borra o se desmonta, Ceibo Cap vuelve a la carpeta por defecto y lo avisa una vez.

Los interruptores **Audio del sistema** y **Micrófono** del menú son atajos a los mismos ajustes.

## Permisos (macOS)

Al abrirse por primera vez, Ceibo Cap pide los permisos que necesita, en secuencia: **Grabación de pantalla**, **Micrófono** y **Notificaciones**. El aviso de pantalla no espera tu respuesta: Ceibo Cap la espera hasta 60 s (o hasta que la des) antes de pedir el micrófono, y después las notificaciones. Un permiso denegado no se vuelve a pedir (macOS lo ignora). Si falta alguno, Ajustes muestra arriba el bloque **Faltan permisos**, solo con una fila y un botón **Abrir Ajustes** por permiso (sin párrafo explicativo), que abre el panel correspondiente de Ajustes del Sistema. El micrófono solo se lista si activaste la opción **Micrófono**. El bloque se actualiza al abrir Ajustes y al volver a la app, y desaparece cuando están todos. Mientras falta un permiso, los ajustes que dependen de él están ocultos: sin **Grabación de pantalla**, las secciones **Calidad**, **Sonido** y **Video** (el selector Claro/Auto/Oscuro siempre se ve); sin permiso de **Micrófono**, la fila **Micrófono**; sin **Notificaciones**, esa sección. En el menú, **Audio del sistema** se oculta sin **Grabación de pantalla** y **Micrófono** sin su permiso. Vuelven a aparecer cuando lo das; ocultar nunca cambia los valores guardados. Windows y Linux no piden permisos del sistema.

## Dónde se guardan

Ver [Cómo funciona](how-it-works.md#dónde-se-guardan-los-datos).
