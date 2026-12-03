//! Reglas del crate que no puede comprobar el compilador.
//!
//! 1. `unsafe` solo en `src/loopback_process.rs` (COM del loopback de proceso de Windows) y
//!    `src/wgc.rs` (Windows Graphics Capture + D3D11), que deben permitirlo a nivel de archivo.
//!    Excepciones locales a `unsafe_code = "forbid"`; la parte pura de WGC vive en
//!    `src/wgc_logic.rs`, sin `unsafe`.
//! 2. `[lints]` de ceibo-core es la copia de `[workspace.lints]` salvo `unsafe_code` = "deny".

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const ALLOWED: [&str; 2] = ["loopback_process.rs", "wgc.rs"];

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

/// Archivos del crate donde se busca `unsafe`: src, tests, build.rs, benches, examples.
fn crate_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for d in ["src", "tests", "benches", "examples"] {
        rust_files(&manifest_dir().join(d), &mut files);
    }
    let build = manifest_dir().join("build.rs");
    if build.exists() {
        files.push(build);
    }
    files
}

/// Archivos con `unsafe` que no están en `allowed`.
fn unsafe_outside(files: &[PathBuf], allowed: &[PathBuf]) -> Vec<String> {
    files
        .iter()
        .filter(|p| !allowed.contains(p))
        .filter(|p| has_unsafe(&std::fs::read_to_string(p).expect("read")))
        .map(|p| p.display().to_string())
        .collect()
}

/// Falta el archivo permitido o no tiene `#![allow(unsafe_code)]` a nivel de archivo.
fn allowed_problems(dir: &Path, allowed: &[&str]) -> Vec<String> {
    allowed
        .iter()
        .filter_map(|name| match std::fs::read_to_string(dir.join(name)) {
            Err(_) => Some(format!("{name}: falta el archivo")),
            Ok(t) if !t.lines().any(|l| l.trim() == "#![allow(unsafe_code)]") => Some(format!(
                "{name}: falta #![allow(unsafe_code)] a nivel de archivo"
            )),
            Ok(_) => None,
        })
        .collect()
}

#[test]
fn unsafe_only_in_the_two_allowed_files() {
    let src = manifest_dir().join("src");
    let problems = allowed_problems(&src, &ALLOWED);
    assert!(problems.is_empty(), "{problems:?}");
    let allowed: Vec<PathBuf> = ALLOWED.iter().map(|n| src.join(n)).collect();
    let bad = unsafe_outside(&crate_files(), &allowed);
    assert!(
        bad.is_empty(),
        "unsafe (o allow(unsafe_code)) fuera de {ALLOWED:?}: {bad:?}"
    );
}

#[test]
fn the_policy_detects_unsafe_elsewhere_and_missing_or_unallowed_files() {
    let dir = tempfile::tempdir().expect("tmp");
    let p = |n: &str| dir.path().join(n);
    std::fs::write(p("a.rs"), "#![allow(unsafe_code)]\nfn f() { unsafe {} }\n").expect("a");
    std::fs::write(p("b.rs"), "fn g() {}\n").expect("b");
    std::fs::write(p("c.rs"), "fn h() { unsafe {} }\n").expect("c");
    // `a.rs` está permitido; `c.rs` tiene unsafe sin permiso; `b.rs` no lo tiene.
    let files = vec![p("a.rs"), p("b.rs"), p("c.rs")];
    let bad = unsafe_outside(&files, &[p("a.rs")]);
    assert_eq!(bad.len(), 1);
    assert!(bad[0].ends_with("c.rs"));
    assert!(allowed_problems(dir.path(), &["a.rs"]).is_empty());
    // Sin el permiso a nivel de archivo, o con el archivo ausente, se informa.
    assert_eq!(allowed_problems(dir.path(), &["b.rs"]).len(), 1);
    assert_eq!(allowed_problems(dir.path(), &["a.rs", "nada.rs"]).len(), 1);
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
