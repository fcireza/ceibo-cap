import test from 'node:test';
import assert from 'node:assert/strict';
import {formatElapsed, formatSize, parseOutputPath, parseCeiboSettings, notifyFlags, parseUpdateOutput} from './lib.js';

test('formatElapsed', () => {
    assert.equal(formatElapsed(0), '00:00');
    assert.equal(formatElapsed(65), '01:05');
    assert.equal(formatElapsed(3600), '60:00');
});

test('formatSize', () => {
    assert.equal(formatSize(0), '1 KB');
    assert.equal(formatSize(1536), '2 KB');
    assert.equal(formatSize(1024 ** 2), '1.0 MB');
    assert.equal(formatSize(5.5 * 1024 ** 2), '5.5 MB');
    assert.equal(formatSize(2 * 1024 ** 3), '2.0 GB');
});

test('formatSize: 1023.9 KB no se muestra como 1024 KB', () => {
    assert.equal(formatSize(Math.round(1023.9 * 1024)), '1.0 MB');
    assert.equal(formatSize(1023 * 1024), '1023 KB');
});

test('parseOutputPath: contrato de stdout de `ceibo record`', () => {
    assert.equal(parseOutputPath('Archivo: /home/u/Videos/Grabaciones/a b.mp4'), '/home/u/Videos/Grabaciones/a b.mp4');
    assert.equal(parseOutputPath('Grabación guardada: /tmp/x.mp4  '), '/tmp/x.mp4');
    assert.equal(parseOutputPath('Grabando… Enter para detener'), null);
    assert.equal(parseOutputPath(' Archivo: /tmp/x.mp4'), null);
});

test('parseCeiboSettings: contrato JSON de `ceibo settings`', () => {
    const s = parseCeiboSettings('{"systemAudio":true,"mic":false,"notifyStart":true,"notifySaved":false}');
    assert.deepEqual(s, {systemAudio: true, mic: false, notifyStart: true, notifySaved: false});
    assert.equal(parseCeiboSettings(''), null);
    assert.equal(parseCeiboSettings('no es json'), null);
    assert.equal(parseCeiboSettings('[1]'), null);
    assert.equal(parseCeiboSettings(null), null);
});

test('notifyFlags: valores por defecto si falla la lectura', () => {
    assert.deepEqual(notifyFlags(null), {notifyStart: false, notifySaved: true});
    assert.deepEqual(notifyFlags({notifyStart: true, notifySaved: false}), {notifyStart: true, notifySaved: false});
    assert.deepEqual(notifyFlags({}), {notifyStart: false, notifySaved: true});
});

test('parseUpdateOutput separates the message from the download url', () => {
    assert.deepEqual(
        parseUpdateOutput('Hay una versión nueva: 0.2.0 (instalada: 0.1.0).\nhttps://github.com/x/y/releases/tag/v0.2.0\n'),
        ['Hay una versión nueva: 0.2.0 (instalada: 0.1.0).', 'https://github.com/x/y/releases/tag/v0.2.0']);
    assert.deepEqual(parseUpdateOutput('Estás al día (0.1.0).\n'), ['Estás al día (0.1.0).', null]);
    assert.deepEqual(parseUpdateOutput(''), ['No se pudo buscar actualizaciones.', null]);
});
