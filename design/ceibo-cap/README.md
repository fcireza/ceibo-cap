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

- On Windows and Linux the Tauri app has no "Cambiar…" folder button and shows "Falta ffmpeg" instead of "Falta un permiso"; the demos show it that way.
- "Todas las ventanas" exists on macOS and Linux (planned: T10); on Windows an app with several windows lists one entry per window for now (T11). The "Faltan permisos" notice and the hidden Sonido / Video / Calidad (screen permission), Micrófono and Notificaciones settings exist only on macOS (the only system with OS permission prompts); the macOS demo simulates them.
- On macOS the Settings footer and switches in the README capture of the real view look inactive because it is rendered off-screen.
