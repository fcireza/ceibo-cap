// SPDX-FileCopyrightText: 2026 Federico Cireza
// SPDX-License-Identifier: GPL-2.0-or-later
// Ayudantes puros de la extensión (sin imports gi://), para poder probarlos con `node --test`.

function pad(n) {
    return String(n).padStart(2, '0');
}

export function formatElapsed(seconds) {
    return `${pad(Math.floor(seconds / 60))}:${pad(seconds % 60)}`;
}

export function formatSize(bytes) {
    if (bytes >= 1024 ** 3)
        return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
    // Menos de 1 MB pero que redondea a 1024 KB (p. ej. 1023.9 KB): se muestra como MB.
    if (bytes >= 1024 ** 2 || Math.round(bytes / 1024) >= 1024)
        return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

const OUTPUT_LINE = /^(?:Archivo|Grabación guardada):\s*(.+)$/;

// Devuelve la ruta del archivo si la línea de stdout de `ceibo-app record` la informa; si no, null.
export function parseOutputPath(line) {
    const m = line.match(OUTPUT_LINE);
    return m ? m[1].trim() : null;
}

// Interpreta la salida JSON de `ceibo-app settings`; null si no es un objeto JSON válido.
export function parseCeiboSettings(text) {
    if (typeof text !== 'string')
        return null;
    try {
        const v = JSON.parse(text);
        return v !== null && typeof v === 'object' && !Array.isArray(v) ? v : null;
    } catch {
        return null;
    }
}

// Valores por defecto cuando la lectura falla: avisar al guardar sí, al iniciar no.
export function notifyFlags(settings) {
    return {
        notifyStart: settings ? settings.notifyStart === true : false,
        notifySaved: settings ? settings.notifySaved !== false : true,
        revealOnStop: settings ? settings.revealOnStop !== false : true,
        notifyDisk: settings ? settings.notifyDisk !== false : true,
        notifyBig: settings ? settings.notifyBig !== false : true,
        notifyBigGb: settings && Number.isInteger(settings.notifyBigGb) && settings.notifyBigGb > 0 ? settings.notifyBigGb : 5,
    };
}

/** Which menu items show while idle or recording (design 04: recording shows only Stop, folder, Appearance, Settings, Quit). */
export function menuVisibility(recording, hasUpdate) {
    return {
        stop: recording,
        targets: !recording,
        audio: !recording,
        update: !recording && !!hasUpdate,
    };
}

// Salida de `ceibo-app update --json`: {version, url} si hay una versión nueva, si no null.
export function parseUpdateInfo(text) {
    try {
        const v = JSON.parse(String(text));
        if (v && v.available === true && typeof v.latest === 'string' && typeof v.url === 'string')
            return {version: v.latest, url: v.url};
    } catch {
        // salida que no es JSON: sin actualización conocida
    }
    return null;
}

const ACCEL_MODIFIERS = {Ctrl: '<Primary>', Alt: '<Alt>', Shift: '<Shift>', Super: '<Super>'};

// «Ctrl+Alt+R» (el ajuste `shortcut` de ceibo-app) → «<Primary><Alt>r» (GSettings); null si no es un atajo válido.
export function shortcutToAccelerator(shortcut) {
    if (typeof shortcut !== 'string')
        return null;
    const parts = shortcut.split('+').map(p => p.trim());
    const main = parts.pop();
    if (!/^(?:[A-Za-z0-9]|F(?:[1-9]|1[0-2]))$/i.test(main))
        return null;
    let mods = '';
    for (const p of parts) {
        const mod = ACCEL_MODIFIERS[p];
        if (!mod || mods.includes(mod))
            return null;
        mods += mod;
    }
    if (!/<Primary>|<Alt>|<Super>/.test(mods))
        return null;
    // Letras y dígitos en minúscula; F1–F12 son nombres de keysym y quedan como están.
    return `${mods}${/^F/i.test(main) && main.length > 1 ? main.toUpperCase() : main.toLowerCase()}`;
}

// ¿Hay que escribir `accel` en `toggle-recording`? `current` es la lista guardada;
// <Control> y <Primary> son lo mismo (el valor por defecto del esquema usa <Control>).
export function acceleratorNeedsUpdate(current, accel) {
    if (!accel)
        return false;
    const norm = a => String(a).replaceAll('<Control>', '<Primary>');
    return !(Array.isArray(current) && current.length === 1 && norm(current[0]) === accel);
}

// Wayland: sin el ajuste `experimental` la captura no existe (la extensión no graba nada y avisa).
// Con `experimental` activo `ceibo-app record` graba por el portal xdg-desktop-portal ScreenCast
// (no verificado en máquinas reales) y la extensión lo delega: `portal` indica que el sistema
// elige qué grabar (no hay ventanas que listar). En X11 nada cambia. Devuelve si se permite y,
// si no, el motivo para el usuario.
export function recordingSupport(isWayland, experimental = false) {
    if (isWayland && experimental === true)
        return {allowed: true, reason: null, portal: true};
    if (isWayland)
        return {allowed: false, reason: 'En Wayland la captura es experimental: activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece.'};
    return {allowed: true, reason: null};
}

// Mutter 50+ no tiene `Meta.is_wayland_compositor()` (GJS devuelve `undefined`): ahí toda sesión es Wayland.
export function isWaylandSession(Meta) {
    return Meta.is_wayland_compositor?.() ?? true;
}

// Argumento de `menu.close()` para cerrarlo sin animación: GNOME 51 lo cambió de un número a un objeto.
export function closeAtOnce(shellVersion) {
    return Number.parseInt(shellVersion, 10) >= 51 ? {animate: false} : 0;
}

// `experimental` de `ceibo-app settings` (solo `true` lo activa; falta o basura = apagado).
export function experimentalEnabled(settings) {
    return !!settings && settings.experimental === true;
}

// Valor nuevo del `experimental` en caché a partir del anterior y del resultado de leer
// `ceibo-app settings` (`null` = la lectura falló o venció): un fallo pasajero conserva el último
// valor conocido en vez de apagarlo; una lectura correcta manda (apagarlo se respeta).
export function nextExperimental(previous, readResult) {
    if (readResult === null || readResult === undefined || typeof readResult !== 'object' || Array.isArray(readResult))
        return previous === true;
    return experimentalEnabled(readResult);
}

// Entrada del menú cuando graba el portal de Wayland: el selector del sistema elige qué grabar.
export const WAYLAND_PICKER_LABEL = 'Grabar pantalla o ventana (elige el sistema)';

export const DEFAULT_SHORTCUT_LABEL = 'Ctrl+Alt+R';

// Texto del atajo que se muestra en «Grabar pantalla completa» y «Detener grabación»: el ajuste
// `shortcut` tal cual si es un atajo válido; si falta o no es válido, el valor por defecto.
export function shortcutLabel(shortcut) {
    return shortcutToAccelerator(shortcut) ? shortcut : DEFAULT_SHORTCUT_LABEL;
}

// Salida de `ceibo-app windows --json`: [{app, windows: [{id, title}]}] (ver fixtures/windows.json).
// Devuelve la lista limpia; lo que no es JSON o no tiene esa forma da []. Se descartan las apps sin
// nombre, las ventanas sin título y las que no tienen un id X11 (`0x…`), que luego se pasa a `--window`.
export function parseWindowList(text) {
    let v;
    try {
        v = JSON.parse(String(text));
    } catch {
        return [];
    }
    if (!Array.isArray(v))
        return [];
    const apps = [];
    for (const a of v) {
        if (!a || typeof a.app !== 'string' || !a.app.trim() || !Array.isArray(a.windows))
            continue;
        const windows = a.windows
            .filter(w => w && typeof w.id === 'string' && /^0x[0-9a-fA-F]+$/.test(w.id) && typeof w.title === 'string' && w.title.trim())
            .map(w => ({id: w.id, title: w.title}));
        if (windows.length)
            apps.push({app: a.app, windows});
    }
    return apps;
}

// Argumentos de `ceibo-app record`: con `windowId` (id X11 `0x…`, el de `parseWindowList`) graba esa
// ventana; con `appName` («Todas las ventanas»: el nombre de la app tal como lo lista
// `ceibo-app windows --json`) graba el área que cubre sus ventanas visibles: `ceibo-app` calcula el
// rectángulo al arrancar (una sola fuente), aquí no hay geometría. Sin id ni nombre, o si no
// tienen una forma válida, la pantalla completa.
export function recordArgv(ceibo, windowId, appName) {
    const argv = [ceibo, 'record'];
    if (typeof windowId === 'string' && /^0x[0-9a-fA-F]+$/.test(windowId))
        argv.push('--window', windowId);
    else if (typeof appName === 'string' && appName.trim() !== '' && !appName.startsWith('-') && !appName.includes('\0'))
        argv.push('--app', appName);
    return argv;
}

// Valor de `last-target` de «Todas las ventanas» (el mismo `app:<nombre>` que guarda la bandeja).
export const lastTargetForApp = appName => `app:${appName}`;

export const NO_WINDOWS_LABEL = 'No hay ventanas disponibles';
export const ALL_WINDOWS_LABEL = 'Todas las ventanas';
// Lista vacía porque falta x11-utils (diseño 04); el detalle está en Ajustes → «Faltan requisitos».
export const MISSING_XPROP_LABEL = 'Falta xprop (paquete x11-utils)';

// Salida de `ceibo-app requirements --json`: {"missing": [{id, title, hint}]} (ver
// fixtures/requirements.json). Devuelve la lista; lo que no es JSON o no tiene esa forma da [], igual
// que si no faltara nada (la línea vuelve a «No hay ventanas disponibles»).
export function parseRequirements(text) {
    let v;
    try {
        v = JSON.parse(String(text));
    } catch {
        return [];
    }
    if (!v || !Array.isArray(v.missing))
        return [];
    return v.missing
        .filter(r => r && ['id', 'title', 'hint'].every(k => typeof r[k] === 'string'))
        .map(r => ({id: r.id, title: r.title, hint: r.hint}));
}

// La única línea deshabilitada de «Grabar una app» con la lista vacía: si falta x11-utils lo dice;
// si no, «No hay ventanas disponibles». (La extensión solo corre en Linux.)
export function emptyWindowsLabel(missing) {
    return Array.isArray(missing) && missing.some(r => r?.id === 'x11-utils') ? MISSING_XPROP_LABEL : NO_WINDOWS_LABEL;
}

// Valor de `last-target` → {windowId, appName} para `recordArgv`: `0x…` es una ventana, `app:<nombre>`
// es «Todas las ventanas»; vacío, `screen` o malformado → pantalla completa (ambos null).
export function lastTargetToArgs(value) {
    const none = {windowId: null, appName: null};
    if (typeof value !== 'string')
        return none;
    if (/^0x[0-9a-fA-F]+$/.test(value))
        return {windowId: value, appName: null};
    if (value.startsWith('app:')) {
        const appName = value.slice(4);
        if (appName.trim() !== '' && !appName.startsWith('-') && !appName.includes('\0'))
            return {windowId: null, appName};
    }
    return none;
}

// Aviso cuando el último destino ya no existe (el mismo texto que la bandeja de Tauri).
export const TARGET_GONE_MESSAGE = 'La ventana o app que habías elegido ya no está: se graba la pantalla completa.';

// Qué grabar al repetir `last-target` (atajo o clic). `windows` es la lista de `parseWindowList`:
// una ventana `0x…` tiene que seguir en la lista y `app:<nombre>` tiene que seguir teniendo ventanas;
// si no, pantalla completa con `fellBack` (hay que avisar). Si la lista no está (null) o vino vacía
// (falló el listado, falta xprop) se confía en el destino guardado y `ceibo-app` informa el error.
export function resolveLastTarget(lastTarget, windows) {
    const args = lastTargetToArgs(lastTarget);
    if ((!args.windowId && !args.appName) || !Array.isArray(windows) || windows.length === 0)
        return {args, fellBack: false};
    const present = args.windowId
        ? windows.some(a => a.windows.some(w => w.id.toLowerCase() === args.windowId.toLowerCase()))
        : windows.some(a => a.app === args.appName && a.windows.length > 0);
    return present ? {args, fellBack: false} : {args: {windowId: null, appName: null}, fellBack: true};
}

// ¿El ítem de la app padre lleva ✓? Sí si la app misma o alguna de sus ventanas es el `last-target`.
export function appIsLastTarget(lastTarget, appName, windowIds) {
    return lastTarget === lastTargetForApp(appName) || windowIds.includes(lastTarget);
}

// Umbral de poco espacio libre: Source/contract/ceibo-contract.json `alerts.lowDiskBytes`
// (= LOW_DISK_THRESHOLD_BYTES en Source/Desktop/crates/ceibo-core/src/alerts.rs, 10 GB decimales).
export const LOW_DISK_THRESHOLD_BYTES = 10_000_000_000;
// El tamaño `notifyBigGb` son GB decimales (alerts.rs `should_warn_big_file`).
const BYTES_PER_GB = 1_000_000_000;

// Qué avisos hay que mostrar ahora (una vez por grabación: `warned` = {disk, big}); espejo de
// `should_warn_low_disk` / `should_warn_big_file` de alerts.rs. `freeBytes`/`fileBytes` pueden ser null.
export function alertsToRaise(flags, freeBytes, fileBytes, warned) {
    return {
        disk: flags.notifyDisk && !warned.disk && typeof freeBytes === 'number' && freeBytes < LOW_DISK_THRESHOLD_BYTES,
        big: flags.notifyBig && !warned.big && typeof fileBytes === 'number' && fileBytes >= flags.notifyBigGb * BYTES_PER_GB,
    };
}

// «Guardar en»: título y cuerpo del aviso cuando la carpeta elegida no se puede usar (el mismo texto
// que la app de macOS y que `ceibo-app`).
export const SAVE_DIR_UNAVAILABLE_TITLE = 'Carpeta no disponible';

// Quita los `/` finales sin tocar la raíz.
function trimTrailingSlashes(path) {
    let out = path;
    while (out.length > 1 && out.endsWith('/'))
        out = out.slice(0, -1);
    return out;
}

// Ruta absoluta a comprobar para el ajuste `saveDir` de `ceibo-app settings`: {empty: true} si está
// vacío o ausente (carpeta por defecto, sin comprobar nada); si no, {empty: false, path} con `~` y
// `~/…` expandidos con `home`, o path null si es relativa (nunca se sigue) o falta `home`.
export function saveDirCandidate(setting, home) {
    const raw = typeof setting === 'string' ? setting.trim() : '';
    if (raw === '')
        return {empty: true, path: null};
    const s = trimTrailingSlashes(raw);
    if (s === '~' || s.startsWith('~/'))
        return {empty: false, path: home ? trimTrailingSlashes(home + s.slice(1)) : null};
    return {empty: false, path: s.startsWith('/') ? s : null};
}

// Decisión pura (espejo de `resolve_save_dir` en Source/Desktop/crates/ceibo-core/src/paths.rs):
// `probe` es el resultado de comprobar `saveDirCandidate(...).path`: true (existe, es una carpeta y se
// puede escribir), false (no, o error) o 'timeout' (no contestó a tiempo: montaje inalcanzable).
// Solo true usa la carpeta elegida. Devuelve {dir, notice}; `notice` es null o el cuerpo del aviso.
export function resolveSaveDir(setting, defaultDir, home, probe) {
    const {empty, path} = saveDirCandidate(setting, home);
    if (empty)
        return {dir: defaultDir, notice: null};
    if (path !== null && probe === true)
        return {dir: path, notice: null};
    return {dir: defaultDir, notice: `La carpeta elegida no está disponible; se usa ${defaultDir}.`};
}

// «Carpeta no disponible» una vez por apertura (como macOS y la bandeja de `ceibo-app`), no en cada
// grabación. `notifiedFor` es el ajuste `saveDir` para el que ya se avisó (null: ninguno); cambiar
// la carpeta en Ajustes vuelve a habilitar el aviso. Devuelve {show, notifiedFor} (el nuevo valor).
// La carpeta elegida nunca se crea: una ruta escrita a mano en un montaje desconectado dejaría
// carpetas sueltas en el punto de montaje vacío.
export function saveDirNoticeToShow(notice, setting, notifiedFor) {
    const key = typeof setting === 'string' ? setting.trim() : '';
    if (!notice || notifiedFor === key)
        return {show: false, notifiedFor};
    return {show: true, notifiedFor: key};
}
