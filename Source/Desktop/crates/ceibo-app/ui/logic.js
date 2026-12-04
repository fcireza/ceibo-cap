// Lógica pura de Ajustes (sin DOM ni Tauri): presets, valores personalizados y cambios sin guardar.
(function (root) {
  'use strict';

  // Todo lo que edita la ventana. `lastTarget` lo maneja el menú y no cuenta como cambio.
  const EDITABLE_KEYS = [
    'resolution', 'fps', 'codec', 'audio', 'systemAudio', 'mic',
    'notifySaved', 'notifyStart', 'notifyDisk', 'notifyBig', 'notifyBigGb', 'launchAtLogin', 'autoUpdate',
    'revealOnStop', 'shortcut', 'saveDir', 'experimental',
  ];

  // Lo que desbloquea el ajuste «Experimental» y en qué sistema (existe, pero no se verificó en máquinas reales).
  const EXPERIMENTAL_FEATURES = [
    { name: 'Audio por app', where: 'Windows y Linux X11' },
    { name: 'Ventana tapada en Windows', where: 'Windows' },
    { name: 'Captura de Wayland', where: 'Linux' },
  ];
  const QUALITY_KEYS = ['resolution', 'fps', 'codec', 'audio'];

  const HINTS = {
    small: '720p · 15 fps · HEVC · audio medio. El más liviano.',
    normal: '1080p · 30 fps · H.264 · audio alto. Equilibrado.',
    high: 'Resolución original · 30 fps · H.264. ≈10 GB por hora (medido en tu Mac).',
    custom: 'Personalizada: elegiste valores de video o audio a mano.',
  };

  // Id del preset cuyos cuatro valores coinciden, o null si está personalizado.
  function matchPreset(values, presets) {
    const m = presets.find((p) => QUALITY_KEYS.every((k) => p[k] === values[k]));
    return m ? m.id : null;
  }

  // Copia de `values` con los cuatro valores del preset aplicados.
  function applyPreset(values, preset) {
    const out = Object.assign({}, values);
    QUALITY_KEYS.forEach((k) => { out[k] = preset[k]; });
    return out;
  }

  function isDirty(draft, saved) {
    return EDITABLE_KEYS.some((k) => draft[k] !== saved[k]);
  }

  function hintFor(presetId) {
    return HINTS[presetId] || HINTS.custom;
  }

  // Estado del pie: punto de color y texto.
  function statusFor(dirty, justSaved) {
    if (dirty) return { cls: 'dirty', text: 'Cambios sin guardar' };
    if (justSaved) return { cls: 'saved', text: 'Guardado. Se aplica en la próxima grabación.' };
    return { cls: '', text: 'Sin cambios' };
  }

  // Atajo predeterminado por sistema (`settings.shortcut.defaultByOs` del contrato); macOS usa otra app.
  const DEFAULT_SHORTCUT_BY_OS = { windows: 'Ctrl+Alt+R', linux: 'Ctrl+Alt+R' };

  function defaultShortcut(os) {
    return DEFAULT_SHORTCUT_BY_OS[os] || DEFAULT_SHORTCUT_BY_OS.linux;
  }

  const MODIFIER_KEYS = ['Control', 'Alt', 'Shift', 'Meta', 'AltGraph', 'OS'];

  // Modificadores pulsados, en palabras y en el orden canónico: «Ctrl+Alt».
  function shortcutMods(e) {
    return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super']
      .filter(Boolean).join('+');
  }

  // Tecla principal: letra, dígito o F1–F12 (según la posición física, no el idioma); si no, null.
  function shortcutMainKey(e) {
    const code = String(e.code || '');
    let m = /^Key([A-Z])$/.exec(code) || /^Digit([0-9])$/.exec(code);
    if (m) return m[1];
    m = /^F([1-9]|1[0-2])$/.exec(code);
    return m ? code : null;
  }

  // Un KeyboardEvent mientras se graba el atajo → qué hacer:
  //  cancel (Esc) · mods (solo modificadores, para mostrar lo pulsado) · need-modifier (falta Ctrl, Alt o Super)
  //  · unsupported (tecla que no sirve) · done (value: «Ctrl+Alt+R»).
  function captureShortcut(e) {
    if (e.key === 'Escape') return { kind: 'cancel' };
    const mods = shortcutMods(e);
    if (MODIFIER_KEYS.includes(e.key)) return { kind: 'mods', mods };
    if (!(e.ctrlKey || e.altKey || e.metaKey)) return { kind: 'need-modifier' };
    const main = shortcutMainKey(e);
    if (!main) return { kind: 'unsupported' };
    return { kind: 'done', value: mods + '+' + main };
  }

  // Comandos de instalación que la pista muestra en <code> (diseño 02).
  const INSTALL_COMMAND = /(winget install \S+|sudo apt install \S+)/;

  // Pista partida en texto y comandos: [{ text, code }].
  function hintParts(hint) {
    return String(hint || '').split(INSTALL_COMMAND).filter((t) => t !== '')
      .map((text) => ({ text, code: new RegExp('^' + INSTALL_COMMAND.source + '$').test(text) }));
  }

  // «Faltan requisitos» (Windows y Linux): lo que devuelve el comando `requirements`
  // ([{ id, title, hint }]) → filas a dibujar; oculto cuando no falta nada. No oculta otros ajustes.
  function requirementsView(missing) {
    const rows = (Array.isArray(missing) ? missing : [])
      .map((r) => ({ id: String(r.id), title: String(r.title), parts: hintParts(r.hint) }));
    return { hidden: rows.length === 0, rows };
  }

  // «Guardar en»: la carpeta del borrador o, si está vacía, la carpeta por defecto.
  function saveDirLabel(saveDir, defaultDir) {
    const v = typeof saveDir === 'string' ? saveDir.trim() : '';
    return v || String(defaultDir || '');
  }

  // Respuesta de `pick_save_dir` ({ kind, path, notice }) → { draft, notice, manual }: el nuevo
  // borrador de `saveDir` (sin cambios si se canceló), el aviso a mostrar y si hay que ofrecer el
  // campo para escribir la ruta (no hay selector de carpetas).
  function applyPick(saveDir, result) {
    const r = result || {};
    if (r.kind === 'picked') return { draft: String(r.path || ''), notice: r.notice || null, manual: false };
    if (r.kind === 'unavailable') return { draft: saveDir, notice: r.notice || null, manual: true };
    return { draft: saveDir, notice: null, manual: false };
  }

  const api = { EXPERIMENTAL_FEATURES, saveDirLabel, applyPick, requirementsView, hintParts, DEFAULT_SHORTCUT_BY_OS, defaultShortcut, shortcutMods, shortcutMainKey, captureShortcut, EDITABLE_KEYS, QUALITY_KEYS, matchPreset, applyPreset, isDirty, hintFor, statusFor };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.CeiboLogic = api;
})(typeof window !== 'undefined' ? window : globalThis);
