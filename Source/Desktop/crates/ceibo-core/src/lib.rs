//! Lógica pura de Ceibo (ajustes, calidad, avisos, rutas y comando ffmpeg).
//! Refleja la app de macOS (Source/macOS/Sources/ceibo) y se comporta igual en todos los sistemas.

pub mod alerts;
pub mod app_audio;
pub mod dshow;
pub mod loopback;
#[cfg(windows)]
mod loopback_process;
pub mod paths;
pub mod portal;
pub mod process;
pub mod quality;
pub mod record;
pub mod requirements;
pub mod settings;
pub mod shortcut;
pub mod update;
pub mod updater;
#[cfg(windows)]
mod wgc;
pub mod wgc_logic;
pub mod windows;

/// El contrato compartido entre Swift, Rust y JS (`Source/contract/ceibo-contract.json`).
#[cfg(test)]
pub(crate) fn contract() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../../contract/ceibo-contract.json"))
        .expect("contract json")
}
