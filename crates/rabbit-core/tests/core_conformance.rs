//! Conformance runner for the core-0 language profile.
//!
//! Reads `tests/conformance/core-0.json` (conformance format v1) and checks
//! every case against `rabbit_core::run`. Negative cases assert the documented
//! error phase and code; positive cases assert exact stdout lines.
//!
//! No serde dependency: the parser below is a minimal recursive-descent JSON
//! parser sufficient for the conformance format v1 shape, keeping the crate
//! dependency-free per the Genesis non-goals.

use rabbit_core::run;

#[derive(Debug, Clone)]
enum Json {
    Str(String),
    Num,
    Bool,
    Null,
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct JsonParser<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            s: s.as_bytes(),
            i: 0,
        }
    }

    fn parse(mut self) -> Result<Json, String> {
        let v = self.value()?;
        self.skip_ws();
        if self.i < self.s.len() {
            return Err(format!("trailing data at byte {}", self.i));
        }
        Ok(v)
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip_ws();
        if self.i >= self.s.len() {
            return Err("unexpected end of input".into());
        }
        match self.s[self.i] {
            b'{' => self.object(),
            b'[' => self.array(),
            b'"' => self.string().map(Json::Str),
            b't' => self.literal("true", Json::Bool),
            b'f' => self.literal("false", Json::Bool),
            b'n' => self.literal("null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            _ => Err(format!(
                "unexpected byte {:?} at {}",
                self.s[self.i] as char, self.i
            )),
        }
    }

    fn literal(&mut self, expected: &str, value: Json) -> Result<Json, String> {
        let bytes = expected.as_bytes();
        if self.s.get(self.i..self.i + bytes.len()) == Some(bytes) {
            self.i += bytes.len();
            Ok(value)
        } else {
            Err(format!("invalid literal at {}", self.i))
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.i += 1; // {
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(Json::Obj(entries));
        }
        loop {
            self.skip_ws();
            let key = self.string()?;
            self.skip_ws();
            if self.s.get(self.i..=self.i) != Some(b":") {
                return Err("expected ':' in object".into());
            }
            self.i += 1;
            let val = self.value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.s.get(self.i..=self.i) {
                Some(b",") => {
                    self.i += 1;
                    continue;
                }
                Some(b"}") => {
                    self.i += 1;
                    break;
                }
                _ => return Err("expected ',' or '}' in object".into()),
            }
        }
        Ok(Json::Obj(entries))
    }

    fn array(&mut self) -> Result<Json, String> {
        self.i += 1; // [
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            let val = self.value()?;
            items.push(val);
            self.skip_ws();
            match self.s.get(self.i..=self.i) {
                Some(b",") => {
                    self.i += 1;
                    continue;
                }
                Some(b"]") => {
                    self.i += 1;
                    break;
                }
                _ => return Err("expected ',' or ']' in array".into()),
            }
        }
        Ok(Json::Arr(items))
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // opening quote
        let mut out = String::new();
        loop {
            if self.i >= self.s.len() {
                return Err("unterminated string".into());
            }
            let b = self.s[self.i];
            if b == b'"' {
                self.i += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.i += 1;
                let esc = self.s.get(self.i).ok_or("unterminated escape")?;
                out.push(match esc {
                    b'"' => '"',
                    b'\\' => '\\',
                    b'/' => '/',
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    b'b' => '\u{08}',
                    b'f' => '\u{0c}',
                    b'u' => return Err("\\u escapes not supported".into()),
                    _ => return Err(format!("invalid escape \\{}", *esc as char)),
                });
                self.i += 1;
                continue;
            }
            out.push(b as char);
            self.i += 1;
        }
    }

    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.s[self.i] == b'-' {
            self.i += 1;
        }
        while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
            self.i += 1;
        }
        if self.i < self.s.len() && self.s[self.i] == b'.' {
            self.i += 1;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        if self.i < self.s.len() && (self.s[self.i] == b'e' || self.s[self.i] == b'E') {
            self.i += 1;
            if self.i < self.s.len() && (self.s[self.i] == b'+' || self.s[self.i] == b'-') {
                self.i += 1;
            }
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).map_err(|e| e.to_string())?;
        text.parse::<f64>().map(|_| ()).map_err(|e| e.to_string())?;
        Ok(Json::Num)
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.i += 1;
            } else {
                break;
            }
        }
    }
}

fn load_suite(path: &str) -> Vec<Case> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| panic!("{path} must exist"));
    let json = JsonParser::new(&text)
        .parse()
        .unwrap_or_else(|e| panic!("{path} must be valid JSON: {e}"));
    let Json::Obj(root) = json else {
        panic!("{path} root must be an object")
    };
    let get = |root: &Vec<(String, Json)>, key: &str| -> Json {
        root.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| panic!("missing key '{key}'"))
    };
    let cases = match get(&root, "cases") {
        Json::Arr(cases) => cases,
        _ => panic!("cases must be an array"),
    };
    let mut out = Vec::new();
    for case in &cases {
        let Json::Obj(case) = case else {
            panic!("case must be an object")
        };
        let id = match get(case, "id") {
            Json::Str(s) => s.clone(),
            _ => panic!("id must be a string"),
        };
        let source = match get(case, "source") {
            Json::Str(s) => s.clone(),
            _ => panic!("source must be a string"),
        };
        let expected = match get(case, "expected") {
            Json::Obj(exp) => {
                let status = match get(&exp, "status") {
                    Json::Str(s) => s,
                    _ => panic!("status must be a string"),
                };
                match status.as_str() {
                    "success" => Expected::Success {
                        stdout: match get(&exp, "stdout") {
                            Json::Arr(items) => items
                                .iter()
                                .map(|v| match v {
                                    Json::Str(s) => s.clone(),
                                    _ => panic!("stdout items must be strings"),
                                })
                                .collect(),
                            _ => panic!("stdout must be an array"),
                        },
                    },
                    "error" => Expected::Error {
                        phase: match get(&exp, "phase") {
                            Json::Str(s) => s.clone(),
                            _ => panic!("phase must be a string"),
                        },
                        code: match get(&exp, "code") {
                            Json::Str(s) => s.clone(),
                            _ => panic!("code must be a string"),
                        },
                    },
                    other => panic!("unexpected status '{other}'"),
                }
            }
            _ => panic!("expected must be an object"),
        };
        out.push(Case {
            id,
            source,
            expected,
        });
    }
    out
}

#[derive(Debug, Clone)]
struct Case {
    id: String,
    source: String,
    expected: Expected,
}

#[derive(Debug, Clone)]
enum Expected {
    Success { stdout: Vec<String> },
    Error { phase: String, code: String },
}

#[test]
fn conformance_core_0() {
    let path = format!(
        "{}/../../tests/conformance/core-0.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases = load_suite(&path);
    assert!(
        !cases.is_empty(),
        "conformance suite must contain at least one case"
    );

    for case in &cases {
        let result = run(&case.source);
        match &case.expected {
            Expected::Success { .. } => {
                let actual = result.unwrap_or_else(|err| {
                    panic!("case '{}' expected success, got error {:?}", case.id, err)
                });
                assert_eq!(
                    actual,
                    case.expected_stdout(),
                    "case '{}' stdout mismatch",
                    case.id
                );
            }
            Expected::Error { phase, code } => {
                let err = match result {
                    Err(err) => err,
                    Ok(lines) => panic!(
                        "case '{}' expected error {}:{} but got success {:?}",
                        case.id, phase, code, lines
                    ),
                };
                assert_eq!(
                    err.phase.as_str(),
                    phase.as_str(),
                    "case '{}' phase mismatch",
                    case.id
                );
                assert_eq!(err.code, code.as_str(), "case '{}' code mismatch", case.id);
            }
        }
    }
}

#[test]
fn conformance_genesis_2() {
    let path = format!(
        "{}/../../tests/conformance/genesis-2.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases = load_suite(&path);
    assert!(
        !cases.is_empty(),
        "conformance suite must contain at least one case"
    );

    for case in &cases {
        let result = run(&case.source);
        match &case.expected {
            Expected::Success { .. } => {
                let actual = result.unwrap_or_else(|err| {
                    panic!("case '{}' expected success, got error {:?}", case.id, err)
                });
                assert_eq!(
                    actual,
                    case.expected_stdout(),
                    "case '{}' stdout mismatch",
                    case.id
                );
            }
            Expected::Error { phase, code } => {
                let err = match result {
                    Err(err) => err,
                    Ok(lines) => panic!(
                        "case '{}' expected error {}:{} but got success {:?}",
                        case.id, phase, code, lines
                    ),
                };
                assert_eq!(
                    err.phase.as_str(),
                    phase.as_str(),
                    "case '{}' phase mismatch",
                    case.id
                );
                assert_eq!(err.code, code.as_str(), "case '{}' code mismatch", case.id);
            }
        }
    }
}

#[test]
fn conformance_genesis_3() {
    let path = format!(
        "{}/../../tests/conformance/genesis-3.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases = load_suite(&path);
    assert!(
        !cases.is_empty(),
        "conformance suite must contain at least one case"
    );

    for case in &cases {
        let result = run(&case.source);
        match &case.expected {
            Expected::Success { .. } => {
                let actual = result.unwrap_or_else(|err| {
                    panic!("case '{}' expected success, got error {:?}", case.id, err)
                });
                assert_eq!(
                    actual,
                    case.expected_stdout(),
                    "case '{}' stdout mismatch",
                    case.id
                );
            }
            Expected::Error { phase, code } => {
                let err = match result {
                    Err(err) => err,
                    Ok(lines) => panic!(
                        "case '{}' expected error {}:{} but got success {:?}",
                        case.id, phase, code, lines
                    ),
                };
                assert_eq!(
                    err.phase.as_str(),
                    phase.as_str(),
                    "case '{}' phase mismatch",
                    case.id
                );
                assert_eq!(err.code, code.as_str(), "case '{}' code mismatch", case.id);
            }
        }
    }
}

#[test]
fn conformance_genesis_4() {
    let path = format!(
        "{}/../../tests/conformance/genesis-4.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases = load_suite(&path);
    assert!(
        !cases.is_empty(),
        "conformance suite must contain at least one case"
    );

    for case in &cases {
        let result = run(&case.source);
        match &case.expected {
            Expected::Success { .. } => {
                let actual = result.unwrap_or_else(|err| {
                    panic!("case '{}' expected success, got error {:?}", case.id, err)
                });
                assert_eq!(
                    actual,
                    case.expected_stdout(),
                    "case '{}' stdout mismatch",
                    case.id
                );
            }
            Expected::Error { phase, code } => {
                let err = match result {
                    Err(err) => err,
                    Ok(lines) => panic!(
                        "case '{}' expected error {}:{} but got success {:?}",
                        case.id, phase, code, lines
                    ),
                };
                assert_eq!(
                    err.phase.as_str(),
                    phase.as_str(),
                    "case '{}' phase mismatch",
                    case.id
                );
                assert_eq!(err.code, code.as_str(), "case '{}' code mismatch", case.id);
            }
        }
    }
}

impl Case {
    fn expected_stdout(&self) -> Vec<String> {
        match &self.expected {
            Expected::Success { stdout } => stdout.clone(),
            Expected::Error { .. } => panic!("case has no stdout"),
        }
    }
}
