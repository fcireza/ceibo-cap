# Ceibo Cap shared contract

`ceibo-contract.json` is the source of truth for the values the macOS app (Swift), the desktop core (Rust) and the Settings window (JS) mirror: quality presets, hint texts, alert thresholds, setting keys with their defaults, and appearance values.

Each platform keeps its own storage (UserDefaults on macOS, `settings.json` on Linux/Windows); this file changes nothing on disk. It only makes drift fail a test.

- Swift: `Source/macOS/Tests/ceiboTests/ContractTests.swift` (found relative to `#filePath`).
- Rust: `contract_*` tests in `ceibo-core` (`quality.rs`, `settings.rs`, `alerts.rs`), reading the file with `include_str!`.
- JS: `Source/Desktop/crates/ceibo-app/ui/logic.test.js` (node `fs`).

Change a value here and in the code together; the tests that read it fail until they agree. Keys in `settings` use the JSON (camelCase) name; `swiftKey` marks the one UserDefaults key that differs. The optional `platforms` field lists the OSes a key applies to (`macos`, `windows`, `linux`); a key without it applies to every platform (e.g. `experimental` is `["windows", "linux"]`, so macOS has no Prefs for it).
Not every platform covers every section: Rust has no hint texts (the Settings window supplies them), and Swift tests do not read UserDefaults, so setting defaults are checked in Rust only.
