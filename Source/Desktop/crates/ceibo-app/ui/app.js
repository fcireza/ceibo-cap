// Ventana de Ajustes: une los controles con los comandos de Tauri. La lógica está en logic.js.
(function () {
  'use strict';
  const L = window.CeiboLogic;
  const invoke = window.__TAURI__.core.invoke;
  const f = document.getElementById('f');
  const status = document.getElementById('status');
  const msg = document.getElementById('msg');
  const save = document.getElementById('save');
  const cancel = document.getElementById('cancel');
  const hint = document.getElementById('hint');
  const controls = Array.from(f.querySelectorAll('[data-key]'));
  const radios = Array.from(f.elements.q);

  const themeButtons = Array.from(document.querySelectorAll('.theme button'));
  function showTheme(a) {
    if (a === 'auto' || !a) document.documentElement.removeAttribute('data-theme');
    else document.documentElement.setAttribute('data-theme', a);
    themeButtons.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.t === (a || 'auto'))));
  }
  themeButtons.forEach((b) => b.addEventListener('click', async () => {
    const a = b.dataset.t;
    try {
      await invoke('set_appearance', { appearance: a });
      showTheme(a);
      // Se aplica al instante: no cuenta como cambio pendiente.
      if (saved) saved.appearance = a;
      if (draft) draft.appearance = a;
    } catch (err) {
      msg.textContent = String(err);
    }
  }));

  // Versión instalada y, si hay, la nueva con su punto naranja (lo que encontró la app al abrirse).
  async function showVersion() {
    const info = await invoke('get_update_info');
    const ver = document.getElementById('ver');
    ver.textContent = 'Versión ' + info.current;
    document.getElementById('upd-new').hidden = !info.available;
    if (info.available) {
      document.getElementById('upd-ver').textContent = 'Versión ' + info.available + ' disponible';
      const sep = document.createTextNode(' · ');
      const span = document.createElement('span');
      span.className = 'newv';
      span.append(info.available + ' disponible');
      const dot = document.createElement('i');
      dot.className = 'nw';
      span.append(dot);
      ver.append(sep, span);
    }
  }

  // «Faltan requisitos»: se vuelve a preguntar al abrir y al recuperar el foco (instalar ffmpeg y
  // volver a la ventana lo limpia).
  const reqs = document.getElementById('reqs');
  const reqRows = document.getElementById('reqs-rows');
  async function showRequirements() {
    const view = L.requirementsView(await invoke('requirements'));
    reqRows.replaceChildren(...view.rows.map((r) => {
      const row = document.createElement('div');
      row.className = 'row';
      row.dataset.req = r.id;
      const span = document.createElement('span');
      span.append(r.title);
      const small = document.createElement('small');
      r.parts.forEach((p) => {
        if (!p.code) { small.append(p.text); return; }
        const code = document.createElement('code');
        code.textContent = p.text;
        small.append(code);
      });
      span.append(small);
      row.append(span);
      return row;
    }));
    reqs.hidden = view.hidden;
  }

  // Atajo: botón con el kbd, campo oculto (data-key="shortcut") y «Restablecer».
  const sc = document.getElementById('sc');
  const scKbd = sc.querySelector('kbd');
  const scReset = document.getElementById('sc-reset');
  const scField = f.querySelector('[data-key="shortcut"]');
  let scDefault = L.defaultShortcut('linux');
  const scHelp = 'Presioná las teclas…';

  function scShow() {
    const v = scField.value;
    scKbd.textContent = v;
    sc.setAttribute('aria-label', 'Atajo actual ' + v + '. Clic para cambiarlo');
    scReset.hidden = v === scDefault;
  }
  function scStop() {
    sc.classList.remove('rec');
    document.removeEventListener('keydown', scKey, true);
    scShow();
  }
  function scKey(e) {
    e.preventDefault();
    e.stopPropagation();
    const r = L.captureShortcut(e);
    if (r.kind === 'cancel') { scStop(); return; }
    if (r.kind === 'mods') { scKbd.textContent = r.mods || scHelp; return; }
    if (r.kind === 'need-modifier') { scKbd.textContent = 'Sumá Ctrl, Alt o Super'; return; }
    if (r.kind === 'unsupported') { scKbd.textContent = 'Usá una letra, un número o F1–F12'; return; }
    scField.value = r.value;
    scStop();
    scField.dispatchEvent(new Event('change', { bubbles: true }));
  }
  sc.addEventListener('click', () => {
    if (sc.classList.contains('rec')) return;
    sc.classList.add('rec');
    scKbd.textContent = scHelp;
    document.addEventListener('keydown', scKey, true);
  });
  sc.addEventListener('blur', () => { if (sc.classList.contains('rec')) scStop(); });
  scReset.addEventListener('click', () => {
    scField.value = scDefault;
    scShow();
    scField.dispatchEvent(new Event('change', { bubbles: true }));
  });

  // «Guardar en»: texto de la carpeta, «Cambiar…» (selector del sistema) y, si no hay selector,
  // un campo para escribir la ruta (data-key="saveDir", entra en Guardar/Cancelar como los demás).
  const dirText = document.getElementById('dir');
  const dirInput = document.getElementById('dir-input');
  const choose = document.getElementById('choose');
  let defaultDir = '';
  choose.addEventListener('click', async () => {
    if (!draft) return;
    choose.disabled = true;
    try {
      const r = L.applyPick(draft.saveDir, await invoke('pick_save_dir', { current: draft.saveDir || '' }));
      if (r.manual) dirInput.hidden = false;
      draft.saveDir = r.draft;
      justSaved = false;
      render();
      if (r.notice) msg.textContent = r.notice;
      if (r.manual) dirInput.focus();
    } catch (err) {
      msg.textContent = String(err);
    } finally {
      choose.disabled = false;
    }
  });
  // Enter en el campo de la ruta no envía el formulario (recargaría la ventana).
  f.addEventListener('submit', (e) => e.preventDefault());

  let presets = [];
  let saved = null; // lo guardado en disco
  let draft = null; // lo que muestran los controles
  let justSaved = false;

  function keyOf(c) { return c.getAttribute('data-key'); }

  function render() {
    controls.forEach((c) => {
      const v = draft[keyOf(c)];
      if (c.type === 'checkbox') c.checked = !!v; else c.value = String(v);
    });
    scShow();
    dirText.textContent = L.saveDirLabel(draft.saveDir, defaultDir);
    const preset = L.matchPreset(draft, presets);
    radios.forEach((r) => { r.checked = r.value === preset; });
    hint.textContent = L.hintFor(preset);
    const dirty = L.isDirty(draft, saved);
    const s = L.statusFor(dirty, justSaved);
    status.className = 'status ' + s.cls;
    msg.textContent = s.text;
    save.disabled = cancel.disabled = !dirty;
  }

  async function load() {
    const [settings, login] = await Promise.all([invoke('get_settings'), invoke('get_launch_at_login')]);
    saved = Object.assign({}, settings, { launchAtLogin: login });
    draft = Object.assign({}, saved);
    justSaved = false;
    showTheme(saved.appearance);
    render();
  }

  f.addEventListener('change', (e) => {
    const t = e.target;
    justSaved = false;
    if (t.name === 'q') {
      draft = L.applyPreset(draft, presets.find((p) => p.id === t.value));
    } else if (t.hasAttribute('data-key')) {
      draft[keyOf(t)] = t.type === 'checkbox' ? t.checked
        : t.getAttribute('data-type') === 'number' ? Number(t.value) : t.value;
    }
    render();
  });

  save.addEventListener('click', async () => {
    try {
      const r = await invoke('save_settings', { settings: draft });
      saved = Object.assign({}, r.settings);
      draft = Object.assign({}, saved);
      justSaved = true;
      render();
      if (r.warning) msg.textContent = r.warning;
    } catch (err) {
      msg.textContent = String(err);
    }
  });

  cancel.addEventListener('click', () => {
    draft = Object.assign({}, saved);
    justSaved = false;
    render();
  });

  // Si el menú cambió Audio del sistema o Micrófono con la ventana abierta y no hay
  // cambios pendientes, vuelve a leer al recuperar el foco.
  window.addEventListener('focus', () => {
    if (saved && !L.isDirty(draft, saved)) load().catch(() => {});
    showVersion().catch(() => {});
    showRequirements().catch(() => {});
  });

  (async function init() {
    const [p, dir, os] = await Promise.all([
      invoke('get_presets'), invoke('get_recordings_dir'), invoke('get_platform'),
    ]);
    presets = p;
    scDefault = L.defaultShortcut(os);
    await showVersion();
    showRequirements().catch(() => {});
    defaultDir = dir;
    await load();
  })().catch((err) => { msg.textContent = String(err); });
})();
