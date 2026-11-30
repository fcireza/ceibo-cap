// Lógica pura de Ajustes (sin DOM ni Tauri): presets, valores personalizados y cambios sin guardar.
(function (root) {
  'use strict';

  // Todo lo que edita la ventana. `lastTarget` lo maneja el menú y no cuenta como cambio.
  const EDITABLE_KEYS = [
    'resolution', 'fps', 'codec', 'audio', 'systemAudio', 'mic',
    'notifySaved', 'notifyStart', 'notifyDisk', 'notifyBig', 'notifyBigGb', 'launchAtLogin', 'autoUpdate',
    'revealOnStop',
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

  const api = { EDITABLE_KEYS, QUALITY_KEYS, matchPreset, applyPreset, isDirty, hintFor, statusFor };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.CeiboLogic = api;
})(typeof window !== 'undefined' ? window : globalThis);
