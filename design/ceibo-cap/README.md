# Design

The designs behind Ceibo Cap. They are mockups and demos, **not screenshots of the running apps**: the apps implement the same layout (macOS with native controls, Windows and Linux with the same web interface as the design).

| File | What it is |
| --- | --- |
| `02-una-pagina.html` | The Settings window, one page by sections (Quality, Video, Sound, Notices, General) with an explicit Save. The same on every system. |
| `04-menu-barra.html` | The bar menu, the same on every system (idle and recording). |
| `05-plataformas.html` | The menu and the Settings window next to each other on macOS, Windows and Linux, with how each system's bar differs. |
| `06-demo-macos.html`, `07-demo-windows.html`, `08-demo-linux.html` | One functional demo per system: click the icon to record, right click for the menu, Menu → Ajustes… for Settings with a working Save. Sizes are simulated. |
| `09`–`15` `-logo-*.html` | The logo directions explored (flower, bunch, C, hybrids, bouquet of C), kept for reference. The chosen one is **14, "F"**. |
| `brand-gallery.html` | The final brand files (logo, menu-bar icons, app icon, banner) from `../../brand/`. |
| `implemented/` | Screenshots of the real macOS Settings view and the Windows and Linux web interface. |
| `design.json` | The manifest the gentle-design canvas reads (open this folder as a design). |

## Regenerate

```sh
python3 design/ceibo-cap/gen_demos.py     # the three demos
python3 brand/gen_assets.py                            # logo, menu-bar icons, banner (needs Chrome)
```

`gen_demos.py` builds each demo from `02-una-pagina.html` and the real logo files in `brand/svg/`. Each demo has a `#selftest` mode that runs a scripted flow and prints the result in the page (used in headless Chrome); `#showcase` opens it with the menu and Settings visible, which is how the README images are made.

## Differences between the design and the apps

- On Windows and Linux the Tauri app has no "Cambiar…" folder button and shows "Falta ffmpeg" instead of "Falta un permiso"; the demos show it that way.
- The window list ("Grabar una ventana") is a placeholder in the apps.
- On macOS the Settings footer and switches in the README capture of the real view look inactive because it is rendered off-screen.
