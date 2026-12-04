//! How a headless request fails, for a person or an agent: the exit code (one table, `EXIT_CODES`), the class of the refusal and
//! the culprit it names (the stage, the index in its list, the operation or command and the field). The `.wasm` export `replay`
//! and the native example write the same line (`ReplayError::to_json`), so the page and the CLI say the same thing.

use crate::ops::{Op, OpError};
use serde_json::Value;

/// A refusal: the request was well formed, and something it names was refused (an operation, a command, an output, the text to
/// import). Also the code of a verdict whose log or command failed (`ok` false, `failed`).
pub const EXIT_REFUSED: i32 = 1;
/// The request could not be read at all (stdin). Existing code, kept.
pub const EXIT_UNREADABLE: i32 = 2;
/// The output `pathway-check` found an error. Existing code, kept.
pub const EXIT_CHECK: i32 = 3;
/// An invalid request: not JSON, a field or an operation it does not take, a value of the wrong shape, an unknown command or output.
pub const EXIT_INVALID: i32 = 4;
/// Every operation ran, a postcondition (`expect`) is false: the verdict is on stdout.
pub const EXIT_EXPECT: i32 = 5;

/// The exit codes of the CLI route (`examples/replay.rs`): code, name, meaning. 0 is success. The table of `docs/built/exit-codes.md`.
pub const EXIT_CODES: [(i32, &str, &str); 6] = [
    (0, "ok", "the request ran; the output is on stdout"),
    (
        EXIT_REFUSED,
        "refused",
        "a well formed request was refused (an operation, a command, an output, the text to import), or its log failed in a verdict",
    ),
    (
        EXIT_UNREADABLE,
        "unreadable",
        "the request could not be read from stdin",
    ),
    (EXIT_CHECK, "check", "pathway-check found an error (the report is on stdout)"),
    (
        EXIT_INVALID,
        "invalid_request",
        "not JSON, an unknown or ill-typed field, operation or command, a bad output name",
    ),
    (
        EXIT_EXPECT,
        "expect_failed",
        "every operation ran and an expect check is false (the verdict is on stdout)",
    ),
];

/// The keys that say the request itself is wrong (exit 4); any other key is a refusal of something a good request names (exit 1).
const INVALID: [&str; 11] = [
    "error.draw2.request",
    "error.draw2.requestField",
    "error.draw2.opField",
    "error.draw2.command",
    "error.draw2.diffAlone",
    "error.draw2.feedbackAlone",
    "error.draw2.valuesAlone",
    "error.draw2.keys",
    "error.draw2.props",
    "error.draw2.feedback",
    "error.draw2.expect",
];

/// Whether a refusal key is an invalid request.
pub fn is_invalid(key: &str) -> bool {
    INVALID.contains(&key)
}

/// Where a refusal came from: every part is left out when it is not known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Culprit {
    /// The list of the request: `log`, `propose`, `commands`, `events`, `keys`.
    pub stage: Option<&'static str>,
    /// The 0-based place in that list.
    pub index: Option<usize>,
    /// The name of the operation (`op`).
    pub op: Option<String>,
    /// The name of the command.
    pub command: Option<String>,
    /// The field of the request or of the operation.
    pub field: Option<String>,
    /// For `error.draw2.importSize`: the atoms counted when the limit was crossed and the limit (`io::size_refusal`).
    pub size: Option<(usize, usize)>,
}

/// A refusal of a request: the keyed error of the operation (`key`, `id`) and who is to blame. It reads as an `OpError` (`.key`,
/// `.id`), so the code that only needs those is unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayError {
    pub err: OpError,
    pub culprit: Box<Culprit>,
    /// The request itself is wrong (exit 4): read before anything ran, or a key of `INVALID`.
    pub invalid: bool,
}

impl std::ops::Deref for ReplayError {
    type Target = OpError;
    fn deref(&self) -> &OpError {
        &self.err
    }
}

impl From<OpError> for ReplayError {
    fn from(err: OpError) -> Self {
        ReplayError {
            invalid: is_invalid(err.key),
            err,
            culprit: Box::default(),
        }
    }
}

impl ReplayError {
    pub(crate) fn key(key: &'static str) -> Self {
        let mut refusal: ReplayError = OpError { key, id: 0 }.into();
        if key == crate::io::IMPORT_SIZE {
            refusal.culprit.size = Some(crate::io::size_refusal());
        }
        refusal
    }

    /// The error of the operation or command number `index` of the list `stage`.
    pub(crate) fn at(err: OpError, stage: &'static str, index: usize, name: &str) -> Self {
        let mut culprit = Culprit {
            stage: Some(stage),
            index: Some(index),
            ..Culprit::default()
        };
        if stage == "commands" {
            culprit.command = Some(name.to_string());
        } else {
            culprit.op = Some(name.to_string());
        }
        ReplayError {
            invalid: is_invalid(err.key),
            err,
            culprit: Box::new(culprit),
        }
    }

    /// The exit code of a CLI: 4 for an invalid request, 1 for any other refusal.
    pub fn exit_code(&self) -> i32 {
        if self.invalid {
            EXIT_INVALID
        } else {
            EXIT_REFUSED
        }
    }

    /// `{"error_key", "params": {"id", "stage"?, "index"?, "op"?, "command"?, "field"?, "max"?, "atoms"?}, "class", "exit"}` on one line, the culprit
    /// parts in that order and only the ones known (`max` and `atoms` of `error.draw2.importSize` come last); `class` is `invalid_request` or `refused`.
    pub fn to_json(&self) -> String {
        let mut params = format!("\"id\":{}", self.err.id);
        let c = &self.culprit;
        let text = |v: &str| Value::from(v).to_string();
        if let Some(s) = c.stage {
            params += &format!(",\"stage\":{}", text(s));
        }
        if let Some(i) = c.index {
            params += &format!(",\"index\":{i}");
        }
        if let Some(o) = &c.op {
            params += &format!(",\"op\":{}", text(o));
        }
        if let Some(o) = &c.command {
            params += &format!(",\"command\":{}", text(o));
        }
        if let Some(f) = &c.field {
            params += &format!(",\"field\":{}", text(f));
        }
        if let Some((atoms, max)) = c.size {
            params += &format!(",\"max\":{max},\"atoms\":{atoms}");
        }
        let code = self.exit_code();
        let class = if code == EXIT_INVALID {
            "invalid_request"
        } else {
            "refused"
        };
        format!(
            "{{\"error_key\":{},\"params\":{{{params}}},\"class\":\"{class}\",\"exit\":{code}}}",
            text(self.err.key)
        )
    }
}

/// Who is to blame for a request that `Request::read` refused with `key`: looks at the request again, in the order it is read (the
/// log, then the fields, then the proposal and the commands).
pub(crate) fn diagnose(request: &str, key: &'static str, fields: &[&str]) -> ReplayError {
    let mut culprit = Culprit::default();
    let Ok(v) = serde_json::from_str::<Value>(request) else {
        return ReplayError {
            err: OpError { key, id: 0 },
            culprit: Box::new(Culprit {
                stage: Some("json"),
                ..Culprit::default()
            }),
            invalid: true,
        };
    };
    let list = |name: &str| v.get(name).and_then(Value::as_array);
    // an operation that does not read, in the list `stage`
    let bad_op = |stage: &'static str, name: &str| {
        let items = list(name)?;
        let (i, item) = items
            .iter()
            .enumerate()
            .find(|(_, item)| Op::parse(item).is_err())?;
        Some(Culprit {
            stage: Some(stage),
            index: Some(i),
            op: Some(
                item.get("op")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            ),
            command: None,
            field: Op::culprit_field(item),
            size: None,
        })
    };
    if let Some(c) = bad_op("log", "log") {
        culprit = c;
    } else if let Some(k) = v
        .as_object()
        .and_then(|o| o.keys().find(|k| !fields.contains(&k.as_str())))
    {
        culprit.field = Some(k.clone());
    } else if let Some(c) = bad_op("propose", "propose") {
        culprit = c;
    } else if let Some(items) = list("commands")
        && let Some(c) = bad_command(items)
    {
        culprit = c;
    }
    // the singular `command` with its `args`
    if culprit == Culprit::default()
        && let Some(name) = v.get("command").and_then(Value::as_str)
        && v.get("commands").is_none()
    {
        let args = v
            .get("args")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        if crate::commands::check(name, &args).is_err() {
            culprit = Culprit {
                stage: Some("commands"),
                index: Some(0),
                command: Some(name.to_string()),
                ..Culprit::default()
            };
        }
    }
    if culprit == Culprit::default()
        && let Some(f) = v.as_object().and_then(|o| {
            o.iter()
                .find(|(k, x)| !field_fits(k, x))
                .map(|(k, _)| k.clone())
        })
    {
        culprit.field = Some(f);
    }
    ReplayError {
        err: OpError { key, id: 0 },
        culprit: Box::new(culprit),
        invalid: true,
    }
}

/// The first item of the `commands` list that `Request::read` refuses: a bare name, or `{"command", "args"}` and nothing else.
fn bad_command(items: &[Value]) -> Option<Culprit> {
    for (i, c) in items.iter().enumerate() {
        let (name, args, extra) = match c.as_object() {
            Some(o) => (
                o.get("command"),
                o.get("args"),
                o.keys().find(|k| *k != "command" && *k != "args"),
            ),
            None => (Some(c), None, None),
        };
        let shown = name.and_then(Value::as_str).unwrap_or("").to_string();
        let args = args.cloned().unwrap_or_else(|| serde_json::json!({}));
        let refused = match name.and_then(Value::as_str) {
            Some(n) => crate::commands::check(n, &args).is_err(),
            None => true,
        };
        if refused || extra.is_some() {
            return Some(Culprit {
                stage: Some("commands"),
                index: Some(i),
                command: Some(shown),
                field: extra.cloned(),
                ..Culprit::default()
            });
        }
    }
    None
}

/// Whether the value of a top-level request field has the JSON type the request reads it as.
fn field_fits(key: &str, v: &Value) -> bool {
    if v.is_null() {
        return true;
    }
    match key {
        "open" | "import" | "import_base64" | "paste" | "out" | "command" => v.is_string(),
        "report" | "dry_run" => v.is_boolean(),
        "id" => v.is_string() || v.is_i64() || v.is_u64(),
        "style" => v.is_string() || v.is_object(),
        "log" | "commands" | "set" | "events" | "keys" | "accept" | "propose" | "expect"
        | "canvas" => v.is_array(),
        // the steps are read too, so a bad step names the field
        "view" => crate::replay::view_valid(v),
        "values" | "props" => v.is_boolean() || v.is_object(),
        "diff" | "feedback" | "args" => true,
        _ => true,
    }
}
