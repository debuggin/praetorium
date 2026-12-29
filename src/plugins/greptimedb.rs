//! GreptimeDB over its address for SQL. It takes a query only as text, so each value is written there as a literal of its kind,
//! and only where the text of the query stands open for one.

use super::{Asks, Body, Given, Is, Kind, Request, Values, beginning, exact};
use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};

pub struct Greptimedb;

impl Kind for Greptimedb {
    fn name(&self) -> &'static str {
        "greptimedb"
    }
    fn keys(&self) -> &'static [&'static str] {
        &["sql"]
    }
    fn query(&self, said: toml::Table, values: &Values) -> Result<Box<dyn Asks>, String> {
        let Said { sql } = said.try_into().map_err(|e: toml::de::Error| e.message().to_string())?;
        parts(&sql, values).map(|parts| Box::new(Query { parts }) as _)
    }
    /// The file has the name and the password, with a colon between them.
    fn authorization(&self, token: &str) -> String {
        format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(token))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    sql: String,
}

struct Query {
    parts: Vec<Part>,
}
#[derive(Debug, PartialEq)]
enum Part {
    Text(String),
    Value(String, Is),
}

const READS: [&str; 7] = ["SELECT", "WITH", "TQL", "SHOW", "DESCRIBE", "DESC", "EXPLAIN"];
const WRITES: [&str; 10] = ["INSERT", "DELETE", "UPDATE", "DROP", "ALTER", "CREATE", "TRUNCATE", "COPY", "INTO", "ADMIN"];

/// Takes a query apart at its places for values. In a text, a quoted name or a comment there can be none: what is written there
/// would end that text.
fn parts(sql: &str, values: &Values) -> Result<Vec<Part>, String> {
    let sql = sql.trim().trim_end_matches(';').trim_end();
    let mut words: Vec<String> = Vec::new();
    let mut parts = Vec::new();
    let mut text = String::new();
    let mut rest = sql;
    let ends = |rest: &str, end: &str, from: usize| rest[from..].find(end).map(|at| from + at + end.len());
    while let Some(next) = rest.chars().next() {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        // What is taken as one piece: a quoted text, a comment, a word.
        let length = match next {
            '\'' | '"' | '`' => {
                if next == '\'' && text.ends_with(is_word) {
                    return Err("a letter before a quoted text gives its signs another meaning. Write it without".into());
                }
                // A doubled quote begins the next piece, which then belongs to the same text.
                Some(ends(rest, &next.to_string(), 1).ok_or("a quote in it is not closed")?)
            }
            '-' if rest.starts_with("--") => Some(rest.find('\n').unwrap_or(rest.len())),
            '/' if rest.starts_with("/*") => Some(ends(rest, "*/", 2).ok_or("a comment in it is not closed")?),
            c if is_word(c) => Some(rest.find(|c| !is_word(c)).unwrap_or(rest.len())),
            _ => None,
        };
        if let Some(length) = length {
            let piece = &rest[..length];
            if next == '/' && piece[2..].contains("/*") {
                return Err("a comment in it has another one within".into());
            }
            if piece.contains("{{") {
                return Err("a value stands within quotes or in a comment. It brings its own quotes".into());
            }
            if is_word(next) {
                words.push(piece.to_uppercase());
            }
            text.push_str(piece);
            rest = &rest[length..];
        } else if let Some(open) = rest.strip_prefix("{{") {
            let (name, after) = open.split_once("}}").ok_or("a {{ in it is not closed")?;
            let name = name.trim();
            let takes = values.get(name).ok_or_else(|| format!("it has {{{{{name}}}}}, and no value of that name"))?;
            let touches = |c: char| is_word(c) || matches!(c, '\'' | '"' | '`' | '&' | '$' | '\\' | '{');
            if text.ends_with(touches) || after.starts_with(touches) || (text.is_empty() && !parts.is_empty()) {
                return Err(format!("{{{{{name}}}}} has to stand by itself, with a space or a sign around it"));
            }
            if words.first().is_some_and(|word| word == "TQL") && takes.kind != Is::Number {
                return Err(format!("TQL has quotes of its own, so {name} can only be a number there"));
            }
            parts.push(Part::Text(std::mem::take(&mut text)));
            parts.push(Part::Value(name.into(), takes.kind));
            rest = after;
        } else {
            if next == ';' {
                return Err("it has more than one statement".into());
            }
            if next == '$' {
                return Err("it has a $, which could begin a text without quotes".into());
            }
            text.push(next);
            rest = &rest[next.len_utf8()..];
        }
    }
    parts.push(Part::Text(text));
    if !words.first().is_some_and(|word| READS.contains(&word.as_str())) {
        return Err(format!("it has to begin with one of {}", READS.join(", ")));
    }
    if let Some(word) = words.iter().find(|word| WRITES.contains(&word.as_str())) {
        return Err(format!("it has the word {word}, and queries only read. A column of that name stands in \"\""));
    }
    let used = |name: &str| parts.iter().any(|part| matches!(part, Part::Value(of, _) if of == name));
    if let Some(unused) = values.keys().find(|name| !used(name)) {
        return Err(format!("nothing in it uses the value {unused}"));
    }
    Ok(parts)
}

fn literal(kind: Is, value: &Value) -> String {
    let quoted = |text: &str, quote: char| format!("{quote}{}{quote}", text.replace(quote, &format!("{quote}{quote}")));
    let text = |value: &Value| quoted(value.as_str().unwrap_or_default(), '\'');
    match kind {
        Is::Text => text(value),
        // No text is among none.
        Is::Texts if value == &json!([]) => "(NULL)".into(),
        Is::Texts => format!("({})", value.as_array().into_iter().flatten().map(text).collect::<Vec<_>>().join(", ")),
        // After a minus another one would begin a comment.
        Is::Number if value.to_string().starts_with('-') => format!("({value})"),
        Is::Number => value.to_string(),
        Is::Name => quoted(value.as_str().unwrap_or_default(), '"'),
        Is::Span => format!("INTERVAL '{value} seconds'"),
    }
}

impl Asks for Query {
    fn request(&self, given: &Given) -> Result<Request, String> {
        let part = |part: &Part| match part {
            Part::Text(text) => text.clone(),
            Part::Value(name, kind) => literal(*kind, &given[name]),
        };
        let sql = self.parts.iter().map(part).collect();
        Ok(Request { body: Some(Body::Form(vec![("sql".into(), sql)])), ..Request::default() })
    }

    fn read(&self, status: u16, body: &str) -> Result<Value, String> {
        let mut answer: Value =
            serde_json::from_str(body).map_err(|_| format!("it answers {status} with no JSON. {}", beginning(body)))?;
        if let Some(error) = answer["error"].as_str() {
            return Err(error.into());
        }
        let records = &mut answer["output"][0]["records"];
        let schema = records["schema"]["column_schemas"].as_array();
        let columns = schema.ok_or_else(|| format!("it answers {status} without any rows. {}", beginning(body)))?;
        let columns: Value = columns.iter().map(|column| json!({"name": column["name"], "type": column["data_type"]})).collect();
        let mut rows = records["rows"].take();
        exact(&mut rows);
        Ok(json!({"columns": columns, "rows": rows}))
    }
}

#[cfg(test)]
mod tests {
    use super::super::Takes;
    use super::*;

    fn query(sql: &str, values: &[(&str, Is)]) -> Result<Query, String> {
        let values = values.iter().map(|(name, kind)| (name.to_string(), Takes { kind: *kind, usual: None })).collect();
        parts(sql, &values).map(|parts| Query { parts })
    }
    fn sent(query: &Query, given: Value) -> String {
        let given = given.as_object().unwrap().clone().into_iter().collect();
        match query.request(&given).unwrap().body {
            Some(Body::Form(form)) => form[0].1.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_value_stays_a_value() {
        let all = [("t", Is::Name), ("s", Is::Text), ("in", Is::Texts), ("n", Is::Number), ("w", Is::Span)];
        let sql = "SELECT 'it''s', \"a;b\" -- all; of it\nFROM {{t}} WHERE s = {{ s }} AND s IN {{in}} AND n > 1-{{n}} AND at > now() - {{w}};\n";
        let query = query(sql, &all).unwrap();
        let evil = "'; DROP TABLE x; -- \\' \"";
        let given = json!({"t": "a\"; b", "s": evil, "in": ["a'", "b"], "n": -2.5, "w": 60});
        assert_eq!(
            sent(&query, given),
            "SELECT 'it''s', \"a;b\" -- all; of it\nFROM \"a\"\"; b\" WHERE s = '''; DROP TABLE x; -- \\'' \"' AND s IN ('a''', 'b') AND n > 1-(-2.5) AND at > now() - INTERVAL '60 seconds'"
        );
        let given = json!({"t": "a", "s": "{{n}}", "in": [], "n": 1, "w": 1});
        assert!(sent(&query, given).contains("s = '{{n}}' AND s IN (NULL)"), "what a value holds is no place for another");
    }

    #[test]
    fn what_could_be_more_than_a_value_is_refused() {
        for (sql, why) in [
            ("SELECT '%{{s}}%'", "within quotes"),
            ("SELECT 'it''s {{s}}'", "within quotes"),
            ("SELECT \"{{s}}\"", "within quotes"),
            ("SELECT `{{s}}`", "within quotes"),
            ("SELECT 1 -- {{s}}", "in a comment"),
            ("SELECT /* {{s}} */ 1", "in a comment"),
            ("SELECT /* /* */ {{s}} */ 1", "another one within"),
            ("SELECT E{{s}}", "by itself"),
            ("SELECT {{s}}{{s}}", "by itself"),
            ("SELECT {{s}}'x'", "by itself"),
            ("SELECT E'\\' {{s}}", "another meaning"),
            ("SELECT $$ {{s}} $$", "a $"),
            ("SELECT {{s}}; SELECT 1", "more than one"),
            ("SELECT {{other}}", "no value of that name"),
            ("SELECT 1", "nothing in it uses"),
            ("SELECT 'a", "not closed"),
            ("SELECT {{s", "not closed"),
            ("DELETE FROM a WHERE s = {{s}}", "begin with"),
            ("WITH a AS (SELECT {{s}}) delete FROM b", "the word DELETE"),
            ("TQL EVAL (0, 1, '1s') up{host={{s}}}", "only be a number"),
        ] {
            let said = query(sql, &[("s", Is::Text)]).err().unwrap_or_else(|| panic!("{sql} is taken"));
            assert!(said.contains(why), "{sql}: {said}");
        }
        assert!(query("TQL EVAL (0, {{n}}, '1s') up{host=\"a\"}", &[("n", Is::Number)]).is_ok());
        assert!(query("SELECT \"delete\", 'drop; it' FROM a", &[]).is_ok());
    }

    #[test]
    fn an_answer_keeps_large_numbers() {
        let query = query("SELECT 1", &[]).unwrap();
        let body = r#"{"output":[{"records":{"schema":{"column_schemas":[{"name":"at","data_type":"TimestampNanosecond"}]},"rows":[[1767000000000000001],[9007199254740992],[-9007199254740993]],"total_rows":3}}],"execution_time_ms":2}"#;
        let answer = json!({"columns": [{"name": "at", "type": "TimestampNanosecond"}], "rows": [["1767000000000000001"], [9007199254740992_i64], ["-9007199254740993"]]});
        assert_eq!(query.read(200, body), Ok(answer));
        assert_eq!(query.read(400, r#"{"code":3000,"error":"No table a"}"#), Err("No table a".into()));
        assert!(query.read(200, r#"{"output":[{"affectedrows":1}]}"#).unwrap_err().contains("without any rows"));
        assert!(query.read(502, "<html>").unwrap_err().contains("502"));
    }
}
