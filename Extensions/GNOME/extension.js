// SPDX-FileCopyrightText: 2026 Federico Cireza
// SPDX-License-Identifier: GPL-2.0-or-later
// Ceibo Cap: indicador de la barra superior de GNOME. La captura la hace `ceibo-app record`.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import {PACKAGE_VERSION} from 'resource:///org/gnome/shell/misc/config.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as MessageTray from 'resource:///org/gnome/shell/ui/messageTray.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {formatElapsed, formatSize, parseOutputPath, parseCeiboSettings, notifyFlags, parseUpdateInfo, menuVisibility, recordingSupport, experimentalEnabled, nextExperimental, isWaylandSession, closeAtOnce, WAYLAND_PICKER_LABEL, shortcutToAccelerator, acceleratorNeedsUpdate, shortcutLabel, parseWindowList, recordArgv, lastTargetForApp, resolveLastTarget, TARGET_GONE_MESSAGE, appIsLastTarget, alertsToRaise, ALL_WINDOWS_LABEL, parseRequirements, emptyWindowsLabel, resolveSaveDir, saveDirCandidate, saveDirNoticeToShow, SAVE_DIR_UNAVAILABLE_TITLE} from './lib.js';

const STOP_TIMEOUT_SECONDS = 10;
// Tras disable(): ventana máxima antes de forzar la salida de la CLI.
const DETACH_TIMEOUT_SECONDS = 5;
const SETTINGS_TIMEOUT_SECONDS = 5;
const WINDOWS_TIMEOUT_SECONDS = 10;
// Plazo de la comprobación de la carpeta de «Guardar en» (igual que ceibo-app): un montaje
// inalcanzable cuenta como no disponible.
const SAVE_DIR_PROBE_SECONDS = 2;
// Sondeo de avisos de poco espacio / archivo grande durante la grabación.
const ALERT_POLL_SECONDS = 30;
// Comprobación de actualizaciones: a los ~10 s de habilitar y luego una vez al día.
const UPDATE_FIRST_CHECK_SECONDS = 10;
const UPDATE_INTERVAL_SECONDS = 24 * 3600;

// Wayland: la extensión no captura nada ni habla D-Bus con el portal. Con el ajuste experimental
// `experimental` de ceibo-app activo delega en `ceibo-app record`, que graba por el portal
// xdg-desktop-portal ScreenCast + PipeWire (no verificado en máquinas reales); sin él, se
// rechaza como siempre.

// Carpeta por defecto de las grabaciones (la misma que `ceibo-app`: <Videos>/Grabaciones).
function defaultRecordingsDir() {
    const videos = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_VIDEOS) ??
        GLib.build_filenamev([GLib.get_home_dir(), 'Videos']);
    return GLib.build_filenamev([videos, 'Grabaciones']);
}


// Ejecuta un comando (argv, sin shell) y devuelve stdout; null si falla, si pasa el tiempo límite
// (se fuerza la salida) o si se cancela. El temporizador se quita siempre al terminar.
async function runCapture(argv, cancellable = null, timeoutSeconds = SETTINGS_TIMEOUT_SECONDS) {
    let proc = null;
    let started = false;
    let timeoutId = 0;
    try {
        proc = new Gio.Subprocess({
            argv,
            flags: Gio.SubprocessFlags.STDOUT_PIPE | Gio.SubprocessFlags.STDERR_SILENCE,
        });
        proc.init(null);
        started = true;
        timeoutId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, timeoutSeconds, () => {
            timeoutId = 0;
            proc.force_exit();
            return GLib.SOURCE_REMOVE;
        });
        const [stdout] = await new Promise((resolve, reject) => {
            proc.communicate_utf8_async(null, cancellable, (p, res) => {
                try {
                    resolve(p.communicate_utf8_finish(res));
                } catch (e) {
                    reject(e);
                }
            });
        });
        return proc.get_successful() ? stdout : null;
    } catch {
        // Un Gio.Subprocess que no llegó a iniciar (por ejemplo, binario ausente) no se puede forzar a salir.
        if (started)
            proc.force_exit();
        return null;
    } finally {
        if (timeoutId)
            GLib.Source.remove(timeoutId);
    }
}

const CeiboButton = GObject.registerClass(
class CeiboButton extends PanelMenu.Button {
    _init(onLeftClick) {
        super._init(0.5, 'Ceibo Cap');
        // GNOME 50+ abre el menú con un gesto propio (46-49 no lo tiene): aquí lo decide vfunc_event.
        this._clickGesture?.set_enabled(false);
        this._onLeftClick = onLeftClick;
        this.add_style_class_name('ceibo-indicator');
    }

    // PanelMenu.Button abre el menú con cualquier botón; aquí el 1 graba y el 3 abre el menú.
    vfunc_event(event) {
        const type = event.type();
        if (type === Clutter.EventType.BUTTON_PRESS) {
            const button = event.get_button();
            if (button === Clutter.BUTTON_PRIMARY) {
                this._onLeftClick();
                return Clutter.EVENT_STOP;
            }
            if (button === Clutter.BUTTON_SECONDARY) {
                this.menu.toggle();
                return Clutter.EVENT_STOP;
            }
            return Clutter.EVENT_STOP;
        }
        if (type === Clutter.EventType.BUTTON_RELEASE)
            return Clutter.EVENT_STOP;
        if (type === Clutter.EventType.TOUCH_BEGIN) {
            this._onLeftClick();
            return Clutter.EVENT_STOP;
        }
        // En GNOME 50+ la base no define vfunc_event; esto es lo que devolvía la de 46-49.
        return Clutter.EVENT_PROPAGATE;
    }
});

export default class CeiboExtension extends Extension {
    constructor(metadata) {
        super(metadata);
        // Generación: sube en cada enable()/disable(); toda continuación async la captura y
        // se descarta si cambió, así nada de un ciclo anterior actúa en el siguiente.
        this._gen = 0;
        this._resetState();
    }

    _resetState() {
        this._gsettings = null;
        this._indicator = null;
        this._icon = null;
        this._label = null;
        this._items = {};
        this._windowItems = [];
        this._appItems = [];
        this._listingWindows = false;
        this._resolvingTarget = false;
        this._shortcutLabels = [];
        this._source = null;
        this._tickId = 0;
        this._alertId = 0;
        this._updateTimerId = 0;
        this._updateFirstId = 0;
        this._polling = false;
        this._warned = {disk: false, big: false};
        this._flags = notifyFlags(null);
        // Ajuste `saveDir` de `ceibo-app settings` («Guardar en»; vacío = carpeta por defecto).
        this._saveDir = '';
        // Última carpeta resuelta ({dir, notice}; la usa el sondeo de disco sin esperar) y las
        // comprobaciones en curso ({timerId, cancellable}), que disable() cancela.
        this._lastSaveDir = null;
        this._saveDirProbes = new Set();
        // Ajuste `saveDir` para el que ya se dio «Carpeta no disponible» (null: ninguno todavía).
        this._saveDirNoticeFor = null;
        this._killId = 0;
        this._cancellable = null;
        this._proc = null;
        this._stopping = false;
        this._quitAfterStop = false;
        this._startedAt = 0;
        this._outputPath = null;
        this._lastStderr = '';
        this._destroyed = false;
        this._starting = false;
        // Ajuste `experimental` de ceibo-app (solo cambia el comportamiento en Wayland).
        this._experimental = false;
    }

    enable() {
        this._gen++;
        this._resetState();
        this._gsettings = this.getSettings();
        this._cancellable = new Gio.Cancellable();
        this._iconIdle = Gio.icon_new_for_string(`${this.path}/icons/ceibo-idle.svg`);
        this._iconRec = Gio.icon_new_for_string(`${this.path}/icons/ceibo-recording.svg`);

        this._indicator = new CeiboButton(() => this._toggle());
        const box = new St.BoxLayout({style_class: 'panel-status-menu-box'});
        this._icon = new St.Icon({gicon: this._iconIdle, style_class: 'system-status-icon'});
        this._label = new St.Label({
            style_class: 'ceibo-time',
            y_align: Clutter.ActorAlign.CENTER,
            visible: false,
        });
        box.add_child(this._icon);
        box.add_child(this._label);
        this._indicator.add_child(box);
        this._buildMenu();
        Main.panel.addToStatusArea(this.uuid, this._indicator);

        Main.wm.addKeybinding('toggle-recording', this._gsettings,
            Meta.KeyBindingFlags.NONE, Shell.ActionMode.NORMAL, () => this._toggle());
        this._lastTargetId = this._gsettings.connect('changed::last-target', () => this._refreshMenu());
        this._updateFirstId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, UPDATE_FIRST_CHECK_SECONDS, () => {
            this._updateFirstId = 0;
            this._checkForUpdate();
            this._updateTimerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, UPDATE_INTERVAL_SECONDS, () => {
                this._checkForUpdate();
                return GLib.SOURCE_CONTINUE;
            });
            return GLib.SOURCE_REMOVE;
        });
        this._refreshState();
    }

    // Se usa el modo de sesión `unlock-dialog` (metadata.json) para que una grabación en curso no se
    // corte al bloquear la pantalla. El atajo solo actúa en Shell.ActionMode.NORMAL, así que no
    // recibe eventos de teclado con la pantalla bloqueada; disable() limpia todo en cualquier modo.
    disable() {
        this._gen++;
        this._destroyed = true;
        this._starting = false;
        this._experimental = false;
        Main.wm.removeKeybinding('toggle-recording');
        if (this._lastTargetId) {
            this._gsettings.disconnect(this._lastTargetId);
            this._lastTargetId = 0;
        }
        this._removeTick();
        this._removeAlertPoll();
        for (const k of ['_updateFirstId', '_updateTimerId']) {
            if (this[k]) {
                GLib.Source.remove(this[k]);
                this[k] = 0;
            }
        }
        if (this._proc)
            this._detachStop();
        if (this._killId) {
            GLib.Source.remove(this._killId);
            this._killId = 0;
        }
        for (const probe of this._saveDirProbes) {
            if (probe.timerId)
                GLib.Source.remove(probe.timerId);
            probe.timerId = 0;
            probe.cancellable.cancel();
        }
        this._saveDirProbes.clear();
        this._saveDirNoticeFor = null;
        this._cancellable?.cancel();
        this._cancellable = null;
        this._source?.destroy();
        this._source = null;
        this._indicator?.destroy();
        this._indicator = null;
        this._icon = null;
        this._label = null;
        this._items = {};
        this._windowItems = [];
        this._appItems = [];
        this._listingWindows = false;
        this._resolvingTarget = false;
        this._shortcutLabels = [];
        this._gsettings = null;
        this._iconIdle = null;
        this._iconRec = null;
    }

    _support() {
        return recordingSupport(isWaylandSession(Meta), this._experimental === true);
    }

    // `experimental` leído de `ceibo-app settings` (al abrir el menú y antes de grabar en Wayland).
    async _refreshExperimental() {
        const gen = this._gen;
        const settings = await this._readCeiboSettings();
        if (gen === this._gen)
            this._experimental = nextExperimental(this._experimental, settings);
    }

    // ---- menú ----
    _buildMenu() {
        const menu = this._indicator.menu;
        const it = this._items;

        it.stop = new PopupMenu.PopupMenuItem('Detener grabación  00:00');
        it.stop.connect('activate', () => this._toggle());
        this._addShortcutLabel(it.stop);
        // Solo en Wayland: aviso fijo (no se puede pulsar) y las opciones de grabar quedan deshabilitadas.
        it.unsupported = new PopupMenu.PopupMenuItem(this._support().reason ?? '', {reactive: false});
        it.screen = new PopupMenu.PopupMenuItem('Grabar pantalla completa');
        this._addShortcutLabel(it.screen);
        it.screen.connect('activate', () => {
            this._gsettings.set_string('last-target', 'screen');
            this._start();
        });
        it.windows = new PopupMenu.PopupSubMenuMenuItem('Grabar una app');
        this._fillWindows([], emptyWindowsLabel([]));
        menu.addMenuItem(it.stop);
        menu.addMenuItem(it.unsupported);
        menu.addMenuItem(it.screen);
        menu.addMenuItem(it.windows);
        it.sepTargets = new PopupMenu.PopupSeparatorMenuItem();
        menu.addMenuItem(it.sepTargets);

        it.systemAudio = new PopupMenu.PopupSwitchMenuItem('Audio del sistema', true);
        it.systemAudio.connect('toggled', (_i, state) => this._setCeiboSetting('system-audio', state));
        it.mic = new PopupMenu.PopupSwitchMenuItem('Micrófono', false);
        it.mic.connect('toggled', (_i, state) => this._setCeiboSetting('mic', state));
        menu.addMenuItem(it.systemAudio);
        menu.addMenuItem(it.mic);
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        const folder = new PopupMenu.PopupMenuItem('Abrir carpeta de grabaciones');
        folder.connect('activate', () => this._openFolder(true));
        menu.addMenuItem(folder);
        // Apariencia de la ventana de Ajustes: la guarda `ceibo-app settings set appearance`.
        it.appearance = new PopupMenu.PopupSubMenuMenuItem('Apariencia');
        it.appearanceItems = {};
        for (const [value, label] of [['light', 'Claro'], ['auto', 'Auto'], ['dark', 'Oscuro']]) {
            const mi = new PopupMenu.PopupMenuItem(label);
            mi.connect('activate', () => {
                this._setCeiboSetting('appearance', value);
                this._markAppearance(value);
            });
            it.appearanceItems[value] = mi;
            it.appearance.menu.addMenuItem(mi);
        }
        this._markAppearance('auto');
        menu.addMenuItem(it.appearance);
        const prefs = new PopupMenu.PopupMenuItem('Ajustes…');
        prefs.connect('activate', () => this._openSettingsWindow());
        menu.addMenuItem(prefs);
        // «Actualizar a X ●»: solo aparece cuando `ceibo-app update --json` informa una versión nueva.
        it.update = new PopupMenu.PopupMenuItem('');
        it.update.visible = false;
        it.update.connect('activate', () => {
            if (this._update)
                Gio.AppInfo.launch_default_for_uri(this._update.url, null);
        });
        menu.addMenuItem(it.update);
        menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        const quit = new PopupMenu.PopupMenuItem('Salir');
        quit.connect('activate', () => this._quit());
        menu.addMenuItem(quit);

        menu.connect('open-state-changed', (_m, open) => {
            if (open) {
                this._loadWindows();
                this._loadCeiboSettings();
                this._checkForUpdate();
            }
        });
        this._refreshMenu();
    }

    _refreshMenu() {
        const it = this._items;
        if (!it.screen)
            return;
        const recording = this._proc !== null;
        // Grabando, el menú queda como en design/ceibo-cap/04-menu-barra.html:
        // Detener, carpeta, Apariencia, Ajustes…, Salir (lo mismo hace el tray de Tauri).
        const vis = menuVisibility(recording, this._update);
        it.stop.visible = vis.stop;
        it.screen.visible = vis.targets;
        it.windows.visible = vis.targets;
        it.sepTargets.visible = vis.targets;
        const support = this._support();
        it.unsupported.visible = vis.targets && !support.allowed;
        it.screen.setSensitive(support.allowed);
        it.windows.setSensitive(support.allowed);
        // Wayland con el portal: el selector del sistema elige qué grabar; no hay ventanas que listar.
        it.windows.visible = vis.targets && !support.portal;
        it.screen.label.text = support.portal ? WAYLAND_PICKER_LABEL : 'Grabar pantalla completa';
        it.systemAudio.visible = vis.audio;
        it.mic.visible = vis.audio;
        it.update.visible = vis.update;
        const isScreen = this._gsettings.get_string('last-target') === 'screen';
        it.screen.setOrnament(isScreen ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
        const last = this._gsettings.get_string('last-target');
        for (const {id, item} of this._windowItems ?? [])
            item.setOrnament(id === last ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
        for (const {app, ids, item} of this._appItems ?? [])
            item.setOrnament(appIsLastTarget(last, app, ids) ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
    }

    // «Grabar una app»: cada app una vez; con una sola ventana graba directo; con varias es un
    // submenú anidado que empieza con «Todas las ventanas» (el área que cubre las ventanas de la
    // app, que resuelve `ceibo-app record --app`; las demás ventanas dentro de esa área también
    // salen) y sigue con una entrada por ventana. La extensión solo corre en Linux/X11. removeAll() destruye
    // los ítems anteriores; `_windowItems` solo guarda referencias a los vigentes.
    // Con la lista vacía hay una sola línea deshabilitada, `emptyLabel` (ver `emptyWindowsLabel`).
    _fillWindows(apps, emptyLabel) {
        const sub = this._items.windows.menu;
        sub.removeAll();
        this._windowItems = [];
        if (apps.length === 0) {
            const none = new PopupMenu.PopupMenuItem(emptyLabel);
            none.setSensitive(false);
            sub.addMenuItem(none);
            return;
        }
        this._appItems = [];
        const pick = (id, appName = null) => {
            this._gsettings?.set_string('last-target', id);
            this._start(appName === null ? id : null, appName);
        };
        const add = (menu, label, id, appName = null) => {
            const item = new PopupMenu.PopupMenuItem(label);
            item.connect('activate', () => pick(id, appName));
            menu.addMenuItem(item);
            this._windowItems.push({id, item});
            return item;
        };
        for (const app of apps) {
            if (app.windows.length === 1) {
                add(sub, app.app, app.windows[0].id);
                continue;
            }
            const nested = new PopupMenu.PopupSubMenuMenuItem(app.app);
            sub.addMenuItem(nested);
            add(nested.menu, ALL_WINDOWS_LABEL, lastTargetForApp(app.app), app.app);
            for (const w of app.windows)
                add(nested.menu, w.title, w.id);
            this._appItems.push({app: app.app, ids: app.windows.map(w => w.id), item: nested});
        }
        this._refreshMenu();
    }

    // Al abrir el menú: pide la lista a `ceibo-app windows --json` sin bloquear (async, con tiempo
    // límite). En Wayland no se pide nada y la entrada queda deshabilitada (ver _refreshMenu). Si la
    // lista sale vacía pregunta a `ceibo-app requirements --json` (igual de async y con el mismo
    // tiempo límite) si falta x11-utils, para decirlo en vez de «No hay ventanas disponibles».
    async _loadWindows() {
        const support = this._support();
        if (this._listingWindows || !support.allowed || support.portal)
            return;
        const ceibo = this._findProgram('ceibo-app');
        if (!ceibo)
            return;
        const gen = this._gen;
        this._listingWindows = true;
        let text = null;
        try {
            text = await runCapture([ceibo, 'windows', '--json'], this._cancellable, WINDOWS_TIMEOUT_SECONDS);
        } finally {
            if (gen === this._gen)
                this._listingWindows = false;
        }
        if (gen !== this._gen || text === null || !this._items.windows)
            return;
        const apps = parseWindowList(text);
        let missing = [];
        if (apps.length === 0) {
            this._listingWindows = true;
            try {
                missing = parseRequirements(await runCapture([ceibo, 'requirements', '--json'], this._cancellable, WINDOWS_TIMEOUT_SECONDS));
            } finally {
                if (gen === this._gen)
                    this._listingWindows = false;
            }
            if (gen !== this._gen || !this._items.windows)
                return;
        }
        this._fillWindows(apps, emptyWindowsLabel(missing));
    }

    // Etiqueta alineada a la derecha con el atajo guardado; vive y muere con el ítem del menú.
    _addShortcutLabel(item) {
        const label = new St.Label({
            text: shortcutLabel(undefined),
            style_class: 'popup-status-menu-item',
            x_expand: true,
            x_align: Clutter.ActorAlign.END,
            y_align: Clutter.ActorAlign.CENTER,
        });
        item.add_child(label);
        (this._shortcutLabels ??= []).push(label);
    }

    _showShortcut(shortcut) {
        for (const l of this._shortcutLabels ?? [])
            l.text = shortcutLabel(shortcut);
    }

    async _loadCeiboSettings() {
        const gen = this._gen;
        const settings = await this._readCeiboSettings();
        if (gen !== this._gen || !settings || !this._items.mic)
            return;
        if (this._experimental !== experimentalEnabled(settings)) {
            this._experimental = experimentalEnabled(settings);
            this._refreshMenu();
        }
        this._items.systemAudio.setToggleState(!!settings.systemAudio);
        this._items.mic.setToggleState(!!settings.mic);
        this._saveDir = settings.saveDir;
        this._markAppearance(settings.appearance);
        this._applyShortcut(settings.shortcut);
        this._showShortcut(settings.shortcut);
    }

    // El atajo sigue al ajuste `shortcut` de ceibo-app: se escribe en `toggle-recording`,
    // y el keybinding ya registrado lo toma solo (GSettings lo vigila).
    _applyShortcut(shortcut) {
        const accel = shortcutToAccelerator(shortcut);
        if (!this._gsettings || !acceleratorNeedsUpdate(this._gsettings.get_strv('toggle-recording'), accel))
            return;
        this._gsettings.set_strv('toggle-recording', [accel]);
    }

    // Marca con una ✓ el modo guardado; un valor desconocido cuenta como Auto.
    _markAppearance(value) {
        const items = this._items.appearanceItems;
        if (!items)
            return;
        const current = items[value] ? value : 'auto';
        for (const [v, mi] of Object.entries(items))
            mi.setOrnament(v === current ? PopupMenu.Ornament.CHECK : PopupMenu.Ornament.NONE);
    }

    // ---- binarios ----
    _findProgram(name) {
        const custom = this._gsettings?.get_string('ceibo-path') ?? '';
        if (custom !== '') {
            // `ceibo-path` puede ser la carpeta, el propio binario o un binario hermano.
            let direct = custom;
            if (GLib.file_test(custom, GLib.FileTest.IS_DIR))
                direct = GLib.build_filenamev([custom, name]);
            else if (GLib.path_get_basename(custom) !== name)
                direct = GLib.build_filenamev([GLib.path_get_dirname(custom), name]);
            if (GLib.file_test(direct, GLib.FileTest.IS_EXECUTABLE))
                return direct;
        }
        const inPath = GLib.find_program_in_path(name);
        if (inPath)
            return inPath;
        const local = GLib.build_filenamev([GLib.get_home_dir(), '.local', 'bin', name]);
        return GLib.file_test(local, GLib.FileTest.IS_EXECUTABLE) ? local : null;
    }

    async _readCeiboSettings() {
        const ceibo = this._findProgram('ceibo-app');
        if (!ceibo)
            return null;
        return parseCeiboSettings(await runCapture([ceibo, 'settings'], this._cancellable));
    }

    async _setCeiboSetting(key, state) {
        const ceibo = this._findProgram('ceibo-app');
        if (!ceibo) {
            this._notifyMissingCeibo();
            return;
        }
        const gen = this._gen;
        const out = await runCapture([ceibo, 'settings', 'set', key, state ? 'on' : 'off'], this._cancellable);
        if (out === null && gen === this._gen)
            this._notify('Ceibo Cap', 'No se pudo guardar el ajuste.');
    }

    // Pregunta a `ceibo-app update --json` (como mucho una vez cada 6 horas) y muestra «Actualizar a X ●».
    async _checkForUpdate() {
        const now = GLib.get_monotonic_time() / 1e6;
        if (this._lastUpdateCheck !== undefined && now - this._lastUpdateCheck < 6 * 3600)
            return;
        const ceibo = this._findProgram('ceibo-app');
        if (!ceibo)
            return;
        this._lastUpdateCheck = now;
        const gen = this._gen;
        const info = parseUpdateInfo(await runCapture([ceibo, 'update', '--json'], this._cancellable, 30));
        if (gen !== this._gen || !this._items.update)
            return;
        const notify = info && (!this._update || this._update.version !== info.version);
        this._update = info;
        const item = this._items.update;
        if (info) {
            item.label.clutter_text.set_markup(`Actualizar a ${info.version} <span foreground="#f08a1c">●</span>`);
            if (notify)
                this._notify('Ceibo Cap', `Hay una versión nueva: ${info.version}. Usá «Actualizar a ${info.version}» en el menú.`);
        }
        this._refreshMenu();
    }

    _openSettingsWindow() {
        const app = this._findProgram('ceibo-app');
        if (!app) {
            this._notifyMissingCeibo();
            return;
        }
        try {
            const proc = new Gio.Subprocess({argv: [app, '--settings'], flags: Gio.SubprocessFlags.NONE});
            proc.init(null);
            // Al cerrarse Ajustes se recarga: un atajo cambiado ahí se aplica sin reabrir el menú.
            const gen = this._gen;
            proc.wait_async(this._cancellable, (p, res) => {
                try {
                    p.wait_finish(res);
                } catch {
                    return;
                }
                if (gen === this._gen)
                    this._loadCeiboSettings();
            });
        } catch (e) {
            this._notify('Ceibo Cap', `No se pudo abrir Ajustes: ${e.message}`);
        }
    }

    // ¿Existe, es una carpeta y se puede escribir? Asíncrono, nunca bloquea el hilo del Shell:
    // true, false (no o error) o 'timeout' si no contesta en SAVE_DIR_PROBE_SECONDS (se cancela).
    _probeDir(path) {
        return new Promise(resolve => {
            const probe = {timerId: 0, cancellable: new Gio.Cancellable()};
            let settled = false;
            const finish = value => {
                if (settled)
                    return;
                settled = true;
                if (probe.timerId)
                    GLib.Source.remove(probe.timerId);
                probe.timerId = 0;
                this._saveDirProbes.delete(probe);
                resolve(value);
            };
            this._saveDirProbes.add(probe);
            probe.timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, SAVE_DIR_PROBE_SECONDS, () => {
                probe.timerId = 0;
                probe.cancellable.cancel();
                finish('timeout');
                return GLib.SOURCE_REMOVE;
            });
            Gio.File.new_for_path(path).query_info_async('standard::type,access::can-write',
                Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, probe.cancellable, (f, r) => {
                    try {
                        const info = f.query_info_finish(r);
                        finish(info.get_file_type() === Gio.FileType.DIRECTORY &&
                            info.get_attribute_boolean('access::can-write'));
                    } catch {
                        finish(false);
                    }
                });
        });
    }

    // La carpeta de «Guardar en» si está disponible; si no, la por defecto (`resolveSaveDir`).
    // Comprueba de forma asíncrona y guarda el resultado en `_lastSaveDir`; null si cambió la generación.
    async _recordingsDir() {
        const gen = this._gen;
        const home = GLib.get_home_dir();
        const {path} = saveDirCandidate(this._saveDir, home);
        const probe = path === null ? false : await this._probeDir(path);
        if (gen !== this._gen)
            return null;
        this._lastSaveDir = resolveSaveDir(this._saveDir, defaultRecordingsDir(), home, probe);
        return this._lastSaveDir;
    }

    // «Carpeta no disponible» una vez por apertura y por valor de `saveDir` (`saveDirNoticeToShow`).
    _notifySaveDirOnce(notice) {
        const r = saveDirNoticeToShow(notice, this._saveDir, this._saveDirNoticeFor);
        this._saveDirNoticeFor = r.notifiedFor;
        if (r.show)
            this._notify(SAVE_DIR_UNAVAILABLE_TITLE, notice);
    }

    // `warn`: desde el menú se avisa si la carpeta elegida no está disponible (al grabar ya se avisó).
    async _openFolder(warn = false) {
        const resolved = await this._recordingsDir();
        if (!resolved)
            return;
        const {dir, notice} = resolved;
        if (warn)
            this._notifySaveDirOnce(notice);
        GLib.mkdir_with_parents(dir, 0o755);
        try {
            Gio.AppInfo.launch_default_for_uri(Gio.File.new_for_path(dir).get_uri(), null);
        } catch (e) {
            this._notify('Ceibo Cap', `No se pudo abrir la carpeta: ${e.message}`);
        }
    }

    // ---- notificaciones ----
    _notify(title, body, onActivate = null) {
        if (this._destroyed || !this._indicator)
            return;
        if (!this._source) {
            this._source = new MessageTray.Source({title: 'Ceibo Cap', iconName: 'media-record-symbolic'});
            this._source.connect('destroy', () => {
                this._source = null;
            });
            Main.messageTray.add(this._source);
        }
        const n = new MessageTray.Notification({source: this._source, title, body});
        if (onActivate)
            n.connect('activated', onActivate);
        this._source.addNotification(n);
    }

    _notifyMissingCeibo() {
        this._notify('Falta ceibo-app',
            'No se encontró el comando «ceibo-app». Instalalo y asegurate de que esté en el PATH o en ~/.local/bin.');
    }

    // ---- grabación ----
    _toggle() {
        if (this._proc) {
            this._stop(false);
        } else {
            // Repite el último destino (ventana, app o pantalla), como macOS y Tauri.
            this._startLastTarget();
        }
    }

    // Antes de repetir una ventana o app comprueba con `ceibo-app windows --json` (async, con tiempo
    // límite) que siga ahí; si ya no está graba la pantalla completa y avisa (resolveLastTarget).
    async _startLastTarget() {
        if (this._resolvingTarget || this._starting)
            return;
        const last = this._gsettings?.get_string('last-target');
        const saved = resolveLastTarget(last, null).args;
        const ceibo = this._findProgram('ceibo-app');
        const support = this._support();
        if ((!saved.windowId && !saved.appName) || !ceibo || !support.allowed || support.portal) {
            this._start(saved.windowId, saved.appName);   // _start avisa si falta algo
            return;
        }
        const gen = this._gen;
        this._resolvingTarget = true;
        let text = null;
        try {
            text = await runCapture([ceibo, 'windows', '--json'], this._cancellable, WINDOWS_TIMEOUT_SECONDS);
        } finally {
            if (gen === this._gen)
                this._resolvingTarget = false;
        }
        if (gen !== this._gen)
            return;
        const {args, fellBack} = resolveLastTarget(last, text === null ? null : parseWindowList(text));
        if (fellBack)
            this._notify('Ceibo Cap', TARGET_GONE_MESSAGE);
        this._start(args.windowId, args.appName);
    }

    async _start(windowId = null, appName = null) {
        if (this._proc || this._starting)
            return;
        // Sin animación: si no, el menú que se está cerrando sale en los primeros cuadros.
        this._indicator.menu.close(closeAtOnce(PACKAGE_VERSION));
        // En Wayland el ajuste pudo cambiar (también a apagado) desde la última lectura: se vuelve a leer
        // SIEMPRE antes de decidir; si la lectura falla se conserva el último valor conocido.
        if (isWaylandSession(Meta)) {
            const gen = this._gen;
            this._starting = true;
            try {
                await this._refreshExperimental();
            } finally {
                if (gen === this._gen)
                    this._starting = false;
            }
            if (gen !== this._gen)
                return;
        }
        const support = this._support();
        if (!support.allowed) {
            // Se avisa en cada intento (menú o atajo): si no, el atajo parece roto.
            this._notify('Ceibo Cap', support.reason);
            return;
        }
        // Wayland con el portal: el selector del sistema elige qué grabar (no hay ventanas que pasar).
        if (support.portal) {
            windowId = null;
            appName = null;
        }
        const ceibo = this._findProgram('ceibo-app');
        if (!ceibo) {
            this._notifyMissingCeibo();
            return;
        }
        if (!GLib.find_program_in_path('ffmpeg')) {
            this._notify('Falta ffmpeg',
                'Instalá ffmpeg (por ejemplo: sudo apt install ffmpeg, o sudo dnf install ffmpeg) y volvé a intentar.');
            return;
        }
        const gen = this._gen;
        this._starting = true;
        let settings = null;
        try {
            // Con tiempo límite; si falla o vence se usan los valores por defecto y se graba igual.
            settings = await this._readCeiboSettings();
        } catch {
            settings = null;
        } finally {
            if (gen === this._gen)
                this._starting = false;
        }
        if (gen !== this._gen)
            return;
        const flags = notifyFlags(settings);
        this._notifyStart = flags.notifyStart;
        this._notifySaved = flags.notifySaved;
        this._revealOnStop = flags.revealOnStop;
        this._flags = flags;
        // `ceibo-app record` graba en la misma carpeta; el aviso se da una vez por apertura (o tras
        // cambiar la carpeta), sin demorar el arranque: la comprobación es asíncrona.
        if (settings)
            this._saveDir = settings.saveDir;
        this._recordingsDir().then(r => {
            if (r && gen === this._gen)
                this._notifySaveDirOnce(r.notice);
        });

        let proc;
        try {
            proc = new Gio.Subprocess({
                argv: recordArgv(ceibo, windowId, appName),
                flags: Gio.SubprocessFlags.STDIN_PIPE | Gio.SubprocessFlags.STDOUT_PIPE |
                    Gio.SubprocessFlags.STDERR_PIPE,
            });
            proc.init(null);
        } catch (e) {
            this._notify('Ceibo Cap', `No se pudo iniciar la grabación: ${e.message}`);
            return;
        }
        this._proc = proc;
        this._stopping = false;
        this._outputPath = null;
        this._lastStderr = '';
        this._startedAt = GLib.get_monotonic_time();
        this._startedWall = Math.floor(GLib.get_real_time() / 1000000);
        this._readLines(proc.get_stdout_pipe(), line => {
            const path = parseOutputPath(line);
            if (path)
                this._outputPath = path;
        });
        this._readLines(proc.get_stderr_pipe(), line => {
            if (line.trim() !== '')
                this._lastStderr = line.trim();
        });
        proc.wait_async(this._cancellable, (p, res) => this._onExit(p, res, gen));
        this._tickId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 1, () => {
            this._updateTime();
            return GLib.SOURCE_CONTINUE;
        });
        this._warned = {disk: false, big: false};
        if (this._flags.notifyDisk || this._flags.notifyBig) {
            this._alertId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, ALERT_POLL_SECONDS, () => {
                this._pollAlerts(gen);
                return GLib.SOURCE_CONTINUE;
            });
        }
        this._refreshState();
        if (this._notifyStart)
            this._notify('Grabación iniciada', 'Ceibo Cap está grabando la pantalla.');
    }

    // Drena el pipe hasta EOF (sin cancellable a propósito): si nadie lo lee, un pipe lleno puede
    // bloquear a ffmpeg, incluso durante el cierre tras disable(). Cierra el stream al terminar.
    _readLines(stream, onLine) {
        const data = new Gio.DataInputStream({base_stream: stream});
        const decoder = new TextDecoder();
        const next = () => {
            data.read_line_async(GLib.PRIORITY_DEFAULT, null, (s, res) => {
                try {
                    const [bytes] = s.read_line_finish(res);
                    if (bytes !== null) {
                        onLine(decoder.decode(bytes));
                        next();
                        return;
                    }
                } catch {
                    // pipe roto: se cierra abajo
                }
                s.close_async(GLib.PRIORITY_DEFAULT, null, null);
            });
        };
        next();
    }

    // Pide a la CLI que termine (Enter por stdin); fuerza la salida si tarda.
    _stop(quitAfter) {
        if (!this._proc)
            return;
        this._quitAfterStop = this._quitAfterStop || quitAfter;
        if (this._stopping)
            return;
        this._stopping = true;
        const proc = this._proc;
        const stdin = proc.get_stdin_pipe();
        stdin.write_bytes_async(new GLib.Bytes('\n'), GLib.PRIORITY_DEFAULT, this._cancellable, (s, res) => {
            try {
                s.write_bytes_finish(res);
            } catch {
                // el proceso pudo haber terminado
            }
            s.close_async(GLib.PRIORITY_DEFAULT, null, null);
        });
        this._killId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, STOP_TIMEOUT_SECONDS, () => {
            this._killId = 0;
            proc.force_exit();
            return GLib.SOURCE_REMOVE;
        });
        this._refreshState();
    }

    // disable() con grabación en curso: pide el cierre limpio sin esperar en el hilo principal.
    // Los lectores de stdout/stderr siguen drenando hasta EOF (ver _readLines). Excepción
    // documentada: queda UN temporizador de DETACH_TIMEOUT_SECONDS (5 s) que sobrevive a disable()
    // solo mientras ffmpeg termina de cerrar el archivo; se quita en cuanto el proceso sale y, si
    // vence, fuerza la salida. No toca objetos del shell. Sin él, un ffmpeg colgado seguiría vivo.
    _detachStop() {
        const proc = this._proc;
        this._proc = null;
        try {
            proc.get_stdin_pipe().write_bytes(new GLib.Bytes('\n'), null);
            proc.get_stdin_pipe().close(null);
        } catch {
            // ya terminó
        }
        let timeoutId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, DETACH_TIMEOUT_SECONDS, () => {
            timeoutId = 0;
            proc.force_exit();
            return GLib.SOURCE_REMOVE;
        });
        proc.wait_async(null, (p, res) => {
            if (timeoutId) {
                GLib.Source.remove(timeoutId);
                timeoutId = 0;
            }
            try {
                p.wait_finish(res);
            } catch {
                // nada que hacer
            }
        });
    }

    _onExit(proc, res, gen) {
        try {
            proc.wait_finish(res);
        } catch {
            return; // cancelado por disable()
        }
        if (gen !== this._gen || proc !== this._proc)
            return;
        const wasStopping = this._stopping;
        const ok = proc.get_if_exited() && proc.get_exit_status() === 0;
        this._removeTick();
        this._removeAlertPoll();
        if (this._killId) {
            GLib.Source.remove(this._killId);
            this._killId = 0;
        }
        this._proc = null;
        this._stopping = false;
        this._refreshState();

        if (ok) {
            this._finishSaved(gen, this._outputPath, this._startedWall);
        } else if (!wasStopping) {
            const line = this._lastStderr || 'sin detalles';
            this._notify('La grabación se detuvo', `ceibo-app terminó antes de tiempo: ${line}`);
        } else {
            this._notify('Grabación incompleta',
                `ceibo-app no terminó bien; el archivo puede estar incompleto. ${this._lastStderr}`.trim());
        }
        if (this._quitAfterStop) {
            this._quitAfterStop = false;
            this._disableSelf();
        }
    }

    async _finishSaved(gen, parsedPath, startedWall) {
        // «Mostrar la carpeta al detener» (revealOnStop): abre la carpeta de grabaciones (Linux: carpeta, no archivo).
        if (this._revealOnStop)
            this._openFolder();
        if (!this._notifySaved)
            return;
        // Respaldo (async, solo con avisos activos) si no se pudo leer la ruta de stdout.
        const path = parsedPath ?? await this._newestRecording(startedWall);
        if (gen !== this._gen)
            return;
        if (!path) {
            this._notify('Grabación guardada', 'La grabación quedó en la carpeta Grabaciones.');
            return;
        }
        let size = null;
        try {
            const info = await new Promise((resolve, reject) => {
                Gio.File.new_for_path(path).query_info_async('standard::size',
                    Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, this._cancellable, (f, r) => {
                        try {
                            resolve(f.query_info_finish(r));
                        } catch (e) {
                            reject(e);
                        }
                    });
            });
            size = info.get_size();
        } catch {
            size = null;
        }
        if (gen !== this._gen)
            return;
        const name = GLib.path_get_basename(path);
        this._notify('Grabación guardada', size === null ? name : `${name} (${formatSize(size)})`,
            () => this._openFolder());
    }

    // Respaldo: el archivo más nuevo de la carpeta, solo si se modificó en o después del inicio de
    // la grabación (evita nombrar uno viejo ajeno). Enumeración asíncrona; null si no hay ninguno.
    async _newestRecording(sinceUnix) {
        const gen = this._gen;
        try {
            const resolved = this._outputPath ? null : await this._recordingsDir();
            if (!this._outputPath && !resolved)
                return null;
            const dirPath = this._outputPath ? GLib.path_get_dirname(this._outputPath) : resolved.dir;
            const dir = Gio.File.new_for_path(dirPath);
            const en = await new Promise((resolve, reject) => {
                dir.enumerate_children_async('standard::name,time::modified',
                    Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, this._cancellable, (f, r) => {
                        try {
                            resolve(f.enumerate_children_finish(r));
                        } catch (e) {
                            reject(e);
                        }
                    });
            });
            let best = null;
            let bestTime = 0;
            try {
                for (;;) {
                    // Las páginas se piden una a una a propósito: cada llamada continúa el mismo enumerador.
                    // eslint-disable-next-line no-await-in-loop
                    const infos = await new Promise((resolve, reject) => {
                        en.next_files_async(64, GLib.PRIORITY_DEFAULT, this._cancellable, (e, r) => {
                            try {
                                resolve(e.next_files_finish(r));
                            } catch (err) {
                                reject(err);
                            }
                        });
                    });
                    if (infos.length === 0)
                        break;
                    for (const info of infos) {
                        const t = info.get_modification_date_time()?.to_unix() ?? 0;
                        if (t >= sinceUnix && t >= bestTime) {
                            bestTime = t;
                            best = info.get_name();
                        }
                    }
                }
            } finally {
                en.close_async(GLib.PRIORITY_DEFAULT, null, null);
            }
            if (gen !== this._gen)
                return null;
            return best ? GLib.build_filenamev([dirPath, best]) : null;
        } catch {
            return null;
        }
    }

    // ---- estado visible ----
    _elapsed() {
        return Math.floor((GLib.get_monotonic_time() - this._startedAt) / 1000000);
    }

    _updateTime() {
        if (!this._label || !this._proc)
            return;
        const text = formatElapsed(this._elapsed());
        this._label.text = text;
        this._items.stop?.label.set_text(`Detener grabación  ${text}`);
    }

    _refreshState() {
        if (!this._indicator)
            return;
        const recording = this._proc !== null;
        this._icon.gicon = recording ? this._iconRec : this._iconIdle;
        this._label.visible = recording;
        if (recording)
            this._indicator.add_style_class_name('ceibo-recording');
        else
            this._indicator.remove_style_class_name('ceibo-recording');
        if (recording)
            this._updateTime();
        this._refreshMenu();
    }

    _removeAlertPoll() {
        if (this._alertId) {
            GLib.Source.remove(this._alertId);
            this._alertId = 0;
        }
    }

    // Una consulta async de Gio: devuelve el GFileInfo o null si falla.
    _queryInfo(file, attributes, filesystem) {
        return new Promise(resolve => {
            const done = (f, r) => {
                try {
                    resolve(filesystem ? f.query_filesystem_info_finish(r) : f.query_info_finish(r));
                } catch {
                    resolve(null);
                }
            };
            if (filesystem)
                file.query_filesystem_info_async(attributes, GLib.PRIORITY_DEFAULT, this._cancellable, done);
            else
                file.query_info_async(attributes, Gio.FileQueryInfoFlags.NONE, GLib.PRIORITY_DEFAULT, this._cancellable, done);
        });
    }

    // Cada ~30 s grabando: espacio libre de la carpeta de destino y tamaño del archivo; la decisión
    // (umbrales, una vez por grabación, flags) es `alertsToRaise` en lib.js.
    async _pollAlerts(gen) {
        if (this._polling || !this._proc)
            return;
        this._polling = true;
        try {
            // Sin bloquear: la última carpeta conocida, y se refresca en segundo plano para la próxima vuelta.
            if (!this._outputPath)
                this._recordingsDir().catch(() => {});
            const dir = this._outputPath ? GLib.path_get_dirname(this._outputPath)
                : this._lastSaveDir?.dir ?? defaultRecordingsDir();
            const fsInfo = await this._queryInfo(Gio.File.new_for_path(dir), 'filesystem::free', true);
            const fileInfo = this._outputPath
                ? await this._queryInfo(Gio.File.new_for_path(this._outputPath), 'standard::size', false)
                : null;
            if (gen !== this._gen || !this._proc)
                return;
            const free = fsInfo ? Number(fsInfo.get_attribute_uint64('filesystem::free')) : null;
            const size = fileInfo ? fileInfo.get_size() : null;
            const raise = alertsToRaise(this._flags, free, size, this._warned);
            if (raise.disk) {
                this._warned.disk = true;
                this._notify('Poco espacio en disco', `Quedan ${formatSize(free)} libres en la carpeta de grabaciones.`);
            }
            if (raise.big) {
                this._warned.big = true;
                this._notify('Grabación grande', `El archivo ya pesa ${formatSize(size)}.`);
            }
        } finally {
            this._polling = false;
        }
    }

    _removeTick() {
        if (this._tickId) {
            GLib.Source.remove(this._tickId);
            this._tickId = 0;
        }
    }

    _quit() {
        if (this._proc)
            this._stop(true);
        else
            this._disableSelf();
    }

    _disableSelf() {
        Main.extensionManager.disableExtension(this.uuid);
    }
}
