// Comprobación sin dependencias: `node ui/logic.test.js` (desde crates/ceibo-app). No corre en CI.
const assert = require('assert');
const L = require('./logic.js');

const presets = [
  { id: 'small', resolution: 'p720', fps: 15, codec: 'hevc', audio: 'medium' },
  { id: 'normal', resolution: 'p1080', fps: 30, codec: 'h264', audio: 'high' },
  { id: 'high', resolution: 'original', fps: 30, codec: 'h264', audio: 'high' },
];
const base = {
  resolution: 'original', fps: 30, codec: 'h264', audio: 'high', systemAudio: true, mic: false,
  notifySaved: true, notifyStart: false, notifyDisk: true, notifyBig: true, notifyBigGb: 5,
  launchAtLogin: false, revealOnStop: true, lastTarget: 'screen', saveDir: '', experimental: false,
};

assert.strictEqual(L.matchPreset(base, presets), 'high');
assert.strictEqual(L.matchPreset({ ...base, fps: 60 }, presets), null);
assert.strictEqual(L.matchPreset({ ...base, audio: 'low' }, presets), null);

const small = L.applyPreset(base, presets[0]);
assert.deepStrictEqual(
  [small.resolution, small.fps, small.codec, small.audio], ['p720', 15, 'hevc', 'medium']);
assert.strictEqual(small.mic, base.mic);
assert.strictEqual(base.resolution, 'original'); // no muta el original
assert.strictEqual(L.matchPreset(small, presets), 'small');

assert.strictEqual(L.isDirty(base, { ...base }), false);
assert.strictEqual(L.isDirty({ ...base, mic: true }, base), true);
assert.strictEqual(L.isDirty({ ...base, lastTarget: '0x1' }, base), false);
assert.strictEqual(L.isDirty({ ...base, notifyBigGb: 10 }, base), true);

assert.ok(L.hintFor('small').startsWith('720p'));
assert.ok(L.hintFor(null).startsWith('Personalizada'));
assert.deepStrictEqual(L.statusFor(true, false), { cls: 'dirty', text: 'Cambios sin guardar' });
assert.strictEqual(L.statusFor(false, true).cls, 'saved');
assert.deepStrictEqual(L.statusFor(false, false), { cls: '', text: 'Sin cambios' });
console.log('logic.js: ok');

// «Actualizaciones» (automáticas) es un ajuste editable: cambiarlo cuenta como cambio sin guardar.
assert.strictEqual(L.isDirty({ ...base, autoUpdate: false }, { ...base, autoUpdate: false }), false);
assert.strictEqual(L.isDirty({ ...base, autoUpdate: true }, { ...base, autoUpdate: false }), true);

// Contrato compartido (Source/contract/ceibo-contract.json): presets, pistas y valores por defecto.
const fs = require('fs');
const path = require('path');
const contract = JSON.parse(fs.readFileSync(
  path.join(__dirname, '..', '..', '..', '..', 'contract', 'ceibo-contract.json'), 'utf8'));
Object.entries(contract.presets).forEach(([id, p]) => {
  const mine = presets.find((x) => x.id === id);
  assert.ok(mine, `preset ${id} falta en el test`);
  assert.deepStrictEqual(
    [mine.resolution, mine.fps, mine.codec, mine.audio], [p.resolution, p.fps, p.codec, p.audio], id);
  assert.strictEqual(L.hintFor(id), p.hint, `hint de ${id}`);
});
assert.strictEqual(presets.length, Object.keys(contract.presets).length);
assert.strictEqual(L.hintFor(null), contract.customHint);
// Los valores por defecto de la ventana de prueba coinciden con el contrato.
Object.entries(contract.settings).forEach(([k, v]) => {
  if (k in base) assert.strictEqual(base[k], v.default, `default de ${k}`);
});
// Claves editables: todas existen en el contrato.
L.EDITABLE_KEYS.forEach((k) => assert.ok(k in contract.settings, `${k} falta en el contrato`));
assert.strictEqual(contract.settings.revealOnStop.default, true);
assert.ok(L.EDITABLE_KEYS.includes('revealOnStop'));
assert.strictEqual(base.revealOnStop, contract.settings.revealOnStop.default);
assert.strictEqual(L.isDirty({ ...base, revealOnStop: false }, base), true);
// «Guardar en»: `saveDir` vacío = carpeta por defecto (contrato); elegir otra cuenta como cambio sin guardar.
assert.strictEqual(contract.settings.saveDir.default, '');
assert.strictEqual(contract.settings.saveDir.swiftKey, 'recordingsPath');
assert.ok(L.EDITABLE_KEYS.includes('saveDir'));
assert.strictEqual(L.isDirty({ ...base, saveDir: '/media/a' }, base), true);
assert.strictEqual(L.isDirty({ ...base, saveDir: '' }, base), false);
// Las opciones de «Calidad de audio» del HTML usan los textos del contrato (sin deriva entre sistemas).
const html = fs.readFileSync(path.join(__dirname, 'index.html'), 'utf8');
Object.entries(contract.audioQualities).forEach(([id, q]) => {
  assert.ok(html.includes(`<option value="${id}">${q.label}</option>`), `index.html: etiqueta de audio ${id} distinta del contrato`);
});

console.log('logic.js contract: ok');

// Atajo editable: formato «Ctrl+Alt+R» desde un KeyboardEvent y valor por defecto del contrato.
const ev = (o) => ({ key: '', code: '', ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, ...o });
assert.deepStrictEqual(
  L.captureShortcut(ev({ key: 'k', code: 'KeyK', ctrlKey: true, shiftKey: true })),
  { kind: 'done', value: 'Ctrl+Shift+K' });
assert.deepStrictEqual(
  L.captureShortcut(ev({ key: 'r', code: 'KeyR', altKey: true, ctrlKey: true })),
  { kind: 'done', value: 'Ctrl+Alt+R' });
assert.deepStrictEqual(
  L.captureShortcut(ev({ key: 'a', code: 'KeyA', metaKey: true, shiftKey: true, altKey: true, ctrlKey: true })),
  { kind: 'done', value: 'Ctrl+Alt+Shift+Super+A' });
assert.strictEqual(L.captureShortcut(ev({ key: '5', code: 'Digit5', altKey: true })).value, 'Alt+5');
assert.strictEqual(L.captureShortcut(ev({ key: 'F12', code: 'F12', ctrlKey: true })).value, 'Ctrl+F12');
assert.strictEqual(L.captureShortcut(ev({ key: 'F9', code: 'F9', metaKey: true })).value, 'Super+F9');
// Sin Ctrl, Alt ni Super no vale (Shift solo tampoco).
assert.deepStrictEqual(L.captureShortcut(ev({ key: 'R', code: 'KeyR' })), { kind: 'need-modifier' });
assert.deepStrictEqual(L.captureShortcut(ev({ key: 'R', code: 'KeyR', shiftKey: true })), { kind: 'need-modifier' });
// Esc cancela; solo modificadores muestran lo pulsado; teclas no admitidas se avisan.
assert.deepStrictEqual(L.captureShortcut(ev({ key: 'Escape', code: 'Escape' })), { kind: 'cancel' });
assert.deepStrictEqual(L.captureShortcut(ev({ key: 'Escape', code: 'Escape', ctrlKey: true })), { kind: 'cancel' });
assert.deepStrictEqual(
  L.captureShortcut(ev({ key: 'Control', code: 'ControlLeft', ctrlKey: true })), { kind: 'mods', mods: 'Ctrl' });
assert.deepStrictEqual(
  L.captureShortcut(ev({ key: 'Shift', code: 'ShiftLeft', ctrlKey: true, shiftKey: true })),
  { kind: 'mods', mods: 'Ctrl+Shift' });
assert.deepStrictEqual(L.captureShortcut(ev({ key: ' ', code: 'Space', ctrlKey: true })), { kind: 'unsupported' });
assert.deepStrictEqual(L.captureShortcut(ev({ key: 'F13', code: 'F13', ctrlKey: true })), { kind: 'unsupported' });
// La letra sale de la tecla física: con otro idioma o con Alt (⌥ cambia e.key) sigue siendo la misma.
assert.strictEqual(L.captureShortcut(ev({ key: '®', code: 'KeyR', altKey: true })).value, 'Alt+R');
// Por sistema: lo que dice el contrato.
Object.entries(contract.settings.shortcut.defaultByOs).forEach(([os, v]) => {
  if (os !== 'macos') assert.strictEqual(L.defaultShortcut(os), v, `atajo de ${os}`);
});
assert.deepStrictEqual(Object.keys(L.DEFAULT_SHORTCUT_BY_OS).sort(), ['linux', 'windows']);
assert.ok(L.EDITABLE_KEYS.includes('shortcut'));
assert.strictEqual(L.isDirty({ ...base, shortcut: 'Ctrl+Shift+K' }, { ...base, shortcut: 'Ctrl+Alt+R' }), true);
assert.strictEqual(L.isDirty({ ...base, shortcut: 'Ctrl+Alt+R' }, { ...base, shortcut: 'Ctrl+Alt+R' }), false);
console.log('logic.js shortcut: ok');

// «Faltan requisitos» (diseño 02): una fila por requisito, oculto si no falta nada; el comando de
// instalación de la pista va en <code>.
assert.deepStrictEqual(L.requirementsView([]), { hidden: true, rows: [] });
assert.deepStrictEqual(L.requirementsView(null), { hidden: true, rows: [] });
const reqView = L.requirementsView([
  { id: 'ffmpeg', title: 'ffmpeg', hint: 'Instalalo con winget install ffmpeg (Windows) o con tu gestor de paquetes (Linux)' },
  { id: 'x11-utils', title: 'x11-utils', hint: 'Trae xprop y xwininfo; la lista de ventanas la necesita. sudo apt install x11-utils' },
  { id: 'x11', title: 'Sesión X11', hint: 'Wayland no está soportado todavía: ceibo-app no puede grabar ahí' },
]);
assert.strictEqual(reqView.hidden, false);
assert.deepStrictEqual(reqView.rows.map((r) => r.id), ['ffmpeg', 'x11-utils', 'x11']);
assert.deepStrictEqual(reqView.rows[0].parts, [
  { text: 'Instalalo con ', code: false }, { text: 'winget install ffmpeg', code: true },
  { text: ' (Windows) o con tu gestor de paquetes (Linux)', code: false }]);
assert.deepStrictEqual(reqView.rows[1].parts.filter((p) => p.code).map((p) => p.text), ['sudo apt install x11-utils']);
assert.deepStrictEqual(reqView.rows[2].parts, [{ text: 'Wayland no está soportado todavía: ceibo-app no puede grabar ahí', code: false }]);
assert.strictEqual(reqView.rows[2].title, 'Sesión X11');
console.log('logic.js requisitos: ok');

// «Guardar en» + «Cambiar…» (diseño 02): vacío muestra la carpeta por defecto; lo elegido es un
// borrador (Guardar/Cancelar); una carpeta no disponible vuelve a la por defecto con el aviso de macOS.
assert.strictEqual(L.saveDirLabel('', '/home/a/Videos/Grabaciones'), '/home/a/Videos/Grabaciones');
assert.strictEqual(L.saveDirLabel(undefined, '/home/a/Videos/Grabaciones'), '/home/a/Videos/Grabaciones');
assert.strictEqual(L.saveDirLabel('/media/a', '/home/a/Videos/Grabaciones'), '/media/a');
assert.deepStrictEqual(L.applyPick('', { kind: 'picked', path: '/media/a', notice: null }),
  { draft: '/media/a', notice: null, manual: false });
const unavailableNotice = 'La carpeta elegida no está disponible; se usa /home/a/Videos/Grabaciones.';
assert.deepStrictEqual(L.applyPick('/media/a', { kind: 'picked', path: '', notice: unavailableNotice }),
  { draft: '', notice: unavailableNotice, manual: false });
assert.deepStrictEqual(L.applyPick('/media/a', { kind: 'cancelled', path: '', notice: null }),
  { draft: '/media/a', notice: null, manual: false });
assert.deepStrictEqual(L.applyPick('/media/a', { kind: 'unavailable', path: '', notice: 'Sin selector' }),
  { draft: '/media/a', notice: 'Sin selector', manual: true });
// La fila del HTML es la del diseño: texto de la carpeta y el botón «Cambiar…» habilitado.
assert.ok(/<span>Guardar en<small id="dir"><\/small>.*<\/span><button type="button" class="btn" id="choose">Cambiar…<\/button><\/div>/.test(html));
assert.ok(html.includes('data-key="saveDir"'), 'el campo manual entra en el estado sin guardar');
const picked = { ...base, saveDir: L.applyPick(base.saveDir, { kind: 'picked', path: '/media/a' }).draft };
assert.strictEqual(L.isDirty(picked, base), true);
assert.strictEqual(L.isDirty({ ...picked, saveDir: base.saveDir }, base), false, 'Cancelar vuelve al guardado');
console.log('logic.js guardar en: ok');

// «Experimental» (S6): apagado por defecto, editable, sección plegada al final con aviso y la lista de lo que desbloquea, con el sistema de cada una.
assert.strictEqual(contract.settings.experimental.default, false);
assert.deepStrictEqual(contract.settings.experimental.platforms, ['windows', 'linux']);
assert.ok(L.EDITABLE_KEYS.includes('experimental'));
assert.strictEqual(L.isDirty({ ...base, experimental: true }, { ...base, experimental: false }), true);
assert.strictEqual(L.isDirty({ ...base, experimental: false }, { ...base, experimental: false }), false);
assert.strictEqual(L.EXPERIMENTAL_UPCOMING, undefined, 'ya no son «próximamente»: existen (sin verificar)');
assert.deepStrictEqual(L.EXPERIMENTAL_FEATURES, [
  { name: 'Audio por app', where: 'Windows y Linux X11' },
  { name: 'Ventana tapada en Windows', where: 'Windows' },
  { name: 'Captura de Wayland', where: 'Linux' },
]);
const expAt = html.indexOf('<details class="sec exp">');
assert.ok(expAt > html.lastIndexOf('<details class="sec"'), 'Experimental es la última sección y está plegada');
const exp = html.slice(expAt, html.indexOf('</details>', expAt));
assert.ok(exp.includes('<h2 id="h-x">Experimental</h2>'));
assert.ok(exp.includes('data-key="experimental" type="checkbox" role="switch"'));
assert.ok(exp.includes('Estas funciones no se verificaron en máquinas reales. Pueden fallar o dejar grabaciones vacías.'));
L.EXPERIMENTAL_FEATURES.forEach((f) => assert.ok(exp.includes(`<li>${f.name} <span class="muted">(${f.where})</span></li>`), f.name));
assert.ok(!exp.includes('próximamente'), 'la sección no dice «próximamente»');
console.log('logic.js experimental: ok');
