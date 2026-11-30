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

// Hoy la captura usa `x11grab`: en una sesión Wayland no puede grabar. Devuelve si se permite y, si no, el motivo para el usuario.
export function recordingSupport(isWayland) {
    if (isWayland)
        return {allowed: false, reason: 'La captura en Wayland todavía no está disponible; iniciá sesión con X11.'};
    return {allowed: true, reason: null};
}
