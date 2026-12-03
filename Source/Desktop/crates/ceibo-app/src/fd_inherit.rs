//! ÚNICO archivo de `ceibo-app` con `unsafe` (excepción local a la política del workspace,
//! `unsafe_code = "forbid"`; la contención la vigila `tests/policy.rs`).
//!
//! Para qué: el fd de PipeWire que entrega el portal (`OpenPipeWireRemote`) nace con `FD_CLOEXEC`
//! y `gst-launch-1.0` (`pipewiresrc fd=<n>`) tiene que heredarlo. Se limpia la marca SOLO en el
//! proceso hijo, entre `fork` y `exec`, para que ffmpeg y cualquier otro hijo no lo hereden.
//! No verificado en una sesión real.
#![allow(unsafe_code)]

use std::process::Command;

#[cfg(unix)]
mod sys {
    use std::os::raw::c_int;

    pub const F_GETFD: c_int = 1;
    pub const F_SETFD: c_int = 2;
    pub const FD_CLOEXEC: c_int = 1;

    extern "C" {
        pub fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    }
}

/// Hace que `fd` (abierto en este proceso) sobreviva al `exec` de `cmd`, con el mismo número.
/// El llamador debe mantener `fd` abierto hasta después de `spawn`.
#[cfg(unix)]
pub fn inherit_in_child(cmd: &mut Command, fd: std::os::fd::RawFd) {
    use std::os::unix::process::CommandExt;
    // SAFETY: el cierre corre en el hijo tras `fork`, antes de `exec`: solo llama a `fcntl`, que
    // es seguro en ese contexto (async-signal-safe), no reserva memoria ni toma candados, y solo
    // opera sobre un entero. `fcntl` con `F_GETFD`/`F_SETFD` no tiene precondiciones de memoria.
    unsafe {
        cmd.pre_exec(move || {
            // SAFETY: llamada FFI a `fcntl` con comandos que solo leen o escriben las banderas
            // del descriptor; si `fd` no es válido devuelve -1 y se reporta como error.
            let flags = sys::fcntl(fd, sys::F_GETFD);
            if flags < 0 {
                return Err(std::io::Error::last_os_error());
            }
            if sys::fcntl(fd, sys::F_SETFD, flags & !sys::FD_CLOEXEC) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// Sin Unix no hay fd de PipeWire: nada que heredar.
#[cfg(not(unix))]
pub fn inherit_in_child(_cmd: &mut Command, _fd: i32) {}
