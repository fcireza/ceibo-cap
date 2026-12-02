# Design

The designs behind Ceibo Cap. They are mockups and demos, **not screenshots of the running apps**: the apps implement the same layout (macOS with native controls, Windows and Linux with the same web interface as the design).

| File | What it is |
| --- | --- |
| `02-una-pagina.html` | The Settings window, one page by sections (Quality, General, Sound, Video, Notifications) with an explicit Save. The same on every system. |
| `04-menu-barra.html` | The bar menu, the same on every system (idle and recording). |
| `06-demo-macos.html`, `07-demo-windows.html`, `08-demo-linux.html` | One functional demo per system: click the icon to record, right click for the menu, Menu → Ajustes… for Settings with a working Save. Sizes are simulated. |
| `09-logo.html` | The chosen logo (a bunch of C-shaped petals fading like shadows) with the desktop and the mobile banner. Explored and discarded directions live in the git history. |
| `brand-gallery.html` | The final brand files (logo, menu-bar icons, app icon, banner) from `../../brand/`. |
| `implemented/` | Screenshots of the real macOS Settings view and the Windows and Linux web interface. |
| `design.json` | The manifest the gentle-design canvas reads (open this folder as a design). |

## Regenerate

```sh
python3 design/ceibo-cap/gen_demos.py     # the three demos
python3 brand/gen_assets.py                            # logo, menu-bar icons, banner (needs Chrome)
```

`gen_demos.py` builds each demo from `02-una-pagina.html` and the real logo files in `brand/svg/`. Each demo has a `#selftest` mode that runs a scripted flow and prints the result in the page (used in headless Chrome); `#showcase` opens it in the light theme with the menu and Settings visible; `#showcase-apps` does the same with the idle menu and the «Grabar una app» submenus expanded. The README images (`docs/images/design-*.png`) are headless-Chrome screenshots of `#showcase-apps` at 960×615, device scale factor 2.

## Differences between the design and the apps

- "Guardar en" with "Cambiar…" is the same enabled row on macOS, Windows and Linux (design 02). The demos simulate the folder picker by cycling sample folders; the last one is unavailable and falls back to the default folder with the macOS app's notice («Carpeta no disponible» · «La carpeta elegida no está disponible; se usa …»). The Windows and Linux apps do not have the button yet (design ahead of the code).
- On Windows and Linux the Notificaciones row reads "Falta ffmpeg" instead of "Falta un permiso".
- "Faltan requisitos" (Windows and Linux; the analogue of macOS "Faltan permisos", same card and orange outline): one row per missing tool with its install command and no buttons — ffmpeg (Windows and Linux), x11-utils (Linux X11: xprop and xwininfo list the windows) and Sesión X11 (Linux, when the session is Wayland). It disappears when nothing is missing and hides no other setting. Design 02 shows all three rows labelled by system; the Windows demo simulates a missing ffmpeg, the Linux demo ffmpeg and x11-utils (the Wayland row appears with the demo's Sesión selector; "Simular: … instalado" clears the block). Design 04: while the window list is empty because a tool is missing, "Grabar una app" shows one disabled line («Falta xprop (paquete x11-utils)» on Linux, «No se pudo listar ventanas» on Windows). Not implemented in the apps yet.
- macOS menu: "Audio del sistema" is hidden until the screen permission is granted and "Micrófono" until the microphone permission is granted (design 04; the macOS demo hides them while the simulated "Faltan permisos" rows are present). Windows and Linux never hide them. Not implemented in the app yet.
- "Todas las ventanas" exists on macOS, Windows and Linux (on Windows and Linux it records the screen area covering the app's visible windows). The "Faltan permisos" notice and the hidden Sonido / Video / Calidad (screen permission), Micrófono and Notificaciones settings exist only on macOS (the only system with OS permission prompts); the macOS demo simulates them.
- On macOS the Settings footer and switches in the README capture of the real view look inactive because it is rendered off-screen.
