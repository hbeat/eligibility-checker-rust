//! Minimal JSON parser (objects, arrays, strings, null, bool, numbers).
//! Weekend 1 is dependency-free; swap this for serde_json in Weekend 2 and
//! keep the same `Extraction::from_json` validation contract.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn parse(input: &str) -> Result<Json, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut pos = 0usize;
    let value = parse_value(&chars, &mut pos)?;
    skip_ws(&chars, &mut pos);
    if pos != chars.len() {
        return Err(format!("trailing characters after JSON value at position {pos}"));
    }
    Ok(value)
}

fn skip_ws(chars: &[char], pos: &mut usize) {
    while *pos < chars.len() && chars[*pos].is_whitespace() {
        *pos += 1;
    }
}

fn peek(chars: &[char], pos: usize) -> Result<char, String> {
    chars.get(pos).copied().ok_or_else(|| "unexpected end of JSON".to_string())
}

fn parse_value(chars: &[char], pos: &mut usize) -> Result<Json, String> {
    skip_ws(chars, pos);
    match peek(chars, *pos)? {
        '{' => parse_object(chars, pos),
        '[' => parse_array(chars, pos),
        '"' => Ok(Json::Str(parse_string(chars, pos)?)),
        't' => parse_literal(chars, pos, "true", Json::Bool(true)),
        'f' => parse_literal(chars, pos, "false", Json::Bool(false)),
        'n' => parse_literal(chars, pos, "null", Json::Null),
        c if c == '-' || c.is_ascii_digit() => parse_number(chars, pos),
        c => Err(format!("unexpected character {c:?} in JSON")),
    }
}

fn parse_literal(chars: &[char], pos: &mut usize, literal: &str, value: Json) -> Result<Json, String> {
    for expected in literal.chars() {
        if peek(chars, *pos)? != expected {
            return Err(format!("invalid JSON literal, expected {literal}"));
        }
        *pos += 1;
    }
    Ok(value)
}

fn parse_number(chars: &[char], pos: &mut usize) -> Result<Json, String> {
    let start = *pos;
    while *pos < chars.len() && matches!(chars[*pos], '-' | '+' | '.' | 'e' | 'E' | '0'..='9') {
        *pos += 1;
    }
    let text: String = chars[start..*pos].iter().collect();
    text.parse::<f64>()
        .map(Json::Number)
        .map_err(|_| format!("invalid JSON number: {text:?}"))
}

fn parse_string(chars: &[char], pos: &mut usize) -> Result<String, String> {
    if peek(chars, *pos)? != '"' {
        return Err("expected JSON string".to_string());
    }
    *pos += 1;
    let mut out = String::new();
    loop {
        let c = peek(chars, *pos)?;
        *pos += 1;
        match c {
            '"' => return Ok(out),
            '\\' => {
                let esc = peek(chars, *pos)?;
                *pos += 1;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' => {
                        let hex: String = (0..4)
                            .map(|_| {
                                let h = peek(chars, *pos).unwrap_or('0');
                                *pos += 1;
                                h
                            })
                            .collect();
                        let code = u32::from_str_radix(&hex, 16)
                            .map_err(|_| format!("invalid \\u escape: {hex}"))?;
                        out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                    }
                    other => return Err(format!("invalid JSON escape: \\{other}")),
                }
            }
            c => out.push(c),
        }
    }
}

fn parse_object(chars: &[char], pos: &mut usize) -> Result<Json, String> {
    *pos += 1; // {
    let mut map = BTreeMap::new();
    skip_ws(chars, pos);
    if peek(chars, *pos)? == '}' {
        *pos += 1;
        return Ok(Json::Object(map));
    }
    loop {
        skip_ws(chars, pos);
        let key = parse_string(chars, pos)?;
        skip_ws(chars, pos);
        if peek(chars, *pos)? != ':' {
            return Err("expected ':' in JSON object".to_string());
        }
        *pos += 1;
        let value = parse_value(chars, pos)?;
        map.insert(key, value);
        skip_ws(chars, pos);
        match peek(chars, *pos)? {
            ',' => *pos += 1,
            '}' => {
                *pos += 1;
                return Ok(Json::Object(map));
            }
            c => return Err(format!("expected ',' or '}}' in JSON object, found {c:?}")),
        }
    }
}

fn parse_array(chars: &[char], pos: &mut usize) -> Result<Json, String> {
    *pos += 1; // [
    let mut items = Vec::new();
    skip_ws(chars, pos);
    if peek(chars, *pos)? == ']' {
        *pos += 1;
        return Ok(Json::Array(items));
    }
    loop {
        items.push(parse_value(chars, pos)?);
        skip_ws(chars, pos);
        match peek(chars, *pos)? {
            ',' => *pos += 1,
            ']' => {
                *pos += 1;
                return Ok(Json::Array(items));
            }
            c => return Err(format!("expected ',' or ']' in JSON array, found {c:?}")),
        }
    }
}
