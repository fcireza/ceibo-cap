# ceibo: menu-bar screen recorder (macOS first, Linux later)
Simplest possible UX; saves into a subfolder of the system Videos dir.

## Specs
- S1: "grabe la pantalla, con o sin audio del sistem o el mic"
- S2: "deje seleccionar el programa puntual sino" (record one specific app, otherwise the whole screen)
- S3: "la ux lo mas simple posible" (menu-bar app, one click to start/stop)
- S4: "lo guarda en una sub carpeta en la correspondiente a Video/ segun el sistema" (macOS: ~/Movies/Grabaciones; Linux: $XDG_VIDEOS_DIR/Grabaciones)
- S5: Decision: UX = menu-bar/tray app; platform order = Mac first, Linux after.
- S6: "agrega una seccion de Setting para configurar calidad de Audio y Video" and "falta un save para guardar las config" (Settings window with explicit Guardar / Cancelar)
- S7: "vamos c9n la dos, pero dividido em secciones" (design/ceibo-settings 02-una-pagina.html: sections Calidad, Video, Sonido, Avisos, General; at ~/design/ceibo-settings/02-una-pagina.html)
- S8: "quita de la barra la seccion de Mostrar ulyima grabacion. y que los Ajustes figuren siempre, y si se levanta la Setting no queda en la grabacion" (no "Mostrar última grabación" in the menu; "Ajustes…" always present, also while recording; the Settings window must not appear in the recording)
- S9: "Que diga Salir, solamente" (menu item text is exactly "Salir"; quitting while recording stops and saves first)
- S10: notifications: guardada (on), iniciada (off by default), poco espacio (<10 GB free, on), archivo grande (2/5/10 GB, default 5, on), falta de permiso (always, with button to open System Settings)
- S11: "agrega un Salir"/"listo para un install cotidiano": launch at login, global shortcut ⌥⌘R, one-click left click, right click menu (menu design: ~/design/ceibo-settings/04-menu-barra.html)
- S12: "genera uma rama para linux y windows y trabaja ahi" (branch feat/linux-windows holds the Linux and Windows work; Rust workspace under rust/, packaging in linux/ and windows/)
- S13: Linux/Windows MVP scope (agreed here, to be confirmed by real-machine tests): Rust core with the same settings, presets, notification rules and output paths as the Mac app, plus a CLI recorder that drives ffmpeg (Linux: X11 x11grab + PulseAudio/PipeWire-pulse; Windows: gdigrab + dshow). Tray UI (Tauri), Wayland portal capture and Windows WASAPI loopback are later.
- S14: "soluciona esos problemas, como se ve las setting en esos sistemas? la idea es mantener algo similar siempre. ademas de sus barras de herramientas" (Linux/Windows get a tray/toolbar icon with the same menu items and order as the Mac app, and the SAME Settings window content; design in docs/design/05-plataformas.html, Settings body from docs/design/02-una-pagina.html)
- S15: Stack decision (from the intent "algo similar siempre"): Tauri 2 app crate `rust/crates/ceibo-app` reusing the approved HTML Settings design, official Tauri plugins for notifications, autostart and global shortcut; the Mac app stays native Swift.
- S16: Fix the listed Linux/Windows limitations: timestamps in local time; Windows records without system audio instead of failing (with a warning) until WASAPI loopback exists; tray UI, notifications, launch at login and global shortcut. Hardware-dependent items (Wayland portal capture, Windows WASAPI loopback) need real machines and come after.
- S17: "me interesa una extension para gnome" (GNOME Shell extension: native top-bar indicator that, unlike a tray icon, can tell left click from right click; same menu items and order as the Mac app; recording through the `ceibo` CLI; keybinding through GSettings so it also works on Wayland; Settings opened in the shared Tauri window)
- S18: "vamos.com todas las observaciomes, arrancando esas 4" (address every non-blocking observation of the native reviews, starting with the 4 flagged first: GNOME start hang, GNOME disable on lock, Tauri stop-before-finalize, macOS recordings folder fallback)

## Tasks
- [x] T1 (S3,S5) SwiftPM menu-bar app skeleton + .app bundling script, builds
- [~] T2 (code written, builds; not yet verified recording) (S1,S2,S4) ScreenCaptureKit recording: screen or app, system audio/mic toggles, saves to ~/Movies/Grabaciones
- [ ] T3 (S1-S4) Verify on this Mac (permissions, file plays, audio tracks)
- [x] T5 (commit 3f4ab4a; builds, runtime unverified) (S6,S7,S8,S9) Settings window (SwiftUI/AppKit) with sections + Guardar/Cancelar, simplified menu (Ajustes… always, no Mostrar última, Salir), window excluded from capture, Salir stops+saves
- [x] T6 (commit 0e8bbc6; builds, scratch-checked pure fns, runtime unverified) (S10) Notifications: iniciada/poco espacio/archivo grande/falta de permiso + toggles persisted
- [x] T7 (commit 0e8bbc6; runtime unverified) (S11) Launch at login (SMAppService) and global shortcut ⌥⌘R
- [x] T8 (icon + scripts/install.sh; install not run) (S11) Install script: copy to ~/Applications, icon
- [x] T9 (54 tests pass on macOS; clippy -D warnings and fmt clean; Linux/Windows compile unverified until CI) (S12,S13) rust/ workspace: ceibo-core (settings JSON, presets, quality, alert rules, paths, ffmpeg argument builder) + ceibo-cli, unit-tested on all OS
- [x] T10 (written, not yet run on GitHub) (S12) CI matrix (ubuntu, windows, macOS) for cargo fmt/clippy/test and packaging
- [x] T11 (linux script exercised locally on macOS for packaging mechanics; windows script unvalidated) (S12) linux/build.sh and windows/build.ps1 producing release files in dist/
- [x] T13 (commit daf2e62; tests, clippy, fmt green on macOS) (S16) ceibo-core fixes: local-time file names, RecordPlan with warnings (Windows degrades instead of failing)
- [x] T14 (builds on macOS; 19 app tests + UI logic check; tray, window, plugins untested on any OS) (S14,S15,S16) ceibo-app (Tauri 2): tray with the Mac menu, Settings window from the approved design with Guardar/Cancelar, notifications, autostart, global shortcut
- [~] T17 (code written, JS syntax + schema strict compile + scripts checked; untested on a real GNOME Shell) (S17) gnome-extension/: GNOME Shell extension (ESM, shell 46-50) + `ceibo-app --settings` mode + pack/install scripts; needs a real GNOME session to verify
- [x] T18 (S18) gnome-extension: start/settings hang, session-modes, readers vs disable, re-enable race, newest-file fallback, testable helpers
- [x] T19 (S18) ceibo-app: stopping state until ffmpeg finalizes, last_target after a successful start, tick/stop race, format_size boundary, recorder tests
- [x] T20 (S18) ceibo-cli/core: --output overwrite needs --force, warnings for ignored platform flags, record path tests with a fake ffmpeg
- [x] T21 (swift test unrunnable with Command Line Tools; wired for CI) (S18) macOS: recordings folder fallback, preset hints from values, --snapshot exits non-zero on failure, tests if feasible
- [~] T15 (implemented, `ceibo-core/src/loopback.rs`; never run on a real Windows) (S16) Windows WASAPI loopback system audio (needs a Windows machine)
- [~] T16 (implemented behind the `experimental` flag, PR #98; never run on a real Wayland session) (S16) Wayland capture through xdg-desktop-portal + PipeWire (needs a Linux machine)
- [ ] T12 (S13) Real-machine verification on Linux and Windows (needs the user's machines)
- [x] T4 (merged on main) (S4,S5) Linux backend (later, separate decision)

## Log
- L1: "bajemos a tierra un programa para mac/linux que grabe la pantalla, con o sin audio del sistem o el mic. y ademas deje seleccionar el porgrama puntual sino. es muy complejo? la.ux lo mas simple posible y lo guarda en una sub carpeta en la correspondiente a Video/ segun el sistema"
- L2: user chose UX "App de barra de menú / bandeja" and "Mac primero, Linux después".
- L3: stack changed from the Rust proposal to native Swift for macOS (SCRecordingOutput, macOS 15+, handles encoding + system audio + mic). Swift 6.4 / CLT available, macOS 26.7.
- L4: user asked "agrega una seccion de Setting para configurar calidad de Audio y Video". SCRecordingOutput has no bitrate option, so settings = resolution, fps, codec (H.264/HEVC) and audio quality (sample rate/channels), persisted in UserDefaults.
- L5: user approved improvements 1 (stable signing), 2 (left click toggles, right click menu), 3 (saved notification) and 4 (remember toggles). Agent was blocked by safety policy from touching ~/Library/Keychains; scripts/setup-signing.sh must be run by the user.
- L6: user chose to continue with quality presets (Pequena/Normal/Alta) while away from the Mac; fine settings moved under Ajustes > Avanzado.
- L7: user asked for a settings UX/UI and a daily-install-ready Mac app. Design directions written to ~/design/ceibo-settings/ (01 tabs, 02 single page, 03 popover); web design system (gentle-dot) intentionally not applied: native macOS look. Awaiting direction choice.
- L8: settings design 02 chosen with sections; "Avanzado" renamed to Personalizado then replaced by Video/Sonido sections; Guardar/Cancelar added; menu simplified to one "Ajustes…" entry; Avisos section added (guardada, iniciada[off], poco espacio <10GB, archivo grande 2/5/10GB, falta de permiso siempre). Implementation in Swift still pending.
- L9: user: "genera uma rama para linux y windows y trabaja ahi". Branch feat/linux-windows created from main (1b41011). Cannot run Linux/Windows here: logic is unit-tested on macOS and verified on GitHub runners via CI once pushed.
- L10: user: "soluciona esos problemas, como se ve las setting en esos sistemas? la idea es mantener algo similar siempre. ademas de sus barras de herramientas". Mockup docs/design/05-plataformas.html (also in the design canvas, rec-settings/05).
- L11: user: "bien, traeme el design de MacOs imolementado (todos). y tambien los demas sistema, me interesa una extension para gnome." Implemented-design captures in ~/design/rec-settings/implemented (macOS via `ceibo --snapshot`, Windows/Linux via the Tauri UI in headless Chrome).
- L12: user: "01 y 03 borralos, Ajustes sera la 02 en todos los sistemas" and "y el 04 menu de barra tambien". Artboards 01, 03 and 04 deleted from ~/design/rec-settings and docs/design; the remaining design is 02 (Settings, all systems) and 05 (per-system menu/tray).
- L13: user: "el 04 era para todos los sistemas no se borraba". I misread "y el 04 menu de barra tambien" as a deletion; 04-menu-barra.html restored (design dir and docs/design) and reworded as the menu for all systems. 01 and 03 stay deleted.
- L14: user: "implementa lo de macos". macOS Settings aligned to design 02: captions and preset hints from the design, "Archivo muy grande" picker before the switch, "Atajo" and "Falta un permiso" captions, and "Guardar en" with a working "Cambiar…" folder chooser (Prefs.recordingsPath; empty = ~/Movies/Grabaciones). Windows/Linux Tauri window still lacks "Cambiar…".
- L15: user: "generame tres demos una pos sistema, funcional. Barra > Ajustes". docs/design/gen_demos.py generates 06-demo-macos, 07-demo-windows, 08-demo-linux (one self-contained HTML each: bar/tray icon with click to record, right-click or caret menu, Ajustes window from design 02 with working Guardar/Cancelar, toasts, simulated sizes). Each has a #selftest hash that runs a scripted flow in headless Chrome.
- L16: user: "generame un logo con la flor de ceibo... No grabando: en gris. Grabando: en color con un punto rojo. ademas del logo un banner con nombre y subtitle". Three directions generated by docs/design/gen_brand.py into docs/design/brand and the design canvas: 09 Flor, 10 Racimo, 11 Pétalo en C (each with mark, menu-bar idle gray / recording color + red dot, app icon, small sizes, palette, banner "Ceibo — Grabador de pantalla de un clic"). Awaiting the chosen direction before replacing the app icon and menu-bar icons.
- L17: user: "como quedaria el C con racimo?". Two hybrids added: 12 (C with the cluster inside) and 13 (C opened upward as a calyx holding the cluster).
- L18: user: "y varias C una tras otra formando un ramo, naciendo desde el mismo punto inferior". Added 14 (fan of five C-shaped petals from one base point) and 15 (symmetric bouquet).
- L19: user: "me gusta el f pero achicaria el icono de rec". Direction F (14-logo-c-ramo-a) chosen; record dot radius reduced from 8 to 5 (of 100). Next: export final assets (app icon, menu-bar icons idle/recording, banner) and wire them into the apps.
- L20: user: "junta mas las C como si fuera sombras, semipegadas". Logo F rebuilt: five C petals only 11 degrees apart with decreasing opacity (35-100 percent), like trailing shadows from one base point.
- L21: user: "hermoso, usemos ese". Logo F (tight shadow-like C petals) adopted: brand/gen_assets.py is the single source for SVG/PNG assets; macOS app icon and menu-bar icons (gray idle, color + red dot recording, 3 petals), Tauri tray icons and ICO, GNOME extension icons and the README banner now use them. Tauri bundle identifier aligned to dev.fcireza.ceibo. NOTE: all work since the rename (including the macOS Settings alignment) lives on branch feat/linux-windows, not main.
- L22: user: "vamos con todas las observaciones, arrancando esas 4". Four parallel writers (disjoint surfaces) for T18-T21 after the native reviews of the five slices (all approved; core needed one correction, e676107).
- L23: user: "Ceibo Cap (Ceibo Capture)". Product renamed to Ceibo Cap (long form Ceibo Capture); repo fcireza/ceibo-cap; macOS bundle CeiboCap.app / CeiboCap.dmg, display name "Ceibo Cap". Kept on purpose: bundle id dev.fcireza.ceibo (permissions and settings survive), the `ceibo` CLI, the ceibo-app binary, crate and module names, the GNOME UUID ceibo@fcireza.github.io, CEIBO_* variables and the Ceibo Local Signing identity.
- L24: user: "mudame el design de la app al repo". The design moved from ~/design/rec-settings into the repo at design/ceibo-cap/ (flat artboards 02-15, design.json for the gentle-design canvas, generators, implemented screenshots and a brand gallery that points at brand/). docs/design was merged into it.
- L25: user: "borra lo deprecado y quedemos con lo que quedamos en la APP". Removed the discarded logo directions (artboards 09-13 and 15 and gen_brand.py; the chosen one is now 09-logo.html) and rewrote docs/PLATFORMS.md as a current status page instead of the original plan.
- L26: checkboxes reconciled against main, 2026-12-01. T4 evidence: Source/Desktop/crates/ceibo-core/src/record.rs:147 x11grab backend (Linux X11). T15 stays open although the WASAPI loopback code exists (Source/Desktop/crates/ceibo-core/src/loopback.rs:1): it needs a real Windows PC. T3, T12, T16 stay open (real machines).
- L27: checkboxes reconciled against main, 2026-12-29: T15 and T16 exist in code. T3, T12 and T17 stay open: they need the user on real machines.
