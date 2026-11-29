# Documentación de Ceibo Cap

[Español](README.md) | [English](../en/README.md)

Ceibo Cap (Ceibo Capture) es un grabador de pantalla de un clic para la barra de menú de macOS y la bandeja de Windows y Linux. Esta documentación explica cómo instalarlo, usarlo, configurarlo y desarrollarlo.

| Documento | Para qué sirve |
| --- | --- |
| [Instalación](install.md) | Instalar en macOS, Windows, Linux y GNOME; actualizar y quitar. |
| [Uso](usage.md) | El día a día: grabar, el menú, los atajos y dónde quedan los videos. |
| [Ajustes](settings.md) | Cada ajuste, sus valores, los presets y los valores por defecto. |
| [Línea de comandos](cli.md) | El comando `ceibo` de Windows y Linux, con ejemplos. |
| [Cómo funciona](how-it-works.md) | Arquitectura, captura por sistema, dónde se guardan los datos y privacidad. |
| [Solución de problemas](troubleshooting.md) | Síntomas, causas y soluciones. |
| [Desarrollo](development.md) | Compilar, probar, CI, releases, marca y diseño. |

Otros documentos del repositorio, en inglés: [Lanzar una versión](../RELEASING.md), [Linux y Windows](../PLATFORMS.md) y la [extensión de GNOME](../../gnome-extension/README.md).

## Estado en una línea

macOS es la plataforma más completa. Windows y Linux compilan y pasan los tests en CI, pero **todavía no se probaron en una máquina real**; Linux graba solo con X11 y el audio del sistema de Windows (WASAPI loopback) compila pero no se probó con sonido real.
