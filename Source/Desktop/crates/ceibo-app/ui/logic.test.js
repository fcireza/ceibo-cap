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
  launchAtLogin: false, revealOnStop: true, lastTarget: 'screen',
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
console.log('logic.js contract: ok');
