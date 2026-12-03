//! Partes puras de un futuro backend de captura en Wayland vía xdg-desktop-portal ScreenCast y
//! PipeWire (diseño: `docs/wayland-capture-design.md`). NO está conectado a la grabación:
//! no hay cliente D-Bus, ni paso de fd, ni procesos. Solo datos, validación y argumentos.
//!
//! Representación neutral de los valores D-Bus (`Value`) para no depender de zbus aquí:
//! - `Bool` = `b`, `U32` = `u`, `I32` = `i`, `Str` = `s`, `ObjectPath` = `o`;
//! - `Array` = `a…` (homogéneo), `Struct` = `(…)`, `Dict` = `a{sv}` (cada valor va en `v`).
//!
//! El cliente D-Bus (en `ceibo-app`, a decidir) traduce `Value` a/desde sus tipos.

use serde_json::{json, Value as Json};

/// Valor D-Bus neutral (ver el comentario del módulo para la correspondencia de firmas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    U32(u32),
    I32(i32),
    Str(String),
    ObjectPath(String),
    Array(Vec<Value>),
    Struct(Vec<Value>),
    Dict(Vec<(String, Value)>),
}

impl Value {
    /// Busca una clave en un `Dict`; `None` si no es un `Dict` o no está.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

/// Errores de las partes puras del portal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortalError {
    InvalidSender(String),
    InvalidToken(String),
    InvalidRestoreToken,
    MalformedResponse(&'static str),
    InvalidSize,
    InvalidStateFile(&'static str),
}

// ---------------------------------------------------------------- tokens y rutas de Request

/// Largo máximo aceptado para un handle token (los elementos de ruta D-Bus no tienen límite
/// formal, pero una ruta corta evita sorpresas).
pub const MAX_HANDLE_TOKEN_LEN: usize = 64;

/// Un handle token es un elemento de ruta de objeto D-Bus: `[A-Za-z0-9_]+`, no vacío.
pub fn validate_handle_token(token: &str) -> Result<(), PortalError> {
    let ok = !token.is_empty()
        && token.len() <= MAX_HANDLE_TOKEN_LEN
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if ok {
        Ok(())
    } else {
        Err(PortalError::InvalidToken(token.to_string()))
    }
}

/// Genera `<prefix>_<counter>` (p. ej. `ceibo_3`), validado. El llamador lleva el contador
/// para que cada `Request` y la sesión tengan un token único en el proceso.
pub fn handle_token(prefix: &str, counter: u64) -> Result<String, PortalError> {
    let token = format!("{prefix}_{counter}");
    validate_handle_token(&token)?;
    Ok(token)
}

/// Ruta del objeto `org.freedesktop.portal.Request` que el portal creará para una llamada:
/// `/org/freedesktop/portal/desktop/request/<sender sin ':' y con '.'→'_'>/<token>`.
/// Hay que suscribirse a su señal `Response` ANTES de llamar al método.
pub fn request_path(sender: &str, token: &str) -> Result<String, PortalError> {
    validate_handle_token(token)?;
    Ok(format!(
        "/org/freedesktop/portal/desktop/request/{}/{token}",
        sender_element(sender)?
    ))
}

/// Ruta de la sesión (`org.freedesktop.portal.Session`) para un `session_handle_token`.
pub fn session_path(sender: &str, token: &str) -> Result<String, PortalError> {
    validate_handle_token(token)?;
    Ok(format!(
        "/org/freedesktop/portal/desktop/session/{}/{token}",
        sender_element(sender)?
    ))
}

fn sender_element(sender: &str) -> Result<String, PortalError> {
    let bad = || PortalError::InvalidSender(sender.to_string());
    let rest = sender.strip_prefix(':').ok_or_else(bad)?;
    let valid = !rest.is_empty()
        && rest.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        });
    if !valid || !rest.contains('.') {
        return Err(bad());
    }
    Ok(rest.replace(['.', '-'], "_"))
}

// ---------------------------------------------------------------- opciones (a{sv})

/// `CreateSession(a{sv} options)`: `handle_token` (s) y `session_handle_token` (s).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSessionOptions {
    pub handle_token: String,
    pub session_handle_token: String,
}

impl CreateSessionOptions {
    pub fn new(handle_token: &str, session_handle_token: &str) -> Result<Self, PortalError> {
        validate_handle_token(handle_token)?;
        validate_handle_token(session_handle_token)?;
        Ok(Self {
            handle_token: handle_token.into(),
            session_handle_token: session_handle_token.into(),
        })
    }

    pub fn to_entries(&self) -> Vec<(String, Value)> {
        vec![
            ("handle_token".into(), Value::Str(self.handle_token.clone())),
            (
                "session_handle_token".into(),
                Value::Str(self.session_handle_token.clone()),
            ),
        ]
    }
}

/// Bits de `types` (u): MONITOR=1, WINDOW=2, VIRTUAL=4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceTypes {
    pub monitor: bool,
    pub window: bool,
    pub virtual_: bool,
}

impl SourceTypes {
    pub fn bits(self) -> u32 {
        u32::from(self.monitor) | (u32::from(self.window) << 1) | (u32::from(self.virtual_) << 2)
    }
}

/// `cursor_mode` (u): Hidden=1, Embedded=2, Metadata=4. Ceibo quiere `Embedded`
/// (el cursor dibujado en los cuadros, como `x11grab` con `-draw_mouse 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMode {
    Hidden = 1,
    Embedded = 2,
    Metadata = 4,
}

/// `persist_mode` (u, ScreenCast v4+): 0 no persistir, 1 mientras corra la app,
/// 2 hasta que se revoque (lo que permite iniciar con un clic tras la primera elección).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistMode {
    DoNot = 0,
    Transient = 1,
    Persistent = 2,
}

/// `SelectSources(o session_handle, a{sv} options)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectSourcesOptions {
    pub handle_token: String,
    pub types: SourceTypes,
    pub multiple: bool,
    pub cursor_mode: CursorMode,
    pub persist_mode: PersistMode,
    pub restore_token: Option<String>,
}

impl SelectSourcesOptions {
    /// Lo que Ceibo pediría: un monitor o una ventana, uno solo, cursor embebido, persistente.
    pub fn ceibo_default(
        handle_token: &str,
        restore_token: Option<&str>,
    ) -> Result<Self, PortalError> {
        validate_handle_token(handle_token)?;
        if let Some(t) = restore_token {
            validate_restore_token(t)?;
        }
        Ok(Self {
            handle_token: handle_token.into(),
            types: SourceTypes {
                monitor: true,
                window: true,
                virtual_: false,
            },
            multiple: false,
            cursor_mode: CursorMode::Embedded,
            persist_mode: PersistMode::Persistent,
            restore_token: restore_token.map(Into::into),
        })
    }

    /// `handle_token` (s), `types` (u), `multiple` (b), `cursor_mode` (u),
    /// `persist_mode` (u), `restore_token` (s, solo si hay uno guardado).
    pub fn to_entries(&self) -> Vec<(String, Value)> {
        let mut e = vec![
            ("handle_token".into(), Value::Str(self.handle_token.clone())),
            ("types".into(), Value::U32(self.types.bits())),
            ("multiple".into(), Value::Bool(self.multiple)),
            ("cursor_mode".into(), Value::U32(self.cursor_mode as u32)),
            ("persist_mode".into(), Value::U32(self.persist_mode as u32)),
        ];
        if let Some(t) = &self.restore_token {
            e.push(("restore_token".into(), Value::Str(t.clone())));
        }
        e
    }
}

/// `Start(o session_handle, s parent_window, a{sv} options)`: solo `handle_token` (s).
/// `parent_window` va vacío (sin ventana padre; Ceibo es un ícono de bandeja).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartOptions {
    pub handle_token: String,
}

impl StartOptions {
    pub fn new(handle_token: &str) -> Result<Self, PortalError> {
        validate_handle_token(handle_token)?;
        Ok(Self {
            handle_token: handle_token.into(),
        })
    }

    pub fn to_entries(&self) -> Vec<(String, Value)> {
        vec![("handle_token".into(), Value::Str(self.handle_token.clone()))]
    }
}

// ---------------------------------------------------------------- respuesta de Start

/// Código de la señal `Response(u response, a{sv} results)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseCode {
    Success,
    Cancelled,
    /// 2 = otro error; cualquier código desconocido también cae aquí.
    Other(u32),
}

impl ResponseCode {
    pub fn from_u32(code: u32) -> Self {
        match code {
            0 => Self::Success,
            1 => Self::Cancelled,
            n => Self::Other(n),
        }
    }
}

/// `source_type` (u) de un stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSource {
    Monitor,
    Window,
    Virtual,
    Unknown(u32),
}

/// Un elemento de `streams` (`a(ua{sv})`): nodo PipeWire y propiedades opcionales.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stream {
    pub node_id: u32,
    pub position: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
    pub source_type: Option<StreamSource>,
}

/// Resultado de interpretar la respuesta de `Start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartOutcome {
    Started {
        streams: Vec<Stream>,
        restore_token: Option<String>,
    },
    Cancelled,
    Failed(u32),
}

/// Interpreta `Response(code, results)` de `Start`. `results` debe ser un `Dict` con
/// `streams` no vacío si el código es 0; un `restore_token` inválido se ignora (se pedirá
/// elegir de nuevo la próxima vez) en lugar de fallar la grabación.
pub fn parse_start_response(code: u32, results: &Value) -> Result<StartOutcome, PortalError> {
    match ResponseCode::from_u32(code) {
        ResponseCode::Cancelled => return Ok(StartOutcome::Cancelled),
        ResponseCode::Other(n) => return Ok(StartOutcome::Failed(n)),
        ResponseCode::Success => {}
    }
    if !matches!(results, Value::Dict(_)) {
        return Err(PortalError::MalformedResponse("results is not a{sv}"));
    }
    let Some(Value::Array(items)) = results.get("streams") else {
        return Err(PortalError::MalformedResponse("missing streams"));
    };
    if items.is_empty() {
        return Err(PortalError::MalformedResponse("empty streams"));
    }
    let streams = items
        .iter()
        .map(parse_stream)
        .collect::<Result<Vec<_>, _>>()?;
    let restore_token = match results.get("restore_token") {
        Some(Value::Str(t)) if validate_restore_token(t).is_ok() => Some(t.clone()),
        _ => None,
    };
    Ok(StartOutcome::Started {
        streams,
        restore_token,
    })
}

fn parse_stream(v: &Value) -> Result<Stream, PortalError> {
    let Value::Struct(fields) = v else {
        return Err(PortalError::MalformedResponse("stream is not (ua{sv})"));
    };
    let [Value::U32(node_id), props @ Value::Dict(_)] = fields.as_slice() else {
        return Err(PortalError::MalformedResponse("stream is not (ua{sv})"));
    };
    let pair = |key: &'static str| -> Result<Option<(i32, i32)>, PortalError> {
        match props.get(key) {
            None => Ok(None),
            Some(Value::Struct(p)) => match p.as_slice() {
                [Value::I32(a), Value::I32(b)] => Ok(Some((*a, *b))),
                _ => Err(PortalError::MalformedResponse("bad (ii) property")),
            },
            Some(_) => Err(PortalError::MalformedResponse("bad (ii) property")),
        }
    };
    let position = pair("position")?;
    let size = pair("size")?;
    if size.is_some_and(|(w, h)| w <= 0 || h <= 0) {
        return Err(PortalError::MalformedResponse("non-positive size"));
    }
    let source_type = match props.get("source_type") {
        None => None,
        Some(Value::U32(1)) => Some(StreamSource::Monitor),
        Some(Value::U32(2)) => Some(StreamSource::Window),
        Some(Value::U32(4)) => Some(StreamSource::Virtual),
        Some(Value::U32(n)) => Some(StreamSource::Unknown(*n)),
        Some(_) => return Err(PortalError::MalformedResponse("bad source_type")),
    };
    Ok(Stream {
        node_id: *node_id,
        position,
        size,
        source_type,
    })
}

// ---------------------------------------------------------------- argumentos de procesos

/// Argumentos de `gst-launch-1.0` que leen el nodo PipeWire por el fd heredado
/// (de `OpenPipeWireRemote`) y escriben BGRx crudo en stdout, a `fps` cuadros por segundo.
pub fn gst_pipeline_args(pipewire_fd: i32, node_id: u32, fps: u32) -> Vec<String> {
    [
        "-q".to_string(),
        "pipewiresrc".into(),
        format!("fd={pipewire_fd}"),
        format!("path={node_id}"),
        "do-timestamp=true".into(),
        "!".into(),
        "videoconvert".into(),
        "!".into(),
        "videorate".into(),
        "!".into(),
        format!("video/x-raw,format=BGRx,framerate={fps}/1"),
        "!".into(),
        "fdsink".into(),
        "fd=1".into(),
    ]
    .to_vec()
}

/// Entrada de ffmpeg para ese stdout (reemplaza a `-f x11grab … -i <display>` de `record.rs`;
/// el audio sigue con `-f pulse`). Ancho y alto vienen del `size` del stream.
pub fn ffmpeg_rawvideo_input_args(
    width: i32,
    height: i32,
    fps: u32,
) -> Result<Vec<String>, PortalError> {
    if width <= 0 || height <= 0 || fps == 0 {
        return Err(PortalError::InvalidSize);
    }
    Ok([
        "-f",
        "rawvideo",
        "-pixel_format",
        "bgr0",
        "-video_size",
        &format!("{width}x{height}"),
        "-framerate",
        &fps.to_string(),
        "-i",
        "-",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect())
}

// ---------------------------------------------------------------- restore_token en disco

/// Nombre del archivo (en el directorio de configuración de Ceibo).
pub const RESTORE_TOKEN_FILE: &str = "wayland-portal.json";
/// Versión del formato del archivo.
pub const RESTORE_TOKEN_FILE_VERSION: u64 = 1;
const MAX_RESTORE_TOKEN_LEN: usize = 256;

/// El token es opaco (hoy un UUID): ASCII visible, sin espacios, 1..=256 bytes.
pub fn validate_restore_token(token: &str) -> Result<(), PortalError> {
    let ok = !token.is_empty()
        && token.len() <= MAX_RESTORE_TOKEN_LEN
        && token.bytes().all(|b| b.is_ascii_graphic());
    if ok {
        Ok(())
    } else {
        Err(PortalError::InvalidRestoreToken)
    }
}

/// `{"version":1,"restore_token":"…"}`.
pub fn serialize_restore_token(token: &str) -> Result<String, PortalError> {
    validate_restore_token(token)?;
    Ok(json!({ "version": RESTORE_TOKEN_FILE_VERSION, "restore_token": token }).to_string())
}

/// Lee el archivo; cualquier contenido inválido es un error (el llamador lo trata como
/// «sin token» y el portal vuelve a mostrar el selector). Nunca entra en pánico.
pub fn parse_restore_token(text: &str) -> Result<String, PortalError> {
    let v: Json =
        serde_json::from_str(text).map_err(|_| PortalError::InvalidStateFile("not json"))?;
    let obj = v
        .as_object()
        .ok_or(PortalError::InvalidStateFile("not an object"))?;
    if obj.get("version").and_then(Json::as_u64) != Some(RESTORE_TOKEN_FILE_VERSION) {
        return Err(PortalError::InvalidStateFile("unsupported version"));
    }
    let token = obj
        .get("restore_token")
        .and_then(Json::as_str)
        .ok_or(PortalError::InvalidStateFile("missing restore_token"))?;
    validate_restore_token(token)?;
    Ok(token.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> Value {
        Value::Str(x.into())
    }
    fn dict(e: Vec<(&str, Value)>) -> Value {
        Value::Dict(e.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn pair(a: i32, b: i32) -> Value {
        Value::Struct(vec![Value::I32(a), Value::I32(b)])
    }
    fn stream(node: u32, props: Value) -> Value {
        Value::Struct(vec![Value::U32(node), props])
    }

    #[test]
    fn request_path_from_sender_and_token() {
        assert_eq!(
            request_path(":1.42", "ceibo_1").expect("ok"),
            "/org/freedesktop/portal/desktop/request/1_42/ceibo_1"
        );
        assert_eq!(
            session_path(":1.7", "ceibo_s").expect("ok"),
            "/org/freedesktop/portal/desktop/session/1_7/ceibo_s"
        );
    }

    #[test]
    fn request_path_rejects_bad_sender_or_token() {
        for bad in [
            "",
            ":",
            "1.42",
            "org.freedesktop.portal",
            ":1..2",
            ":1.4 2",
            ":142",
        ] {
            assert_eq!(
                request_path(bad, "t"),
                Err(PortalError::InvalidSender(bad.into())),
                "{bad:?}"
            );
        }
        assert!(matches!(
            request_path(":1.2", "a/b"),
            Err(PortalError::InvalidToken(_))
        ));
    }

    #[test]
    fn handle_token_rules() {
        assert_eq!(handle_token("ceibo", 3).expect("ok"), "ceibo_3");
        for bad in ["", "a-b", "a.b", "a b", "ñ", "a/b"] {
            assert!(validate_handle_token(bad).is_err(), "{bad:?}");
        }
        assert!(validate_handle_token(&"a".repeat(MAX_HANDLE_TOKEN_LEN)).is_ok());
        assert!(validate_handle_token(&"a".repeat(MAX_HANDLE_TOKEN_LEN + 1)).is_err());
        assert!(handle_token("bad-prefix", 1).is_err());
    }

    #[test]
    fn create_session_and_start_entries() {
        let c = CreateSessionOptions::new("ceibo_1", "ceibo_s").expect("ok");
        assert_eq!(
            c.to_entries(),
            vec![
                ("handle_token".into(), s("ceibo_1")),
                ("session_handle_token".into(), s("ceibo_s"))
            ]
        );
        assert!(CreateSessionOptions::new("ok", "no.pe").is_err());
        assert_eq!(
            StartOptions::new("ceibo_3").expect("ok").to_entries(),
            vec![("handle_token".into(), s("ceibo_3"))]
        );
        assert!(StartOptions::new("").is_err());
    }

    #[test]
    fn select_sources_entries_without_and_with_token() {
        let o = SelectSourcesOptions::ceibo_default("ceibo_2", None).expect("ok");
        assert_eq!(
            o.to_entries(),
            vec![
                ("handle_token".into(), s("ceibo_2")),
                ("types".into(), Value::U32(3)),
                ("multiple".into(), Value::Bool(false)),
                ("cursor_mode".into(), Value::U32(2)),
                ("persist_mode".into(), Value::U32(2)),
            ]
        );
        let o = SelectSourcesOptions::ceibo_default("ceibo_2", Some("abc-123")).expect("ok");
        assert_eq!(
            o.to_entries().last().expect("ok"),
            &("restore_token".into(), s("abc-123"))
        );
        assert_eq!(
            SelectSourcesOptions::ceibo_default("ceibo_2", Some("has space")),
            Err(PortalError::InvalidRestoreToken)
        );
        let all = SourceTypes {
            monitor: true,
            window: true,
            virtual_: true,
        };
        assert_eq!(all.bits(), 7);
        assert_eq!(CursorMode::Hidden as u32, 1);
        assert_eq!(CursorMode::Metadata as u32, 4);
        assert_eq!(PersistMode::DoNot as u32, 0);
        assert_eq!(PersistMode::Transient as u32, 1);
    }

    #[test]
    fn start_response_success() {
        let r = dict(vec![
            (
                "streams",
                Value::Array(vec![stream(
                    57,
                    dict(vec![
                        ("position", pair(0, 0)),
                        ("size", pair(1920, 1080)),
                        ("source_type", Value::U32(1)),
                        ("id", s("ignored")),
                    ]),
                )]),
            ),
            ("restore_token", s("1f2e-uuid")),
        ]);
        assert_eq!(
            parse_start_response(0, &r).expect("ok"),
            StartOutcome::Started {
                streams: vec![Stream {
                    node_id: 57,
                    position: Some((0, 0)),
                    size: Some((1920, 1080)),
                    source_type: Some(StreamSource::Monitor),
                }],
                restore_token: Some("1f2e-uuid".into()),
            }
        );
    }

    #[test]
    fn start_response_minimal_and_source_types() {
        let r = dict(vec![(
            "streams",
            Value::Array(vec![
                stream(1, dict(vec![])),
                stream(2, dict(vec![("source_type", Value::U32(2))])),
                stream(3, dict(vec![("source_type", Value::U32(4))])),
                stream(4, dict(vec![("source_type", Value::U32(9))])),
            ]),
        )]);
        let StartOutcome::Started {
            streams,
            restore_token,
        } = parse_start_response(0, &r).expect("ok")
        else {
            panic!("expected Started");
        };
        assert_eq!(restore_token, None);
        assert_eq!(
            streams[0],
            Stream {
                node_id: 1,
                position: None,
                size: None,
                source_type: None
            }
        );
        assert_eq!(streams[1].source_type, Some(StreamSource::Window));
        assert_eq!(streams[2].source_type, Some(StreamSource::Virtual));
        assert_eq!(streams[3].source_type, Some(StreamSource::Unknown(9)));
    }

    #[test]
    fn start_response_codes() {
        let junk = Value::Bool(true);
        assert_eq!(
            parse_start_response(1, &junk).expect("ok"),
            StartOutcome::Cancelled
        );
        assert_eq!(
            parse_start_response(2, &junk).expect("ok"),
            StartOutcome::Failed(2)
        );
        assert_eq!(
            parse_start_response(77, &junk).expect("ok"),
            StartOutcome::Failed(77)
        );
        assert_eq!(ResponseCode::from_u32(0), ResponseCode::Success);
    }

    #[test]
    fn start_response_invalid_restore_token_is_dropped() {
        let r = dict(vec![
            ("streams", Value::Array(vec![stream(5, dict(vec![]))])),
            ("restore_token", s("bad token\n")),
        ]);
        assert!(matches!(
            parse_start_response(0, &r).expect("ok"),
            StartOutcome::Started {
                restore_token: None,
                ..
            }
        ));
        let r = dict(vec![
            ("streams", Value::Array(vec![stream(5, dict(vec![]))])),
            ("restore_token", Value::U32(3)),
        ]);
        assert!(matches!(
            parse_start_response(0, &r).expect("ok"),
            StartOutcome::Started {
                restore_token: None,
                ..
            }
        ));
    }

    #[test]
    fn start_response_malformed() {
        let cases = vec![
            Value::Bool(true),
            dict(vec![]),
            dict(vec![("streams", s("x"))]),
            dict(vec![("streams", Value::Array(vec![]))]),
            dict(vec![("streams", Value::Array(vec![Value::U32(1)]))]),
            dict(vec![(
                "streams",
                Value::Array(vec![Value::Struct(vec![Value::U32(1)])]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![Value::Struct(vec![s("1"), dict(vec![])])]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![Value::Struct(vec![Value::U32(1), Value::U32(2)])]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(1, dict(vec![("size", pair(0, 10))]))]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(1, dict(vec![("size", pair(-5, 10))]))]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(1, dict(vec![("size", Value::I32(3))]))]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(
                    1,
                    dict(vec![("position", Value::Struct(vec![Value::I32(1)]))]),
                )]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(1, dict(vec![("source_type", s("monitor"))]))]),
            )]),
            dict(vec![(
                "streams",
                Value::Array(vec![stream(1, dict(vec![])), Value::Bool(false)]),
            )]),
        ];
        for c in cases {
            assert!(
                matches!(
                    parse_start_response(0, &c),
                    Err(PortalError::MalformedResponse(_))
                ),
                "{c:?}"
            );
        }
    }

    #[test]
    fn gst_pipeline() {
        assert_eq!(
            gst_pipeline_args(7, 57, 30).join(" "),
            "-q pipewiresrc fd=7 path=57 do-timestamp=true ! videoconvert ! videorate ! \
             video/x-raw,format=BGRx,framerate=30/1 ! fdsink fd=1"
        );
    }

    #[test]
    fn ffmpeg_rawvideo_input() {
        assert_eq!(
            ffmpeg_rawvideo_input_args(1920, 1080, 30)
                .expect("ok")
                .join(" "),
            "-f rawvideo -pixel_format bgr0 -video_size 1920x1080 -framerate 30 -i -"
        );
        for (w, h, f) in [(0, 1080, 30), (1920, 0, 30), (-1, 10, 30), (10, 10, 0)] {
            assert_eq!(
                ffmpeg_rawvideo_input_args(w, h, f),
                Err(PortalError::InvalidSize)
            );
        }
    }

    #[test]
    fn restore_token_round_trip() {
        let text = serialize_restore_token("6c1e-4a2b").expect("ok");
        assert_eq!(text, r#"{"restore_token":"6c1e-4a2b","version":1}"#);
        assert_eq!(parse_restore_token(&text).expect("ok"), "6c1e-4a2b");
        assert_eq!(
            serialize_restore_token(""),
            Err(PortalError::InvalidRestoreToken)
        );
        assert_eq!(
            serialize_restore_token(&"x".repeat(257)),
            Err(PortalError::InvalidRestoreToken)
        );
    }

    #[test]
    fn restore_token_rejects_garbage() {
        for bad in [
            "",
            "garbage",
            "\u{0}\u{1}",
            "[]",
            "null",
            "\"tok\"",
            "{}",
            r#"{"version":1}"#,
            r#"{"restore_token":"t"}"#,
            r#"{"version":2,"restore_token":"t"}"#,
            r#"{"version":"1","restore_token":"t"}"#,
            r#"{"version":1,"restore_token":5}"#,
            r#"{"version":1,"restore_token":""}"#,
            r#"{"version":1,"restore_token":"a b"}"#,
            r#"{"version":1,"restore_token":"ñ"}"#,
            r#"{"version":1,"restore_token":"t""#,
        ] {
            assert!(parse_restore_token(bad).is_err(), "{bad:?}");
        }
    }
}
