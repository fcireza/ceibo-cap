// SPDX-FileCopyrightText: 2026 Federico Cireza
// SPDX-License-Identifier: GPL-2.0-or-later
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {formatElapsed, formatSize, parseOutputPath, parseCeiboSettings, notifyFlags, parseUpdateInfo, menuVisibility, recordingSupport, experimentalEnabled, nextExperimental, WAYLAND_PICKER_LABEL, shortcutToAccelerator, shortcutLabel, acceleratorNeedsUpdate, parseWindowList, recordArgv, lastTargetForApp, lastTargetToArgs, resolveLastTarget, TARGET_GONE_MESSAGE, appIsLastTarget, alertsToRaise, LOW_DISK_THRESHOLD_BYTES, NO_WINDOWS_LABEL, ALL_WINDOWS_LABEL, parseRequirements, emptyWindowsLabel, MISSING_XPROP_LABEL, resolveSaveDir, saveDirCandidate, saveDirNoticeToShow, SAVE_DIR_UNAVAILABLE_TITLE, isWaylandSession, closeAtOnce} from './lib.js';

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

test('parseOutputPath: contrato de stdout de `ceibo-app record`', () => {
    assert.equal(parseOutputPath('Archivo: /home/u/Videos/Grabaciones/a b.mp4'), '/home/u/Videos/Grabaciones/a b.mp4');
    assert.equal(parseOutputPath('Grabación guardada: /tmp/x.mp4  '), '/tmp/x.mp4');
    assert.equal(parseOutputPath('Grabando… Enter para detener'), null);
    assert.equal(parseOutputPath(' Archivo: /tmp/x.mp4'), null);
});

test('parseCeiboSettings: contrato JSON de `ceibo-app settings`', () => {
    const s = parseCeiboSettings('{"systemAudio":true,"mic":false,"notifyStart":true,"notifySaved":false}');
    assert.deepEqual(s, {systemAudio: true, mic: false, notifyStart: true, notifySaved: false});
    assert.equal(parseCeiboSettings(''), null);
    assert.equal(parseCeiboSettings('no es json'), null);
    assert.equal(parseCeiboSettings('[1]'), null);
    assert.equal(parseCeiboSettings(null), null);
});

test('notifyFlags: valores por defecto si falla la lectura', () => {
    assert.deepEqual(notifyFlags(null), {notifyStart: false, notifySaved: true, notifyBig: true, notifyBigGb: 5, notifyDisk: true, revealOnStop: true});
    assert.deepEqual(notifyFlags({notifyStart: true, notifySaved: false}), {notifyStart: true, notifySaved: false, notifyBig: true, notifyBigGb: 5, notifyDisk: true, revealOnStop: true});
    assert.deepEqual(notifyFlags({}), {notifyStart: false, notifySaved: true, notifyBig: true, notifyBigGb: 5, notifyDisk: true, revealOnStop: true});
});

test('parseUpdateInfo returns the new version only when one is available', () => {
    assert.deepEqual(
        parseUpdateInfo('{"available":true,"current":"0.1.0","latest":"0.2.0","url":"https://x/y"}'),
        {version: '0.2.0', url: 'https://x/y'});
    assert.equal(parseUpdateInfo('{"available":false,"current":"0.1.0","latest":null,"url":null}'), null);
    assert.equal(parseUpdateInfo('Estás al día (0.1.0).'), null);
    assert.equal(parseUpdateInfo(''), null);
});

test('menuVisibility: recording hides targets, audio switches and the update item', () => {
    assert.deepEqual(menuVisibility(false, {version: '0.2.0'}), {stop: false, targets: true, audio: true, update: true});
    assert.deepEqual(menuVisibility(false, null), {stop: false, targets: true, audio: true, update: false});
    assert.deepEqual(menuVisibility(true, {version: '0.2.0'}), {stop: true, targets: false, audio: false, update: false});
});

test('recordingSupport: Wayland no puede grabar y explica por qué', () => {
    assert.deepEqual(recordingSupport(true), {
        allowed: false,
        reason: 'En Wayland la captura es experimental: activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece.',
    });
});

test('recordingSupport: X11 puede grabar y no hay motivo', () => {
    assert.deepEqual(recordingSupport(false), {allowed: true, reason: null});
});

test('recordingSupport: Wayland sin el ajuste experimental sigue rechazando con el mismo texto', () => {
    const refusal = {allowed: false, reason: 'En Wayland la captura es experimental: activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece.'};
    for (const flag of [undefined, false, null, 'true', 1, 'si'])
        assert.deepEqual(recordingSupport(true, flag), refusal, String(flag));
    assert.deepEqual(recordingSupport(true), refusal);
});

test('recordingSupport: Wayland con experimental=true delega en el portal (selector del sistema)', () => {
    assert.deepEqual(recordingSupport(true, true), {allowed: true, reason: null, portal: true});
});

test('recordingSupport: en X11 el ajuste experimental no cambia nada', () => {
    for (const flag of [undefined, false, true])
        assert.deepEqual(recordingSupport(false, flag), {allowed: true, reason: null});
});

test('nextExperimental: una lectura correcta manda (también para apagarlo)', () => {
    assert.equal(nextExperimental(true, {experimental: false}), false);
    assert.equal(nextExperimental(false, {experimental: true}), true);
    assert.equal(nextExperimental(true, {experimental: true}), true);
    assert.equal(nextExperimental(true, {}), false);
    assert.equal(nextExperimental(true, {experimental: 'true'}), false);
});

test('nextExperimental: un fallo de lectura conserva el último valor conocido', () => {
    for (const failed of [null, undefined, [], 'x', 7]) {
        assert.equal(nextExperimental(true, failed), true, String(failed));
        assert.equal(nextExperimental(false, failed), false, String(failed));
    }
    assert.equal(nextExperimental(undefined, null), false);
});

test('experimentalEnabled: solo el booleano true de `ceibo-app settings` lo activa', () => {
    assert.equal(experimentalEnabled(parseCeiboSettings(fixture('settings.json'))), false);
    assert.equal(experimentalEnabled({experimental: true}), true);
    for (const bad of [null, undefined, {}, {experimental: 'true'}, {experimental: 1}, {experimental: false}])
        assert.equal(experimentalEnabled(bad), false);
    assert.match(WAYLAND_PICKER_LABEL, /sistema/);
});

// --- Contrato con `ceibo-app`: los fixtures de ./fixtures son la salida exacta (ver fixtures/README.md).
// El mismo conjunto lo compara byte a byte Source/Desktop/crates/ceibo-app/tests/subcommands.rs.
const fixture = name => readFileSync(new URL(`./fixtures/${name}`, import.meta.url), 'utf8');
const SAMPLE_PATH = '/home/u/Videos/Grabaciones/a b.mp4';
const SAMPLE_VERSION = '0.1.0';
const withSamples = text => text.replaceAll('{OUTPUT}', SAMPLE_PATH).replaceAll('{CURRENT}', SAMPLE_VERSION);
const lines = text => text.split('\n').filter(l => l !== '');

test('contrato record: stdout de éxito informa la ruta en las líneas Archivo: y Grabación guardada:', () => {
    const paths = lines(withSamples(fixture('record-success.stdout'))).map(parseOutputPath);
    assert.deepEqual(paths, [SAMPLE_PATH, null, SAMPLE_PATH]);
});

test('contrato record: ffmpeg falla → ruta en stdout sin "guardada", último stderr es el motivo', () => {
    const out = withSamples(fixture('record-ffmpeg-failed.stdout'));
    assert.deepEqual(lines(out).map(parseOutputPath), [SAMPLE_PATH, null]);
    assert.ok(!out.includes('Grabación guardada'));
    // extension.js guarda la última línea no vacía de stderr (recortada) en _lastStderr.
    const last = lines(fixture('record-ffmpeg-failed.stderr')).at(-1).trim();
    assert.equal(last, 'Error: ffmpeg terminó con error; el archivo puede faltar o estar incompleto.');
    assert.equal(parseOutputPath(last), null);
});

test('contrato record: salida ya existente → solo stderr, nada parseable como ruta', () => {
    const l = lines(withSamples(fixture('record-exists.stderr')));
    assert.deepEqual(l, [`Error: «${SAMPLE_PATH}» ya existe; no se sobrescribe.`]);
    assert.deepEqual(l.map(parseOutputPath), [null]);
});

test('contrato settings: salida completa por defecto', () => {
    const s = parseCeiboSettings(fixture('settings.json'));
    assert.deepEqual(s, {
        resolution: 'original', fps: 30, codec: 'h264', audio: 'high', systemAudio: true, mic: false,
        lastTarget: 'screen', notifySaved: true, notifyStart: false, notifyDisk: true, notifyBig: true,
        notifyBigGb: 5, launchAtLogin: false, appearance: 'auto', autoUpdate: false, revealOnStop: true, shortcut: 'Ctrl+Alt+R', saveDir: '', experimental: false, notifiedVersion: '',
    });
    assert.deepEqual(notifyFlags(s), {notifyStart: false, notifySaved: true, notifyBig: true, notifyBigGb: 5, notifyDisk: true, revealOnStop: true});
});

test('contrato update --json: disponible, sin novedades y salida inválida', () => {
    assert.deepEqual(parseUpdateInfo(withSamples(fixture('update-available.json'))), {version: '99.0.0', url: 'https://x/y'});
    assert.equal(parseUpdateInfo(withSamples(fixture('update-none.json'))), null);
    assert.equal(parseUpdateInfo(withSamples(fixture('update-invalid.txt'))), null);
});

test('shortcutToAccelerator: Ctrl→<Primary>, Alt, Shift, Super y la tecla en minúscula', () => {
    assert.equal(shortcutToAccelerator('Ctrl+Alt+R'), '<Primary><Alt>r');
    assert.equal(shortcutToAccelerator('Ctrl+Shift+K'), '<Primary><Shift>k');
    assert.equal(shortcutToAccelerator('Ctrl+Alt+Shift+Super+A'), '<Primary><Alt><Shift><Super>a');
    assert.equal(shortcutToAccelerator('Super+5'), '<Super>5');
    assert.equal(shortcutToAccelerator('Alt+F12'), '<Alt>F12');
});

test('shortcutToAccelerator: valores inválidos dan null', () => {
    for (const bad of [undefined, null, 7, '', 'R', 'Shift+R', 'Ctrl+', 'Ctrl+Alt', 'Ctrl+F13', 'Ctrl+Space',
        'Ctrl+A+B', 'Ctrl+Ctrl+R', 'Hyper+R', 'ctrl+alt+r'])
        assert.equal(shortcutToAccelerator(bad), null, String(bad));
});

test('acceleratorNeedsUpdate: solo cuando difiere del valor guardado', () => {
    assert.equal(acceleratorNeedsUpdate(['<Primary><Alt>r'], '<Primary><Alt>r'), false);
    assert.equal(acceleratorNeedsUpdate(['<Control><Alt>r'], '<Primary><Alt>r'), false);
    assert.equal(acceleratorNeedsUpdate(['<Primary><Shift>k'], '<Primary><Alt>r'), true);
    assert.equal(acceleratorNeedsUpdate([], '<Primary><Alt>r'), true);
    assert.equal(acceleratorNeedsUpdate(['<Primary><Alt>r', '<Super>r'], '<Primary><Alt>r'), true);
    assert.equal(acceleratorNeedsUpdate(['<Primary><Alt>r'], null), false);
});

// extension.js needs the Shell and cannot run in node: pin the wiring of the Wayland guard at source level,
// so removing the Meta import, the detection call or the check in _start breaks a test.
test('extension.js wires the Wayland guard (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    assert.match(src, /^import Meta from 'gi:\/\/Meta';$/m);
    assert.match(src, /recordingSupport\(isWaylandSession\(Meta\), /);
    assert.doesNotMatch(src, /Meta\.is_wayland_compositor/, 'missing in mutter 50+: only the helper may call it');
    const start = src.slice(src.indexOf('async _start('));
    const guard = start.slice(0, start.indexOf('const ceibo = this._findProgram'));
    assert.match(guard, /this\._support\(\)/);
    assert.match(guard, /!support\.allowed/);
    assert.match(guard, /this\._notify\('Ceibo Cap', support\.reason\)/);
    assert.doesNotMatch(src, /_waylandNotified/, 'the notice must appear on every attempt');
});

// The experimental Wayland path asks `ceibo-app settings` (cached, refreshed on menu open and before a Wayland
// start), keeps the menus honest (no window list on the portal path) and never passes a window to `record`.
test('extension.js wires the experimental Wayland path (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    assert.match(src, /recordingSupport\(isWaylandSession\(Meta\), this\._experimental === true\)/);
    assert.match(src, /experimentalEnabled\(settings\)/);
    assert.match(src, /it\.windows\.visible = vis\.targets && !support\.portal/);
    const start = src.slice(src.indexOf('async _start('));
    const beforeGuard = start.slice(0, start.indexOf('this._notify(\'Ceibo Cap\', support.reason)'));
    assert.match(beforeGuard, /if \(isWaylandSession\(Meta\)\) \{/);
    assert.doesNotMatch(beforeGuard, /this\._experimental !== true/, 'always re-read the flag before a Wayland start');
    assert.match(beforeGuard, /await this\._refreshExperimental\(\)/);
    const beforeSpawn = start.slice(0, start.indexOf('const ceibo = this._findProgram'));
    assert.match(beforeSpawn, /if \(support\.portal\) \{\s+windowId = null;\s+appName = null;/);
    assert.doesNotMatch(src, /Screencast|org\.freedesktop\.portal/, 'no D-Bus code in the extension');
});

test('isWaylandSession: decide la función de Meta; si no existe (mutter 50+) es Wayland', () => {
    assert.equal(isWaylandSession({is_wayland_compositor: () => true}), true);
    assert.equal(isWaylandSession({is_wayland_compositor: () => false}), false);
    assert.equal(isWaylandSession({}), true);
});

// Runs the real CeiboButton class against fakes of PanelMenu.Button: 46-49 toggles the menu in vfunc_event,
// 50/51 toggles it from a click gesture and has no vfunc_event.
function makeButton(hasGesture) {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    const from = src.indexOf('class CeiboButton ');
    const classSrc = src.slice(from, src.indexOf('\n});', from) + 2);
    const Clutter = {
        EVENT_PROPAGATE: false, EVENT_STOP: true, BUTTON_PRIMARY: 1, BUTTON_SECONDARY: 3,
        EventType: {BUTTON_PRESS: 'press', BUTTON_RELEASE: 'release', TOUCH_BEGIN: 'touch'},
    };
    const calls = {record: 0, toggles: 0};
    class Base {
        _init() {
            this.menu = {toggle: () => calls.toggles++};
            if (hasGesture) {
                this._clickGesture = {
                    enabled: true,
                    set_enabled(v) {
                        this.enabled = v;
                    },
                };
            }
        }

        add_style_class_name() {}
    }
    if (!hasGesture) {
        Base.prototype.vfunc_event = function (event) {
            if (event.type() === 'press' || event.type() === 'touch')
                this.menu.toggle();
            return Clutter.EVENT_PROPAGATE;
        };
    }
    const CeiboButton = new Function('PanelMenu', 'Clutter', `return (${classSrc});`)({Button: Base}, Clutter);
    const button = new CeiboButton();
    button._init(() => calls.record++);
    return (type, number) => {
        calls.record = calls.toggles = 0;
        if (button._clickGesture?.enabled && (type === 'press' || type === 'touch'))
            button.menu.toggle();
        const result = button.vfunc_event({type: () => type, get_button: () => number});
        return [calls.record, calls.toggles, result];
    };
}

for (const [shell, hasGesture] of [['46-49', false], ['50/51', true]]) {
    test(`CeiboButton: un clic hace una sola cosa (GNOME ${shell})`, () => {
        const click = makeButton(hasGesture);
        // [onLeftClick calls, menu toggles, return value]
        assert.deepEqual(click('press', 1), [1, 0, true]);
        assert.deepEqual(click('press', 3), [0, 1, true]);
        assert.deepEqual(click('press', 2), [0, 0, true]);
        assert.deepEqual(click('release', 1), [0, 0, true]);
        assert.deepEqual(click('touch'), [1, 0, true]);
        assert.deepEqual(click('enter'), [0, 0, false]);
    });
}

test('closeAtOnce: sin animación, con el argumento de cada versión', () => {
    assert.equal(closeAtOnce('46.4'), 0);
    assert.equal(closeAtOnce('50.1'), 0);
    assert.deepEqual(closeAtOnce('51.beta'), {animate: false});
    assert.deepEqual(closeAtOnce('52.0'), {animate: false});
});

test('extension.js closes the menu before recording (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    const start = src.slice(src.indexOf('async _start('));
    const spawn = start.indexOf('new Gio.Subprocess');
    assert.ok(spawn > 0);
    const beforeSpawn = start.slice(0, spawn);
    assert.match(beforeSpawn, /this\._indicator\.menu\.close\(closeAtOnce\(PACKAGE_VERSION\)\);/);
});

test('GNOME 46-51: metadata.json y el README', () => {
    const metadata = JSON.parse(readFileSync(new URL('./metadata.json', import.meta.url), 'utf8'));
    assert.deepEqual(metadata['shell-version'], ['46', '47', '48', '49', '50', '51']);
    assert.doesNotMatch(readFileSync(new URL('./README.md', import.meta.url), 'utf8'), /46–50/);
});

test('shortcutLabel: el atajo guardado, o Ctrl+Alt+R si falta o no es válido', () => {
    assert.equal(shortcutLabel('Ctrl+Shift+K'), 'Ctrl+Shift+K');
    assert.equal(shortcutLabel('Super+F9'), 'Super+F9');
    for (const bad of [undefined, null, '', 'R', 'Shift+R', 7])
        assert.equal(shortcutLabel(bad), 'Ctrl+Alt+R', String(bad));
});

test('extension.js wires the shortcut label (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    assert.match(src, /this\._addShortcutLabel\(it\.stop\)/);
    assert.match(src, /this\._addShortcutLabel\(it\.screen\)/);
    assert.match(src, /new St\.Label\(\{[^}]*style_class: 'popup-status-menu-item'/s);
    assert.match(src, /this\._showShortcut\(settings\.shortcut\)/);
    // no label outside the menu build, and cleared in disable()
    assert.equal(src.split('new St.Label(').length - 1, 2, 'panel label + shortcut label only');
    assert.match(src.slice(src.indexOf('    disable() {')), /this\._shortcutLabels = \[\]/);
});

test('parseWindowList: contrato JSON de `ceibo-app windows --json` (fixture)', () => {
    assert.deepEqual(parseWindowList(fixture('windows.json')), [
        {
            app: 'Firefox',
            windows: [
                {id: '0x1a00003', title: 'Inicio — Mozilla Firefox'},
                {id: '0x1a00004', title: 'Wikipedia "la enciclopedia"'},
            ],
        },
        {app: 'XTerm', windows: [{id: '0x2200007', title: 'xterm'}]},
    ]);
});

test('parseWindowList: lo que no tiene la forma esperada se descarta', () => {
    assert.deepEqual(parseWindowList('[]\n'), []);
    for (const bad of ['', 'no es json', '{}', 'null', '[1, null, "x"]', undefined])
        assert.deepEqual(parseWindowList(bad), []);
    const messy = JSON.stringify([
        {app: '', windows: [{id: '0x1', title: 'a'}]},
        {app: 'A', windows: 'no'},
        {app: 'B', windows: [{id: '--rm', title: 'x'}, {id: '0x2', title: '  '}, {id: 5, title: 'n'}, {id: '0x3', title: 'ok'}]},
        {app: 'C', windows: [{id: 'zz', title: 'x'}]},
    ]);
    assert.deepEqual(parseWindowList(messy), [{app: 'B', windows: [{id: '0x3', title: 'ok'}]}]);
});

test('recordArgv: pantalla completa o una ventana', () => {
    assert.deepEqual(recordArgv('/bin/ceibo-app'), ['/bin/ceibo-app', 'record']);
    assert.deepEqual(recordArgv('/bin/ceibo-app', null), ['/bin/ceibo-app', 'record']);
    assert.deepEqual(recordArgv('/bin/ceibo-app', '0x1a00003'), ['/bin/ceibo-app', 'record', '--window', '0x1a00003']);
    // un id que no es X11 nunca llega a la línea de comandos
    assert.deepEqual(recordArgv('c', '--output'), ['c', 'record']);
    assert.deepEqual(recordArgv('c', 'screen'), ['c', 'record']);
});

test('recordArgv: «Todas las ventanas» pasa el nombre de la app, sin geometría', () => {
    assert.deepEqual(recordArgv('/bin/ceibo-app', null, 'Firefox'), ['/bin/ceibo-app', 'record', '--app', 'Firefox']);
    assert.deepEqual(recordArgv('c', undefined, 'Google Chrome'), ['c', 'record', '--app', 'Google Chrome']);
    // una ventana tiene prioridad; nombres vacíos o que parecerían una opción nunca llegan al argv
    assert.deepEqual(recordArgv('c', '0x1', 'Firefox'), ['c', 'record', '--window', '0x1']);
    for (const bad of ['', '  ', '--output', null, 5, 'a\0b'])
        assert.deepEqual(recordArgv('c', null, bad), ['c', 'record']);
    assert.equal(lastTargetForApp('Firefox'), 'app:Firefox');
});

test('parseWindowList ignora los campos de geometría que añade `windows --json` (x, y, width, height)', () => {
    const raw = fixture('windows.json');
    assert.match(raw, /"width": 800/);
    const apps = parseWindowList(raw);
    assert.deepEqual(Object.keys(apps[0].windows[0]).sort(), ['id', 'title']);
});

test('textos del submenú «Grabar una app»', () => {
    assert.equal(NO_WINDOWS_LABEL, 'No hay ventanas disponibles');
    assert.equal(ALL_WINDOWS_LABEL, 'Todas las ventanas');
});

test('extension.js wires the app/window list (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    // the list is requested when the menu opens, asynchronously, and never on Wayland
    assert.match(src, /if \(open\) \{\s*this\._loadWindows\(\);/);
    const load = src.slice(src.indexOf('async _loadWindows()'));
    assert.match(load.slice(0, load.indexOf('const ceibo')), /const support = this\._support\(\);\s+if \(this\._listingWindows \|\| !support\.allowed \|\| support\.portal\)/);
    assert.match(load, /runCapture\(\[ceibo, 'windows', '--json'\]/);
    assert.match(load, /gen !== this\._gen/);
    // clicking records through the existing start path with the window id
    assert.match(src, /this\._start\(appName === null \? id : null, appName\)/);
    // «Todas las ventanas» is the first entry of the nested app submenu and only passes the name
    assert.match(src, /sub\.addMenuItem\(nested\);\s*add\(nested\.menu, ALL_WINDOWS_LABEL, lastTargetForApp\(app\.app\), app\.app\);/);
    assert.match(src, /argv: recordArgv\(ceibo, windowId, appName\)/);
    // items are destroyed and the references cleared in disable()
    assert.match(src, /sub\.removeAll\(\)/);
    assert.match(src.slice(src.indexOf('    disable() {')), /this\._windowItems = \[\]/);
    // no menu objects before enable(): the constructor does not touch them
    const ctor = src.slice(src.indexOf('constructor(metadata)'), src.indexOf('    enable() {'));
    assert.doesNotMatch(ctor, /PopupMenu|_fillWindows/);
});

test('lastTargetToArgs: ventana, app, pantalla y valores malformados', () => {
    assert.deepEqual(lastTargetToArgs('0x1a00003'), {windowId: '0x1a00003', appName: null});
    assert.deepEqual(lastTargetToArgs('app:Google Chrome'), {windowId: null, appName: 'Google Chrome'});
    for (const v of ['screen', '', 'app:', 'app:  ', 'app:--x', 'zzz', '0xZZ', undefined, null, 5])
        assert.deepEqual(lastTargetToArgs(v), {windowId: null, appName: null}, String(v));
});

test('lastTargetToArgs + recordArgv repite el último destino', () => {
    const a = lastTargetToArgs('app:Firefox');
    assert.deepEqual(recordArgv('c', a.windowId, a.appName), ['c', 'record', '--app', 'Firefox']);
    const w = lastTargetToArgs('0x10');
    assert.deepEqual(recordArgv('c', w.windowId, w.appName), ['c', 'record', '--window', '0x10']);
});

test('resolveLastTarget: la ventana o la app siguen ahí', () => {
    const list = parseWindowList(readFileSync(new URL('./fixtures/windows.json', import.meta.url), 'utf8'));
    const win = list[0].windows[0].id;
    assert.deepEqual(resolveLastTarget(win, list), {args: {windowId: win, appName: null}, fellBack: false});
    assert.deepEqual(resolveLastTarget(win.toUpperCase().replace('0X', '0x'), list).fellBack, false);
    assert.deepEqual(resolveLastTarget(`app:${list[0].app}`, list), {args: {windowId: null, appName: list[0].app}, fellBack: false});
});

test('resolveLastTarget: si ya no está, pantalla completa y aviso', () => {
    const list = [{app: 'Firefox', windows: [{id: '0x10', title: 'a'}]}];
    const screen = {windowId: null, appName: null};
    assert.deepEqual(resolveLastTarget('0x99', list), {args: screen, fellBack: true});
    assert.deepEqual(resolveLastTarget('app:Google Chrome', list), {args: screen, fellBack: true});
    const [, ...argv] = recordArgv('c', screen.windowId, screen.appName);
    assert.deepEqual(argv, ['record']);
    assert.equal(TARGET_GONE_MESSAGE, 'La ventana o app que habías elegido ya no está: se graba la pantalla completa.');
});

test('resolveLastTarget: sin lista (falló o vacía) confía en el destino; la pantalla nunca avisa', () => {
    for (const windows of [null, undefined, []]) {
        assert.deepEqual(resolveLastTarget('0x99', windows), {args: {windowId: '0x99', appName: null}, fellBack: false});
        assert.deepEqual(resolveLastTarget('app:Firefox', windows), {args: {windowId: null, appName: 'Firefox'}, fellBack: false});
    }
    const list = [{app: 'Firefox', windows: [{id: '0x10', title: 'a'}]}];
    for (const v of ['screen', '', 'zzz', undefined])
        assert.deepEqual(resolveLastTarget(v, list), {args: {windowId: null, appName: null}, fellBack: false}, String(v));
});

test('extension.js valida el último destino antes de repetirlo', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    const body = src.slice(src.indexOf('    async _startLastTarget() {'));
    assert.match(body, /runCapture\(\[ceibo, 'windows', '--json'\], this\._cancellable, WINDOWS_TIMEOUT_SECONDS\)/);
    assert.match(body, /resolveLastTarget\(last, text === null \? null : parseWindowList\(text\)\)/);
    assert.match(body, /this\._notify\('Ceibo Cap', TARGET_GONE_MESSAGE\)/);
    assert.match(src.slice(src.indexOf('    disable() {')), /this\._resolvingTarget = false/);
});

test('appIsLastTarget: la app o cualquiera de sus ventanas', () => {
    assert.equal(appIsLastTarget('app:Chrome', 'Chrome', ['0x1']), true);
    assert.equal(appIsLastTarget('0x2', 'Chrome', ['0x1', '0x2']), true);
    assert.equal(appIsLastTarget('screen', 'Chrome', ['0x1']), false);
    assert.equal(appIsLastTarget('app:Firefox', 'Chrome', ['0x1']), false);
});

test('notifyFlags: revealOnStop y alertas, con defaults del contrato', () => {
    const d = notifyFlags(null);
    assert.deepEqual([d.revealOnStop, d.notifyDisk, d.notifyBig, d.notifyBigGb], [true, true, true, 5]);
    const o = notifyFlags({revealOnStop: false, notifyDisk: false, notifyBig: false, notifyBigGb: 2});
    assert.deepEqual([o.revealOnStop, o.notifyDisk, o.notifyBig, o.notifyBigGb], [false, false, false, 2]);
    assert.equal(notifyFlags({notifyBigGb: 'x'}).notifyBigGb, 5);
});

test('alertsToRaise: umbrales, una vez por grabación y flags', () => {
    const f = notifyFlags(null);
    const none = {disk: false, big: false};
    assert.equal(LOW_DISK_THRESHOLD_BYTES, JSON.parse(readFileSync(new URL('../../Source/contract/ceibo-contract.json', import.meta.url))).alerts.lowDiskBytes);
    assert.deepEqual(alertsToRaise(f, LOW_DISK_THRESHOLD_BYTES, 4_999_999_999, none), none);
    assert.deepEqual(alertsToRaise(f, LOW_DISK_THRESHOLD_BYTES - 1, 5_000_000_000, none), {disk: true, big: true});
    assert.deepEqual(alertsToRaise(f, 0, 9e12, {disk: true, big: true}), none);
    assert.deepEqual(alertsToRaise({...f, notifyDisk: false, notifyBig: false}, 0, 9e12, none), none);
    assert.deepEqual(alertsToRaise(f, null, null, none), none);
});

// Mirrors Source/Desktop/crates/ceibo-core/src/alerts.rs: should_warn_low_disk (line 7, `free < threshold`)
// and should_warn_big_file (line 12, `bytes >= limit_gb * 1_000_000_000`, decimal GB). Both sides agree.
test('alertsToRaise: low-disk boundary is strict `<` like alerts.rs', () => {
    const f = {...notifyFlags(null), notifyBig: false};
    const none = {disk: false, big: false};
    assert.equal(alertsToRaise(f, LOW_DISK_THRESHOLD_BYTES - 1, null, none).disk, true);
    assert.equal(alertsToRaise(f, LOW_DISK_THRESHOLD_BYTES, null, none).disk, false);
    assert.equal(alertsToRaise(f, LOW_DISK_THRESHOLD_BYTES + 1, null, none).disk, false);
});

test('alertsToRaise: big-file uses decimal GB (1_000_000_000) and `>=` like alerts.rs', () => {
    const none = {disk: false, big: false};
    for (const gb of [1, 5]) {
        const f = {...notifyFlags(null), notifyDisk: false, notifyBigGb: gb};
        const limit = gb * 1_000_000_000;
        assert.equal(alertsToRaise(f, null, limit - 1, none).big, false, `${gb} GB - 1`);
        assert.equal(alertsToRaise(f, null, limit, none).big, true, `${gb} GB`);
        assert.equal(alertsToRaise(f, null, limit + 1, none).big, true, `${gb} GB + 1`);
    }
    // Not binary GiB: 1 GB (decimal) < size < 1 GiB already warns at notifyBigGb = 1.
    assert.equal(alertsToRaise({...notifyFlags(null), notifyBigGb: 1}, null, 1024 ** 3 - 1, none).big, true);
});

test('gschema default shortcut equals the contract defaultByOs.linux', () => {
    const contract = JSON.parse(readFileSync(new URL('../../Source/contract/ceibo-contract.json', import.meta.url)));
    const schemaDir = new URL('./schemas/', import.meta.url);
    const schemaFile = readdirSync(schemaDir).find(n => n.endsWith('.gschema.xml'));
    const xml = readFileSync(new URL(schemaFile, schemaDir), 'utf8');
    const m = xml.match(/<key name="toggle-recording"[^>]*>\s*<default>\['([^']*)'\]<\/default>/);
    assert.ok(m, 'toggle-recording default not found');
    const schemaDefault = m[1].replaceAll('&lt;', '<').replaceAll('&gt;', '>');
    const accel = shortcutToAccelerator(contract.settings.shortcut.defaultByOs.linux);
    assert.ok(accel);
    // The schema writes <Control>, the helper <Primary>: GTK treats them the same.
    assert.equal(schemaDefault.replaceAll('<Control>', '<Primary>'), accel);
    assert.equal(acceleratorNeedsUpdate([schemaDefault], accel), false);
});

// --- «Faltan requisitos»: `ceibo-app requirements --json` (fixtures/requirements.json).
test('parseRequirements: contrato JSON de `ceibo-app requirements --json` (fixture)', () => {
    assert.deepEqual(parseRequirements(fixture('requirements.json')), [
        {id: 'ffmpeg', title: 'ffmpeg', hint: 'Instalalo con winget install ffmpeg (Windows) o con tu gestor de paquetes (Linux)'},
        {id: 'x11-utils', title: 'x11-utils', hint: 'Trae xprop y xwininfo; la lista de ventanas la necesita. sudo apt install x11-utils'},
    ]);
    assert.deepEqual(parseRequirements('{\n  "missing": []\n}\n'), []);
});

test('parseRequirements: lo que no tiene la forma esperada da []', () => {
    for (const bad of ['', 'no json', '[]', 'null', '{"missing": 3}', '{}'])
        assert.deepEqual(parseRequirements(bad), [], bad);
    assert.deepEqual(parseRequirements('{"missing": [{"id": "x11"}, 5, {"id": "ffmpeg", "title": "ffmpeg", "hint": "h"}]}'),
        [{id: 'ffmpeg', title: 'ffmpeg', hint: 'h'}]);
});

test('emptyWindowsLabel: la línea de la lista vacía (diseño 04)', () => {
    assert.equal(MISSING_XPROP_LABEL, 'Falta xprop (paquete x11-utils)');
    assert.equal(emptyWindowsLabel(parseRequirements(fixture('requirements.json'))), 'Falta xprop (paquete x11-utils)');
    assert.equal(emptyWindowsLabel([{id: 'ffmpeg', title: 'ffmpeg', hint: 'h'}]), NO_WINDOWS_LABEL);
    assert.equal(emptyWindowsLabel([]), NO_WINDOWS_LABEL);
    assert.equal(emptyWindowsLabel(null), NO_WINDOWS_LABEL);
});

test('extension.js asks `requirements --json` only when the window list is empty (source-level contract)', () => {
    const src = readFileSync(new URL('./extension.js', import.meta.url), 'utf8');
    const load = src.slice(src.indexOf('async _loadWindows()'), src.indexOf('_addShortcutLabel(item)'));
    assert.match(load, /if \(apps\.length === 0\)[\s\S]*runCapture\(\[ceibo, 'requirements', '--json'\], this\._cancellable, WINDOWS_TIMEOUT_SECONDS\)/);
    // the generation is checked again after the second await
    assert.equal(load.match(/gen !== this\._gen/g).length, 2);
    assert.match(src, /new PopupMenu\.PopupMenuItem\(emptyLabel\)/);
});

// --- «Guardar en»: el ajuste `saveDir` de `ceibo-app settings` (vacío = carpeta por defecto); el mismo
// criterio que `resolve_save_dir` de ceibo-core/src/paths.rs. La sonda es falsa: nada toca el disco.
const DEF_DIR = '/home/a/Videos/Grabaciones';
const FALLBACK = {dir: DEF_DIR, notice: 'La carpeta elegida no está disponible; se usa /home/a/Videos/Grabaciones.'};
// La comprobación real es asíncrona (extension.js); aquí se simula su resultado para la ruta candidata.
const saveDir = (setting, ok = []) => {
    const {path} = saveDirCandidate(setting, '/home/a');
    return resolveSaveDir(setting, DEF_DIR, '/home/a', path !== null && ok.includes(path));
};

test('resolveSaveDir: vacío, ausente o no texto → carpeta por defecto sin aviso y sin ruta a comprobar', () => {
    for (const v of ['', '   ', undefined, null, 7]) {
        assert.deepEqual(saveDirCandidate(v, '/home/a'), {empty: true, path: null}, String(v));
        assert.deepEqual(resolveSaveDir(v, DEF_DIR, '/home/a', false), {dir: DEF_DIR, notice: null}, String(v));
    }
    // Un ajuste viejo, sin `saveDir`, usa la carpeta por defecto.
    assert.deepEqual(resolveSaveDir(parseCeiboSettings('{"mic":true}').saveDir, DEF_DIR, '/home/a', false), {dir: DEF_DIR, notice: null});
});

test('saveDirCandidate: ~, separadores finales y rutas relativas', () => {
    assert.deepEqual(saveDirCandidate('~/Clases/', '/home/a'), {empty: false, path: '/home/a/Clases'});
    assert.deepEqual(saveDirCandidate('/media/x//', '/home/a'), {empty: false, path: '/media/x'});
    assert.deepEqual(saveDirCandidate('Videos', '/home/a'), {empty: false, path: null});
    assert.deepEqual(saveDirCandidate('~/x', ''), {empty: false, path: null});
});

test('resolveSaveDir: una comprobación vencida (montaje inalcanzable) o fallida cuenta como no disponible', () => {
    assert.deepEqual(resolveSaveDir('/media/nas', DEF_DIR, '/home/a', 'timeout'), FALLBACK);
    assert.deepEqual(resolveSaveDir('/media/nas', DEF_DIR, '/home/a', false), FALLBACK);
    assert.deepEqual(resolveSaveDir('/media/nas', DEF_DIR, '/home/a', null), FALLBACK, 'sin resultado todavía');
    assert.deepEqual(resolveSaveDir('/media/nas', DEF_DIR, '/home/a', true), {dir: '/media/nas', notice: null});
});
test('resolveSaveDir: carpeta disponible, ~ y separadores finales', () => {
    assert.deepEqual(saveDir('/media/a/Videos', ['/media/a/Videos']), {dir: '/media/a/Videos', notice: null});
    assert.deepEqual(saveDir('/media/a/Videos///', ['/media/a/Videos']), {dir: '/media/a/Videos', notice: null});
    assert.deepEqual(saveDir('~/Clases', ['/home/a/Clases']), {dir: '/home/a/Clases', notice: null});
    assert.deepEqual(saveDir('~', ['/home/a']), {dir: '/home/a', notice: null});
    assert.deepEqual(saveDir('/', ['/']), {dir: '/', notice: null});
});

test('resolveSaveDir: no disponible o relativa → por defecto con el aviso de macOS', () => {
    assert.equal(SAVE_DIR_UNAVAILABLE_TITLE, 'Carpeta no disponible');
    assert.deepEqual(saveDir('/media/usb/Grabaciones'), FALLBACK);
    for (const rel of ['Videos', './Videos', '../x', '~otro/x', '$HOME/Videos'])
        assert.deepEqual(resolveSaveDir(rel, DEF_DIR, '/home/a', true), FALLBACK, rel);
    assert.deepEqual(resolveSaveDir('~/x', DEF_DIR, '', true), FALLBACK, 'sin carpeta personal');
});

test('saveDirNoticeToShow: una vez por apertura y otra vez solo si cambia la carpeta', () => {
    const n = 'La carpeta elegida no está disponible; se usa /d.';
    assert.deepEqual(saveDirNoticeToShow(null, '/media/usb', null), {show: false, notifiedFor: null},
        'sin aviso no gasta la vez');
    let r = saveDirNoticeToShow(n, '/media/usb', null);
    assert.deepEqual(r, {show: true, notifiedFor: '/media/usb'});
    r = saveDirNoticeToShow(n, '/media/usb', r.notifiedFor);
    assert.deepEqual(r, {show: false, notifiedFor: '/media/usb'});
    r = saveDirNoticeToShow(n, ' /media/usb ', r.notifiedFor);
    assert.equal(r.show, false, 'los espacios no cuentan como cambio');
    r = saveDirNoticeToShow(n, '/media/otro', r.notifiedFor);
    assert.deepEqual(r, {show: true, notifiedFor: '/media/otro'});
    // disable() vuelve a null: la próxima apertura avisa otra vez.
    assert.equal(saveDirNoticeToShow(n, '/media/otro', null).show, true);
});
