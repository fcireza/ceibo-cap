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
  launchAtLogin: false, lastTarget: 'screen',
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
