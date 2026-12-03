//! Política de `unsafe` en ceibo-app: el workspace prohíbe `unsafe_code` (`forbid`); este crate
//! lo rebaja a `deny` solo para `src/fd_inherit.rs`. Estas pruebas vigilan que el `unsafe` no se
//! extienda a ningún otro archivo del crate y que los lints no se desvíen de los del workspace.

use std::fs;
use std::path::{Path, PathBuf};

const ALLOWED: &str = "src/fd_inherit.rs";

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Todos los `.rs` del crate (src, tests, benches, examples y build.rs).
fn rust_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let root = crate_dir();
    let mut out = vec![];
    for d in ["src", "tests", "benches", "examples"] {
        walk(&root.join(d), &mut out);
    }
    if root.join("build.rs").is_file() {
        out.push(root.join("build.rs"));
    }
    out.sort();
    out
}

/// Devuelve el código de `src` con comentarios (de línea y de bloque anidados), cadenas,
/// cadenas crudas, cadenas de bytes y caracteres reemplazados por espacios (los saltos de línea
/// se conservan). Lo que queda es solo código: ahí se buscan `unsafe` y `allow(unsafe_code)`.
fn code_only(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let blank = |out: &mut String, c: char| out.push(if c == '\n' { '\n' } else { ' ' });
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        // Comentario de línea.
        if c == '/' && next == Some('/') {
            while i < b.len() && b[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        // Comentario de bloque, anidable.
        if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < b.len() {
                if b[i] == '/' && b.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if b[i] == '*' && b.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut out, b[i]);
                    i += 1;
                }
            }
            continue;
        }
        // Cadena cruda (r"…", r#"…"#, br"…", cr"…") solo si no sigue a un identificador.
        let prev_ident = i > 0 && (b[i - 1].is_alphanumeric() || b[i - 1] == '_');
        if !prev_ident && (c == 'r' || ((c == 'b' || c == 'c') && next == Some('r'))) {
            let mut j = i + usize::from(c != 'r') + 1;
            let mut hashes = 0;
            while b.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if b.get(j) == Some(&'"') {
                while i <= j {
                    out.push(' ');
                    i += 1;
                }
                while i < b.len() {
                    if b[i] == '"' && (0..hashes).all(|k| b.get(i + 1 + k) == Some(&'#')) {
                        for _ in 0..=hashes {
                            out.push(' ');
                        }
                        i += 1 + hashes;
                        break;
                    }
                    blank(&mut out, b[i]);
                    i += 1;
                }
                continue;
            }
        }
        // Cadena normal o de bytes ("…", b"…", c"…").
        if c == '"' || (!prev_ident && (c == 'b' || c == 'c') && next == Some('"')) {
            if c != '"' {
                out.push(' ');
                i += 1;
            }
            out.push(' ');
            i += 1;
            while i < b.len() {
                if b[i] == '\\' {
                    out.push(' ');
                    i += 1;
                    if i < b.len() {
                        blank(&mut out, b[i]);
                        i += 1;
                    }
                } else if b[i] == '"' {
                    out.push(' ');
                    i += 1;
                    break;
                } else {
                    blank(&mut out, b[i]);
                    i += 1;
                }
            }
            continue;
        }
        // Carácter ('x', '\n', b'x') frente a una vida ('a) o una etiqueta.
        if c == '\'' || (!prev_ident && c == 'b' && next == Some('\'')) {
            let q = if c == 'b' { i + 1 } else { i };
            let body = q + 1;
            let close = if b.get(body) == Some(&'\\') {
                // Escape: busca la comilla de cierre (\u{…} incluido).
                (body + 1..b.len().min(body + 12)).find(|&k| b[k] == '\'')
            } else if b.get(body + 1) == Some(&'\'') && b.get(body) != Some(&'\'') {
                Some(body + 1)
            } else {
                None
            };
            if let Some(end) = close {
                while i <= end {
                    out.push(' ');
                    i += 1;
                }
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn has_word(code: &str, word: &str) -> bool {
    let bytes = code.as_bytes();
    let mut from = 0;
    while let Some(pos) = code[from..].find(word) {
        let s = from + pos;
        let e = s + word.len();
        let before = s == 0 || !(bytes[s - 1].is_ascii_alphanumeric() || bytes[s - 1] == b'_');
        let after = e >= bytes.len() || !(bytes[e].is_ascii_alphanumeric() || bytes[e] == b'_');
        if before && after {
            return true;
        }
        from = e;
    }
    false
}

/// `allow(unsafe_code)` o `expect(unsafe_code)`, con cualquier espacio dentro; vale también
/// dentro de `cfg_attr(…, allow(unsafe_code))`.
fn allows_unsafe_code(code: &str) -> bool {
    let squashed: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    ["allow(unsafe_code", "expect(unsafe_code"]
        .iter()
        .any(|p| squashed.contains(p))
        || (squashed.contains("allow(") && has_unsafe_code_in_lint_list(&squashed))
}

/// `allow(a,unsafe_code)`: `unsafe_code` en una lista que no empieza por él.
fn has_unsafe_code_in_lint_list(squashed: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = squashed[from..].find("allow(") {
        let start = from + pos + "allow(".len();
        let end = squashed[start..]
            .find(')')
            .map_or(squashed.len(), |k| start + k);
        if squashed[start..end].split(',').any(|l| l == "unsafe_code") {
            return true;
        }
        from = start;
    }
    false
}

#[test]
fn unsafe_lives_only_in_fd_inherit() {
    let root = crate_dir();
    let files = rust_files();
    assert!(!files.is_empty(), "no se encontró ningún .rs");
    let mut offenders = vec![];
    for f in &files {
        let rel = f.strip_prefix(&root).unwrap_or(f);
        let is_allowed = rel == Path::new(ALLOWED);
        // Esta propia prueba nombra las palabras en cadenas: el escáner las ignora.
        let code = code_only(&fs::read_to_string(f).expect("read"));
        if !is_allowed && (has_word(&code, "unsafe") || allows_unsafe_code(&code)) {
            offenders.push(rel.display().to_string());
        }
    }
    assert!(
        offenders.is_empty(),
        "`unsafe` o allow(unsafe_code) fuera de {ALLOWED}: {offenders:?}"
    );
}

#[test]
fn fd_inherit_exists_with_the_file_level_allow_and_safety_comments() {
    let path = crate_dir().join(ALLOWED);
    let text = fs::read_to_string(&path).expect("falta src/fd_inherit.rs");
    let code = code_only(&text);
    let head: String = code
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(1)
        .collect();
    assert_eq!(
        head, "#![allow(unsafe_code)]",
        "falta el allow a nivel de archivo"
    );
    // Cada `unsafe` tiene un `// SAFETY:` en las líneas de comentario justo encima.
    let lines: Vec<&str> = text.lines().collect();
    let code_lines: Vec<&str> = code.lines().collect();
    for (n, l) in code_lines.iter().enumerate() {
        if has_word(l, "unsafe") {
            let mut k = n;
            let mut found = false;
            while k > 0 {
                k -= 1;
                let prev = lines[k].trim();
                if prev.starts_with("//") {
                    found |= prev.starts_with("// SAFETY:");
                } else {
                    break;
                }
            }
            assert!(found, "línea {}: `unsafe` sin `// SAFETY:`", n + 1);
        }
    }
}

#[test]
fn scanner_ignores_comments_strings_and_chars_but_sees_real_code() {
    let ok = r##"
        // unsafe in a comment
        /* nested /* unsafe */ allow(unsafe_code) */
        let a = "unsafe";
        let b = r#"allow(unsafe_code) "unsafe""#;
        let c = b"unsafe";
        let d = '\'';
        let e: &'static str = "x";
        let f = br"unsafe";
        let unsafe_thing = 1;
    "##;
    let code = code_only(ok);
    assert!(!has_word(&code, "unsafe"), "{code}");
    assert!(!allows_unsafe_code(&code), "{code}");
    assert!(has_word(&code_only("unsafe { f() }"), "unsafe"));
    assert!(has_word(&code_only("pub unsafe fn f() {}"), "unsafe"));
    assert!(allows_unsafe_code(&code_only("#![allow(unsafe_code)]")));
    assert!(allows_unsafe_code(&code_only(
        "#[ allow ( dead_code, unsafe_code ) ]"
    )));
    assert!(allows_unsafe_code(&code_only(
        "#![cfg_attr(not(test), allow(unsafe_code))]"
    )));
    // Código real tras una vida o un carácter: se sigue viendo.
    assert!(has_word(
        &code_only("fn f<'a>(x: &'a u8) { unsafe { } }"),
        "unsafe"
    ));
    assert!(has_word(&code_only("let c = 'x'; unsafe { }"), "unsafe"));
}

// ---- deriva de lints

/// Pares `sección.clave = valor` de las tablas `[<prefix>.<algo>]` de un Cargo.toml
/// (`workspace.lints` → `lints`), normalizados: `rust.unsafe_code = "forbid"`.
fn lints(toml: &str, prefix: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut section: Option<String> = None;
    for raw in toml.lines() {
        let line = raw.trim();
        if let Some(h) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = h
                .strip_prefix(prefix)
                .and_then(|r| r.strip_prefix('.'))
                .map(str::to_string);
        } else if let (Some(sec), Some((k, v))) = (&section, line.split_once('=')) {
            if !line.starts_with('#') {
                out.push((format!("{sec}.{}", k.trim()), v.trim().to_string()));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn lints_match_the_workspace_except_unsafe_code_deny() {
    let ws_toml = fs::read_to_string(crate_dir().join("../../Cargo.toml")).expect("workspace");
    let app_toml = fs::read_to_string(crate_dir().join("Cargo.toml")).expect("app");
    assert!(
        !app_toml.lines().any(|l| l.trim() == "workspace = true"),
        "ceibo-app copia los lints, no usa `workspace = true`"
    );
    let ws = lints(&ws_toml, "workspace.lints");
    let app = lints(&app_toml, "lints");
    assert!(!ws.is_empty() && !app.is_empty());
    let mut expected = ws.clone();
    for (k, v) in &mut expected {
        if k == "rust.unsafe_code" {
            assert_eq!(v, "\"forbid\"", "el workspace cambió su política de unsafe");
            *v = "\"deny\"".into();
        }
    }
    assert_eq!(
        app, expected,
        "los lints de ceibo-app se desviaron de los del workspace"
    );
}
