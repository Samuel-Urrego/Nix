use regex::Regex;
use serde_json::{Map, Number, Value};

use crate::error::{NixError, Result};

#[derive(Debug, Clone)]
pub struct JsoncProperty {
    pub key: String,
    pub key_start: usize,
    pub key_end: usize,
    pub value_start: usize,
    pub value_end: usize,
    pub value: JsoncNode,
    pub comma_after: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum JsoncNode {
    Object {
        start: usize,
        end: usize,
        properties: Vec<JsoncProperty>,
        has_trailing_comma: bool,
    },
    Array {
        start: usize,
        end: usize,
        items: Vec<JsoncNode>,
    },
    String {
        start: usize,
        end: usize,
        value: String,
    },
    Number {
        start: usize,
        end: usize,
        value: f64,
    },
    Boolean {
        start: usize,
        end: usize,
        value: bool,
    },
    Null {
        start: usize,
        end: usize,
    },
}

impl JsoncNode {
    fn start(&self) -> usize {
        match self {
            JsoncNode::Object { start, .. }
            | JsoncNode::Array { start, .. }
            | JsoncNode::String { start, .. }
            | JsoncNode::Number { start, .. }
            | JsoncNode::Boolean { start, .. }
            | JsoncNode::Null { start, .. } => *start,
        }
    }

    fn end(&self) -> usize {
        match self {
            JsoncNode::Object { end, .. }
            | JsoncNode::Array { end, .. }
            | JsoncNode::String { end, .. }
            | JsoncNode::Number { end, .. }
            | JsoncNode::Boolean { end, .. }
            | JsoncNode::Null { end, .. } => *end,
        }
    }
}

struct JsoncParser<'a> {
    text: &'a str,
    index: usize,
}

impl<'a> JsoncParser<'a> {
    fn new(text: &'a str) -> Self {
        Self { text, index: 0 }
    }

    fn peek(&self) -> Option<char> {
        self.text[self.index..].chars().next()
    }

    fn peek_ahead(&self, offset: usize) -> Option<char> {
        self.text[self.index..].chars().nth(offset)
    }

    fn parse(&mut self) -> Result<JsoncNode> {
        self.skip_trivia()?;
        let value = self.parse_value()?;
        self.skip_trivia()?;
        if self.index != self.text.len() {
            return Err(self.fail("Unexpected content after the root value"));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsoncNode> {
        self.skip_trivia()?;
        match self.peek() {
            Some('{') => self.parse_object(),
            Some('[') => self.parse_array(),
            Some('"') => self.parse_string_node(),
            Some('t') | Some('f') => self.parse_boolean(),
            Some('n') => self.parse_null(),
            None => Err(self.fail("Unexpected end of input")),
            _ => self.parse_number(),
        }
    }

    fn parse_object(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        self.index += 1;
        let mut properties = Vec::new();
        self.skip_trivia()?;
        if self.peek() == Some('}') {
            self.index += 1;
            return Ok(JsoncNode::Object {
                start,
                end: self.index,
                properties,
                has_trailing_comma: false,
            });
        }
        let mut has_trailing_comma = false;
        loop {
            self.skip_trivia()?;
            if self.peek() != Some('"') {
                return Err(self.fail("Expected an object key"));
            }
            let key_node = self.parse_string_node()?;
            let (key_start, key_end, key) = match key_node {
                JsoncNode::String { start, end, value } => (start, end, value),
                _ => unreachable!(),
            };
            self.skip_trivia()?;
            if self.peek() != Some(':') {
                return Err(self.fail("Expected ':' after an object key"));
            }
            self.index += 1;
            let value = self.parse_value()?;
            let value_start = value.start();
            let value_end = value.end();
            self.skip_trivia()?;
            let mut comma_after = None;
            if self.peek() == Some(',') {
                comma_after = Some(self.index);
                self.index += 1;
                self.skip_trivia()?;
                if self.peek() == Some('}') {
                    has_trailing_comma = true;
                    self.index += 1;
                    properties.push(JsoncProperty {
                        key,
                        key_start,
                        key_end,
                        value_start,
                        value_end,
                        value,
                        comma_after,
                    });
                    return Ok(JsoncNode::Object {
                        start,
                        end: self.index,
                        properties,
                        has_trailing_comma,
                    });
                }
            } else if self.peek() == Some('}') {
                self.index += 1;
                properties.push(JsoncProperty {
                    key,
                    key_start,
                    key_end,
                    value_start,
                    value_end,
                    value,
                    comma_after,
                });
                return Ok(JsoncNode::Object {
                    start,
                    end: self.index,
                    properties,
                    has_trailing_comma,
                });
            } else {
                return Err(self.fail("Expected ',' or '}' in an object"));
            }
            properties.push(JsoncProperty {
                key,
                key_start,
                key_end,
                value_start,
                value_end,
                value,
                comma_after,
            });
        }
    }

    fn parse_array(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        self.index += 1;
        let mut items = Vec::new();
        self.skip_trivia()?;
        if self.peek() == Some(']') {
            self.index += 1;
            return Ok(JsoncNode::Array {
                start,
                end: self.index,
                items,
            });
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_trivia()?;
            if self.peek() == Some(',') {
                self.index += 1;
                self.skip_trivia()?;
                if self.peek() == Some(']') {
                    self.index += 1;
                    return Ok(JsoncNode::Array {
                        start,
                        end: self.index,
                        items,
                    });
                }
                continue;
            }
            if self.peek() == Some(']') {
                self.index += 1;
                return Ok(JsoncNode::Array {
                    start,
                    end: self.index,
                    items,
                });
            }
            return Err(self.fail("Expected ',' or ']' in an array"));
        }
    }

    fn parse_string_node(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        self.index += 1;
        while self.index < self.text.len() {
            let Some(ch) = self.peek() else {
                break;
            };
            if ch == '\\' {
                self.index += ch.len_utf8();
                if let Some(next) = self.peek() {
                    self.index += next.len_utf8();
                }
                continue;
            }
            if ch == '"' {
                self.index += 1;
                let raw = &self.text[start..self.index];
                let value: String =
                    serde_json::from_str(raw).map_err(|_| self.fail("Invalid string literal"))?;
                return Ok(JsoncNode::String {
                    start,
                    end: self.index,
                    value,
                });
            }
            self.index += ch.len_utf8();
        }
        Err(self.fail("Unterminated string"))
    }

    fn parse_boolean(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        let value = if self.text[self.index..].starts_with("true") {
            self.index += 4;
            true
        } else if self.text[self.index..].starts_with("false") {
            self.index += 5;
            false
        } else {
            return Err(self.fail("Invalid literal"));
        };
        Ok(JsoncNode::Boolean {
            start,
            end: self.index,
            value,
        })
    }

    fn parse_null(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        if !self.text[self.index..].starts_with("null") {
            return Err(self.fail("Invalid literal"));
        }
        self.index += 4;
        Ok(JsoncNode::Null {
            start,
            end: self.index,
        })
    }

    fn parse_number(&mut self) -> Result<JsoncNode> {
        let start = self.index;
        let pattern = Regex::new(r"^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?")
            .expect("valid number regex");
        let captures = pattern
            .find(&self.text[self.index..])
            .ok_or_else(|| self.fail("Invalid value"))?;
        let raw = captures.as_str().to_string();
        self.index += raw.len();
        let value: f64 = raw.parse().map_err(|_| self.fail("Invalid value"))?;
        Ok(JsoncNode::Number {
            start,
            end: self.index,
            value,
        })
    }

    fn skip_trivia(&mut self) -> Result<()> {
        while self.index < self.text.len() {
            let Some(ch) = self.peek() else {
                break;
            };
            if ch.is_whitespace() {
                self.index += ch.len_utf8();
                continue;
            }
            if ch == '/' && self.peek_ahead(1) == Some('/') {
                self.index += 2;
                while self.index < self.text.len() && self.peek() != Some('\n') {
                    if let Some(current) = self.peek() {
                        self.index += current.len_utf8();
                    } else {
                        break;
                    }
                }
                continue;
            }
            if ch == '/' && self.peek_ahead(1) == Some('*') {
                self.index += 2;
                let Some(end) = self.text[self.index..].find("*/") else {
                    return Err(self.fail("Unterminated block comment"));
                };
                self.index += end + 2;
                continue;
            }
            break;
        }
        Ok(())
    }

    fn fail(&self, reason: &str) -> NixError {
        NixError::new(format!(
            "Invalid OpenCode JSONC at offset {}: {reason}",
            self.index
        ))
    }
}

pub fn parse_document(text: &str) -> Result<JsoncNode> {
    let mut parser = JsoncParser::new(text);
    let node = parser.parse()?;
    match node {
        JsoncNode::Object { .. } => Ok(node),
        _ => Err(NixError::new(
            "OpenCode configuration must be a JSON object.",
        )),
    }
}

pub fn find_property<'a>(node: &'a JsoncNode, key: &str) -> Option<&'a JsoncProperty> {
    match node {
        JsoncNode::Object { properties, .. } => {
            properties.iter().find(|property| property.key == key)
        }
        _ => None,
    }
}

pub fn find_object_property<'a>(node: &'a JsoncNode, key: &str) -> Option<&'a JsoncNode> {
    find_property(node, key).and_then(|property| {
        matches!(property.value, JsoncNode::Object { .. }).then_some(&property.value)
    })
}

pub fn node_value(node: &JsoncNode) -> Value {
    match node {
        JsoncNode::Object { properties, .. } => {
            let mut map = Map::new();
            for property in properties {
                map.insert(property.key.clone(), node_value(&property.value));
            }
            Value::Object(map)
        }
        JsoncNode::Array { items, .. } => Value::Array(items.iter().map(node_value).collect()),
        JsoncNode::String { value, .. } => Value::String(value.clone()),
        JsoncNode::Number { value, .. } => {
            if value.fract() == 0.0 && *value >= i64::MIN as f64 && *value <= i64::MAX as f64 {
                Value::Number(Number::from(*value as i64))
            } else {
                Number::from_f64(*value)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            }
        }
        JsoncNode::Boolean { value, .. } => Value::Bool(*value),
        JsoncNode::Null { .. } => Value::Null,
    }
}

pub fn write_server_into_document(
    text: &str,
    id: &str,
    server: &crate::mcp::catalog::McpLocalServer,
) -> Result<String> {
    let root = parse_document(text)?;
    let value = serde_json::to_string_pretty(server)?;
    let Some(mcp_property) = find_property(&root, "mcp") else {
        let mut servers = Map::new();
        servers.insert(id.to_string(), serde_json::to_value(server)?);
        let mut mcp = Map::new();
        mcp.insert("servers".to_string(), Value::Object(servers));
        let mcp_value = serde_json::to_string_pretty(&Value::Object(mcp))?;
        let JsoncNode::Object { .. } = root else {
            unreachable!()
        };
        return Ok(insert_property(text, &root, "mcp", &mcp_value));
    };
    let JsoncNode::Object { .. } = mcp_property.value else {
        return Err(NixError::new(
            "OpenCode configuration must be a JSON object.",
        ));
    };
    if let Some(servers) = find_object_property(&mcp_property.value, "servers") {
        return Ok(set_or_insert_property(text, servers, id, &value));
    }
    Ok(set_or_insert_property(
        text,
        &mcp_property.value,
        id,
        &value,
    ))
}

pub fn remove_server_from_document(text: &str, id: &str) -> Result<String> {
    let mut next = text.to_string();
    let root = parse_document(&next)?;
    let Some(mcp_property) = find_property(&root, "mcp") else {
        return Ok(next);
    };
    if matches!(mcp_property.value, JsoncNode::Object { .. }) {
        if let Some(servers) = find_object_property(&mcp_property.value, "servers") {
            if find_property(servers, id).is_some() {
                next = remove_property(&next, servers, id);
                let root = parse_document(&next)?;
                let Some(mcp_property) = find_property(&root, "mcp") else {
                    return Ok(next);
                };
                if find_property(&mcp_property.value, id).is_some() {
                    next = remove_property(&next, &mcp_property.value, id);
                }
                return Ok(next);
            }
        }
        if find_property(&mcp_property.value, id).is_some() {
            next = remove_property(&next, &mcp_property.value, id);
        }
    }
    Ok(next)
}

fn set_or_insert_property(text: &str, object: &JsoncNode, key: &str, value_text: &str) -> String {
    let Some(property) = find_property(object, key) else {
        return insert_property(text, object, key, value_text);
    };
    let formatted = format_value(value_text, &line_indent(text, property.key_start));
    format!(
        "{}{}{}",
        &text[..property.value_start],
        formatted,
        &text[property.value_end..]
    )
}

fn insert_property(text: &str, object: &JsoncNode, key: &str, value_text: &str) -> String {
    let JsoncNode::Object {
        start,
        end,
        properties,
        has_trailing_comma,
    } = object
    else {
        return text.to_string();
    };
    let indent = property_indent(text, object);
    let closing_indent = line_indent(text, *start);
    let formatted = format_value(value_text, &indent);
    let key_json = serde_json::to_string(key).unwrap_or_else(|_| "\"\"".to_string());
    let entry = format!("{key_json}: {formatted}");
    if properties.is_empty() {
        let insert = format!("\n{indent}{entry}\n{closing_indent}");
        return format!("{}{}{}", &text[..start + 1], insert, &text[end - 1..]);
    }
    let last = properties.last().expect("non-empty properties");
    if *has_trailing_comma {
        if let Some(comma_after) = last.comma_after {
            let insert = format!("\n{indent}{entry},");
            return format!(
                "{}{}{}",
                &text[..comma_after + 1],
                insert,
                &text[comma_after + 1..]
            );
        }
    }
    let insert = format!(",\n{indent}{entry}");
    format!(
        "{}{}{}",
        &text[..last.value_end],
        insert,
        &text[last.value_end..]
    )
}

fn remove_property(text: &str, object: &JsoncNode, key: &str) -> String {
    let JsoncNode::Object { properties, .. } = object else {
        return text.to_string();
    };
    let Some(index) = properties.iter().position(|property| property.key == key) else {
        return text.to_string();
    };
    let property = &properties[index];
    let mut start = property.key_start;
    let mut end = property.value_end;
    let bytes = text.as_bytes();
    let mut scan = property.value_end;
    while scan < text.len() {
        let ch = text[scan..].chars().next().unwrap_or('\0');
        if !ch.is_whitespace() {
            break;
        }
        scan += ch.len_utf8();
    }
    if scan < text.len() && bytes[scan] == b',' {
        end = scan + 1;
    } else if index > 0 {
        if let Some(previous_comma) = properties[index - 1].comma_after {
            start = previous_comma;
        }
    }
    let next = format!("{}{}", &text[..start], &text[end..]);
    let cleanup = [
        (Regex::new(r",\s*,").expect("valid regex"), ","),
        (Regex::new(r"\{\s*,").expect("valid regex"), "{"),
        (Regex::new(r",\s*\}").expect("valid regex"), "}"),
    ];
    let mut result = next;
    for (pattern, replacement) in cleanup {
        result = pattern.replace_all(&result, replacement).to_string();
    }
    result
}

fn property_indent(text: &str, object: &JsoncNode) -> String {
    if let JsoncNode::Object { properties, .. } = object {
        if let Some(first) = properties.first() {
            return line_indent(text, first.key_start);
        }
    }
    format!("{}  ", line_indent(text, object.start()))
}

fn line_indent(text: &str, index: usize) -> String {
    let bounded = index.min(text.len());
    let line_start = text[..bounded]
        .rfind('\n')
        .map(|position| position + 1)
        .unwrap_or(0);
    let line = &text[line_start..bounded];
    line.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect()
}

fn format_value(value_text: &str, indent: &str) -> String {
    value_text
        .split('\n')
        .enumerate()
        .map(|(index, line)| {
            if index == 0 {
                line.to_string()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
