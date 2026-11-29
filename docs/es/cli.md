# Línea de comandos

El comando `ceibo` existe en **Windows y Linux** (en macOS se usa la app de la barra de menú). Comparte el archivo de ajustes con la app de bandeja: lo que cambies en uno se ve en el otro.

```
ceibo settings                      Muestra los ajustes actuales en JSON
ceibo settings set <clave> <valor>  Cambia un ajuste
ceibo record [opciones]             Graba (termina con Enter o con --seconds)
ceibo dry-run [opciones]            Muestra el comando ffmpeg sin ejecutarlo
ceibo update [--json|--install]     Busca una versión nueva (usa la CLI `gh`); --install la instala
ceibo version                       Muestra la versión
ceibo help                          Muestra la ayuda
```

## Claves de `settings set`

| Clave | Valores |
| --- | --- |
| `quality` | `small`, `normal`, `high` (aplica el preset completo) |
| `resolution` | `original`, `1080`, `720` |
| `fps` | `15`, `30`, `60` |
| `codec` | `h264`, `hevc` |
| `audio` | `high`, `medium`, `low` |
| `system-audio`, `mic` | `on`, `off` |
| `notify-saved`, `notify-start`, `notify-disk`, `notify-big` | `on`, `off` |
| `notify-big-gb` | `2`, `5`, `10` |
| `launch-at-login` | `on`, `off` (solo guarda el valor) |
| `auto-update` | `on`, `off` (actualizar solo: baja la versión nueva y la instala al cerrar la app) |
| `appearance` | `light`, `auto`, `dark` (Claro, Auto, Oscuro; la ventana de Ajustes lo aplica al abrirse) |

Los booleanos también aceptan `true/false`, `yes/no`, `si/sí` y `1/0`. Un valor inválido sale con código 2 y un mensaje que lista las opciones.

## Opciones de `record` y `dry-run`

| Opción | Qué hace |
| --- | --- |
| `--window <id-o-título>` | Graba una ventana (Linux: id X11; Windows: título). |
| `--seconds N` | Detiene la grabación tras N segundos. |
| `--display :0.0` | Pantalla X11 (solo Linux). En Windows se ignora y avisa. |
| `--mic-device NOMBRE` | Micrófono `dshow` (solo Windows). En Linux se ignora y avisa. |
| `--output RUTA` | Archivo de salida (por defecto, la carpeta `Grabaciones` con el nombre por fecha). |
| `--force` | Permite sobrescribir un `--output` que ya existe. Sin ella, un archivo existente es un error. |
| `--os linux\|windows` | Solo `dry-run`: simula otro sistema. |
| `--verbose` | Muestra el registro de `ffmpeg`. |

Sin `--seconds`, la grabación termina al apretar **Enter**. Si la entrada estándar está cerrada (scripts, cron), no se cuenta como Enter: la grabación sigue hasta cumplir `--seconds`.

## Ejemplos

```sh
ceibo settings set quality normal       # 1080p, 30 fps, H.264
ceibo settings set mic on
ceibo record --seconds 30               # graba 30 segundos
ceibo record --output ~/clase.mp4 --force
ceibo dry-run --os windows              # ver el comando de ffmpeg para Windows
```

## Variables de entorno

| Variable | Efecto |
| --- | --- |
| `CEIBO_SETTINGS_PATH` | Usa otro archivo de ajustes (útil para pruebas). |
| `CEIBO_MIC_DEVICE` | Dispositivo de micrófono para la app de bandeja en Windows. |

## Códigos de salida

| Código | Significado |
| --- | --- |
| 0 | Todo bien. |
| 1 | Error al ejecutar (por ejemplo, `ffmpeg` terminó con error o no está instalado). |
| 2 | Entrada inválida (opción, valor o archivo existente sin `--force`). |

En Windows, con el audio del sistema activado, la CLI lo captura por loopback WASAPI (lo que suena por la salida de audio predeterminada). Si no puede abrir la captura, escribe un aviso en la salida de error y graba sin él. `dry-run` no abre la captura y muestra el aviso.
