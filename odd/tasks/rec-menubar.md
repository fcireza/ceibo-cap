# rec: menu-bar screen recorder (macOS first, Linux later)
Simplest possible UX; saves into a subfolder of the system Videos dir.

## Specs
- S1: "grabe la pantalla, con o sin audio del sistem o el mic"
- S2: "deje seleccionar el programa puntual sino" (record one specific app, otherwise the whole screen)
- S3: "la ux lo mas simple posible" (menu-bar app, one click to start/stop)
- S4: "lo guarda en una sub carpeta en la correspondiente a Video/ segun el sistema" (macOS: ~/Movies/Grabaciones; Linux: $XDG_VIDEOS_DIR/Grabaciones)
- S5: Decision: UX = menu-bar/tray app; platform order = Mac first, Linux after.

## Tasks
- [x] T1 (S3,S5) SwiftPM menu-bar app skeleton + .app bundling script, builds
- [~] T2 (code written, builds; not yet verified recording) (S1,S2,S4) ScreenCaptureKit recording: screen or app, system audio/mic toggles, saves to ~/Movies/Grabaciones
- [ ] T3 (S1-S4) Verify on this Mac (permissions, file plays, audio tracks)
- [ ] T4 (S4,S5) Linux backend (later, separate decision)

## Log
- L1: "bajemos a tierra un programa para mac/linux que grabe la pantalla, con o sin audio del sistem o el mic. y ademas deje seleccionar el porgrama puntual sino. es muy complejo? la.ux lo mas simple posible y lo guarda en una sub carpeta en la correspondiente a Video/ segun el sistema"
- L2: user chose UX "App de barra de menú / bandeja" and "Mac primero, Linux después".
- L3: stack changed from the Rust proposal to native Swift for macOS (SCRecordingOutput, macOS 15+, handles encoding + system audio + mic). Swift 6.4 / CLT available, macOS 26.7.
- L4: user asked "agrega una seccion de Setting para configurar calidad de Audio y Video". SCRecordingOutput has no bitrate option, so settings = resolution, fps, codec (H.264/HEVC) and audio quality (sample rate/channels), persisted in UserDefaults.
- L5: user approved improvements 1 (stable signing), 2 (left click toggles, right click menu), 3 (saved notification) and 4 (remember toggles). Agent was blocked by safety policy from touching ~/Library/Keychains; scripts/setup-signing.sh must be run by the user.
- L6: user chose to continue with quality presets (Pequena/Normal/Alta) while away from the Mac; fine settings moved under Ajustes > Avanzado.
- L7: user asked for a settings UX/UI and a daily-install-ready Mac app. Design directions written to ~/design/rec-settings/ (01 tabs, 02 single page, 03 popover); web design system (gentle-dot) intentionally not applied: native macOS look. Awaiting direction choice.
- L8: settings design 02 chosen with sections; "Avanzado" renamed to Personalizado then replaced by Video/Sonido sections; Guardar/Cancelar added; menu simplified to one "Ajustes…" entry; Avisos section added (guardada, iniciada[off], poco espacio <10GB, archivo grande 2/5/10GB, falta de permiso siempre). Implementation in Swift still pending.
