# Agent rules

## Feature parity
- Any new feature must be implemented at parity on every supported platform (macOS, Windows, Linux X11, GNOME extension) in the same change.
- If a feature is requested for only one system, do not implement it elsewhere and do not skip the others silently: record the missing platforms as possible technical debt in `odd/tasks/parity-gaps.md` (a new row under "Remaining differences" or an S#/T# entry, following its format) plus a Log line quoting the request verbatim.

## Unsafe code
- The workspace policy is `unsafe_code = forbid`. Two crates carry a lint copy with `deny` instead, so that a single file can opt in with `#![allow(unsafe_code)]`:
  - `ceibo-core`: only `loopback_process.rs` (Windows per-app audio, WASAPI process loopback via COM) and `wgc.rs` (Windows Graphics Capture). COM/WinRT calls have no safe wrapper in the `windows` crate.
  - `ceibo-app`: only `fd_inherit.rs` (clears `FD_CLOEXEC` on the PipeWire fd so `gst-launch-1.0` inherits it).
- The text-scanning policy tests (`crates/ceibo-core/tests/policy.rs`, `crates/ceibo-app/tests/policy.rs`) fail on `unsafe` or `allow(unsafe_code)` anywhere else and on drift of those lint copies.
- Any new `unsafe` needs the user's explicit approval first, a `// SAFETY:` comment on every block, its own file, and a containment test in the policy tests. Do not widen the existing files.
- Code that only exists on one OS must be gated with `cfg` (`cfg(unix)`, `cfg(windows)`) so the other OSes do not compile it: ungated, it is dead code or an unused dependency and fails `-D warnings` in CI (Windows CI found this several times; a Mac cannot).
