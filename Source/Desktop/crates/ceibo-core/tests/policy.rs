//! Reglas del crate que no puede comprobar el compilador.
//!
//! 1. `unsafe` solo en `src/loopback_process.rs` (COM del loopback de proceso de Windows), que
//!    debe permitirlo a nivel de archivo. Excepción local a `unsafe_code = "forbid"`.
//! 2. `[lints]` de ceibo-core es la copia de `[workspace.lints]` salvo `unsafe_code` = "deny".

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const ALLOWED: &str = "loopback_process.rs";

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return; // carpeta opcional (benches, examples) que no existe
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

/// Si en `i` (inicio de palabra) empieza `r"`, `r#"`, `br"` o `br#"`, el índice tras el prefijo.
fn raw_string_open(c: &[char], i: usize) -> Option<usize> {
    let prefix = match (c[i], c.get(i + 1)) {
        ('r', _) => 1,
        ('b', Some('r')) => 2,
        _ => return None,
    };
    let mut j = i + prefix;
    while c.get(j) == Some(&'#') {
        j += 1;
    }
    (c.get(j) == Some(&'"')).then_some(i + prefix)
}

/// Identificadores del código, sin comentarios (`//`, `/* */` anidados), cadenas (normales,
/// de bytes y crudas `r#"…"#`) ni literales de carácter.
fn identifiers(src: &str) -> Vec<String> {
    let c: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    while i < c.len() {
        let next = c.get(i + 1).copied();
        if c[i] == '/' && next == Some('/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if c[i] == '/' && next == Some('*') {
            let mut depth = 1;
            i += 2;
            while i < c.len() && depth > 0 {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if let Some(open) = raw_string_open(&c, i) {
            // Cadena cruda (`r#"…"#`) o cruda de bytes (`br#"…"#`): `open` es el índice del
            // primer `#` o de la comilla de apertura.
            let mut hashes = 0;
            i = open;
            while c[i] == '#' {
                hashes += 1;
                i += 1;
            }
            i += 1;
            while i < c.len() {
                if c[i] == '"' && (1..=hashes).all(|k| c.get(i + k) == Some(&'#')) {
                    i += 1 + hashes;
                    break;
                }
                i += 1;
            }
        } else if c[i] == '"' {
            i += 1;
            while i < c.len() && c[i] != '"' {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c[i] == '\'' {
            // Carácter ('a', '\n', '\'') o lifetime ('a sin cierre).
            if next == Some('\\') {
                i += 2;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if c.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if ident(c[i]) {
            let start = i;
            while i < c.len() && ident(c[i]) {
                i += 1;
            }
            out.push(c[start..i].iter().collect());
        } else {
            i += 1;
        }
    }
    out
}

/// `unsafe` o el nombre del lint (`#[allow(unsafe_code)]` también cuenta, aunque no haya `unsafe`).
fn has_unsafe(src: &str) -> bool {
    identifiers(src)
        .iter()
        .any(|t| t == "unsafe" || t == "unsafe_code")
}

#[test]
fn the_scanner_ignores_comments_strings_and_chars() {
    assert!(has_unsafe("fn f() { unsafe { g() } }"));
    assert!(has_unsafe("unsafe fn f() {}"));
    assert!(!has_unsafe(
        "// unsafe\n/* unsafe /* x */ unsafe */ let s = \"unsafe\";"
    ));
    assert!(!has_unsafe(
        "let s = r#\"a \"unsafe\" b\"#; let c = '\"'; let d = '\\'';"
    ));
    assert!(has_unsafe("let c = '\"'; unsafe {}"));
    assert!(has_unsafe("#[allow(unsafe_code)] fn f() {}"));
    assert!(has_unsafe("#![allow(unsafe_code)]"));
    assert!(!has_unsafe("fn unsafe_only() {}"));
    assert!(has_unsafe("fn f<'a>(x: &'a u8) { unsafe {} }"));
}

#[test]
fn the_scanner_handles_byte_strings_and_byte_chars() {
    // `unsafe` dentro de cadenas de bytes: no se informa.
    assert!(!has_unsafe(
        "let a = b\"unsafe\"; let b = br\"unsafe\"; let c = br#\"unsafe\"#;"
    ));
    assert!(!has_unsafe("let a = br#\"x \" unsafe \" y\"#;"));
    // Una comilla dentro de `br#"…"#` no abre una cadena: el `unsafe` real se detecta.
    assert!(has_unsafe("let a = br#\"un\"safe\"#; unsafe { g() }"));
    assert!(has_unsafe("let a = br\"x\"; unsafe {}"));
    // Caracteres de bytes, incluida la comilla.
    assert!(has_unsafe("let a = b'\"'; unsafe {}"));
    assert!(!has_unsafe("let a = b'\\''; let s = \"unsafe\";"));
    // Un identificador que termina en `r` o `br` no es un prefijo.
    assert!(has_unsafe("let abr = 1; let s = abr; unsafe {}"));
}

#[test]
fn unsafe_only_in_the_process_loopback_file() {
    let src = manifest_dir().join("src");
    let allowed = src.join(ALLOWED);
    let text = std::fs::read_to_string(&allowed).expect("existe src/loopback_process.rs");
    assert!(
        text.lines().any(|l| l.trim() == "#![allow(unsafe_code)]"),
        "{ALLOWED} debe permitir unsafe a nivel de archivo"
    );
    // Todo el crate: src, tests, build.rs, benches, examples.
    let mut files = Vec::new();
    for d in ["src", "tests", "benches", "examples"] {
        rust_files(&manifest_dir().join(d), &mut files);
    }
    let build = manifest_dir().join("build.rs");
    if build.exists() {
        files.push(build);
    }
    let bad: Vec<_> = files
        .iter()
        .filter(|p| **p != allowed)
        .filter(|p| has_unsafe(&std::fs::read_to_string(p).expect("read")))
        .map(|p| p.display().to_string())
        .collect();
    assert!(
        bad.is_empty(),
        "unsafe (o allow(unsafe_code)) fuera de {ALLOWED}: {bad:?}"
    );
}

/// `tabla.lint` → valor, de las secciones `[<prefix>.<tabla>]` (lector de líneas mínimo).
fn lints(toml: &str, prefix: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut table: Option<String> = None;
    for line in toml.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            table = line
                .trim_matches(|c| c == '[' || c == ']')
                .strip_prefix(&format!("{prefix}."))
                .map(str::to_string);
        } else if let (Some(t), Some((k, v))) = (&table, line.split_once('=')) {
            out.insert(format!("{t}.{}", k.trim()), v.trim().to_string());
        }
    }
    out
}

fn lint_drift(workspace: &str, core: &str) -> Result<(), String> {
    let mut expected = lints(workspace, "workspace.lints");
    if expected.is_empty() {
        return Err("no se encontró [workspace.lints]".into());
    }
    let unsafe_rule = expected.get_mut("rust.unsafe_code");
    match unsafe_rule {
        Some(v) if v == "\"forbid\"" => *v = "\"deny\"".into(),
        other => return Err(format!("workspace unsafe_code inesperado: {other:?}")),
    }
    let actual = lints(core, "lints");
    if actual == expected {
        Ok(())
    } else {
        Err(format!("esperado {expected:?}, hay {actual:?}"))
    }
}

#[test]
fn core_lints_are_the_workspace_lints_with_unsafe_denied() {
    let core = std::fs::read_to_string(manifest_dir().join("Cargo.toml")).expect("core");
    let ws = std::fs::read_to_string(manifest_dir().join("../../Cargo.toml")).expect("workspace");
    lint_drift(&ws, &core).expect("copia de lints");
}

#[test]
fn lint_drift_is_detected() {
    let ws = "[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\n[workspace.lints.clippy]\nunwrap_used = \"warn\"\n";
    let core = "[lints.rust]\nunsafe_code = \"deny\"\n\n[lints.clippy]\nunwrap_used = \"warn\"\n";
    assert!(lint_drift(ws, core).is_ok());
    let added = format!("{ws}expect_used = \"warn\"\n");
    assert!(
        lint_drift(&added, core).is_err(),
        "lint nuevo en el workspace"
    );
    let changed = ws.replace("unwrap_used = \"warn\"", "unwrap_used = \"deny\"");
    assert!(lint_drift(&changed, core).is_err(), "lint cambiado");
    let core_forbid = core.replace("\"deny\"", "\"forbid\"");
    assert!(lint_drift(ws, &core_forbid).is_err());
}
