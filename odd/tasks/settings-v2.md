# settings-v2: softer watermark, collapsed sections, reveal the recording on stop, notification state
Apply the approved design (design/ceibo-cap/02-una-pagina.html) to the real apps and fix the macOS notifications.

## Specs
- S1: "Cuando paro la grabacion debe figurar la carpeta donde se guardo. Es configurable este punto desde Ajustes -> General (por default - true)" — new setting `revealOnStop` (default true) with a General row "Mostrar la carpeta al detener · Abre la carpeta con la grabación terminada" (design 02); when a recording is saved and the setting is on, the app opens the recordings folder with the new file selected (macOS Finder reveal; Windows Explorer select; Linux file manager on the folder).
- S2: "El logo en ajustes, hacelo mas transparente. o los ajustes mas opaco." — watermark opacity .17 → .09 and cards 86 % → 93 % opaque (design 02 and the demos are already updated; the macOS view and the Tauri UI follow).
- S3: "Todos los Details Cerrados, menos general." — only General open by default; Sonido, Video and Notificaciones closed (Calidad is not a collapsible section).
- S4: "No veo que lleguen las notificaciones Sytem" — macOS: the app requests only `.alert` authorization and ignores the result and the errors of `add(...)`. Show the real authorization state in Ajustes → Notificaciones (for example "macOS tiene las notificaciones desactivadas para Ceibo Cap" with a button that opens System Settings → Notifications), request authorization properly, and log errors. A duplicate bundle (`~/Applications/CeiboCap.app` next to `/Applications/Ceibo Cap.app`, same bundle id) may also confuse macOS: mention it in docs/*/troubleshooting.md.
- S5: "aplica los cambios" (after the design review in the canvas).
- S6: the shared contract `Source/contract/ceibo-contract.json` gets `settings.revealOnStop.default = true` (already added); every platform's tests read it.

- S7: Design comment 9tio9kur on 02-una-pagina.html (element `kbd` "⌥⌘R" of the General "Atajo" row): "Que sea esitable, en todos los sitemas. Con este por default" — the shortcut is editable on every system, with the current one as the default (design: click the key, press the new combination, Esc cancels, "Restablecer" returns to the default; the hidden field `shortcut` joins the dirty-state logic). Per-system defaults: macOS ⌥⌘R, Windows and Linux Ctrl+Alt+R; GNOME uses the GSettings key `toggle-recording`.

- S8: "que la misma app pida todos los permisos necesarios al instalar/abrir. en caso de que no los de que deje un mensaje en Ajustes y saque la seccion correspondiente." — on first open the macOS app requests every permission it needs (screen recording, microphone, notifications); when one is missing, Ajustes shows a "Faltan permisos" notice (design 02) with, per missing permission, a button that opens the matching System Settings pane; the notice disappears when everything is granted. (Interpretation of "saque la sección correspondiente": open the matching System Settings section.) Windows and Linux need no OS permission prompts.
- S9: "En las barras de herramiemtas de los distintos sistemas en Grabar o Deter, debe figirar el Acceso rapido por command. para que el usuario este al tanto" — the menu items Grabar pantalla completa and Detener grabación show the saved shortcut on every system (macOS menu, Tauri tray menu, GNOME popup menu); design 04 and the demos show it.

## Tasks
- [ ] T1 (S1,S2,S3,S4) macOS Swift app. Surface: Source/macOS/**, docs/en/troubleshooting.md, docs/es/troubleshooting.md, docs/en/settings.md, docs/es/settings.md.
- [ ] T2 (S1,S2,S3,S6) Desktop (Tauri UI + Rust settings + tray recorder) and the GNOME golden fixture. Surface: Source/Desktop/**, Extensions/GNOME/fixtures/**.
- [ ] T4 (S7) Editable shortcut in the apps (the contract has `settings.shortcut.defaultByOs`; macOS stores symbols such as ⌥⌘R, Windows and Linux store "Ctrl+Alt+R"): macOS (Carbon hotkey re-registration, Prefs key `shortcut`, validation: at least one modifier), Tauri (global-shortcut plugin re-registration, settings key `shortcut`), GNOME (the extension reads/writes `toggle-recording` and the settings window edits it through `ceibo-app settings set shortcut`), contract key and tests. Not started: needs the approved design.
- [ ] T5 (S8) macOS: request screen recording, microphone and notification permissions at first open; permission status model (pure, tested); "Faltan permisos" block in Ajustes with deep links; refresh when the window appears and when the app becomes active.
- [ ] T6 (S9) Menus: macOS NSMenu key equivalent display or right-aligned shortcut text on the record/stop items, Tauri tray menu accelerators, GNOME popup menu item with the shortcut label; the shortcut shown is the saved one and updates after a save.
- [ ] T3 Review (native), PR, CI, merge; then confirm with the user how the macOS result looks.

## Log
- L1: user message (2026-11-30) after the first design review: items 1–5 plus "Para los ultmios puntos abre el design"; the design was edited and opened in the canvas; then "aplica los cambios".
- L2: Item 1 (the white circle with a stop square left of the Ceibo icon) is not drawn by Ceibo: the app creates one NSStatusItem and only /Applications/Ceibo Cap.app runs; most probably the macOS recording control. Not part of this work.
