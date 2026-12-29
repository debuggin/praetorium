//! A source that answers in JSON to an address with parameters, or to a JSON sent to it. Each value is one parameter or one
//! place in that JSON, never a piece of a text.

use super::{Asks, Body, Given, Kind, Request, Values, beginning, exact};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub struct Http;

impl Kind for Http {
    fn name(&self) -> &'static str {
        "http"
    }
    fn keys(&self) -> &'static [&'static str] {
        &["path", "params", "json"]
    }
    fn query(&self, said: toml::Table, values: &Values) -> Result<Box<dyn Asks>, String> {
        let query: Query = said.try_into().map_err(|e: toml::de::Error| e.message().to_string())?;
        if !query.path.is_empty() && !query.path.starts_with('/') {
            return Err("path has to begin with /".into());
        }
        if query.path.contains(['{', '?', '#']) {
            return Err("path is fixed, and what follows a ? stands in params".into());
        }
        let mut used = Vec::new();
        query.params.values().chain(&query.json).try_for_each(|part| places(part, &mut used))?;
        if let Some(unknown) = used.iter().find(|name| !values.contains_key(**name)) {
            return Err(format!("it has {{{{{unknown}}}}}, and no value of that name"));
        }
        if let Some(unused) = values.keys().find(|name| !used.contains(&name.as_str())) {
            return Err(format!("nothing in it uses the value {unused}"));
        }
        if let Some((name, _)) = query.params.iter().find(|(_, value)| value.is_object() || value.is_array()) {
            return Err(format!("the parameter {name} has to be a text, a number, true or false"));
        }
        Ok(Box::new(query))
    }
    fn authorization(&self, token: &str) -> String {
        format!("Bearer {token}")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    #[serde(default)]
    path: String,
    #[serde(default)]
    params: Map<String, Value>,
    /// With this it is a POST.
    json: Option<Value>,
}

/// The value that a text stands for: it is that text alone.
fn place(text: &str) -> Option<&str> {
    text.strip_prefix("{{")?.strip_suffix("}}").map(str::trim)
}

fn places<'a>(part: &'a Value, used: &mut Vec<&'a str>) -> Result<(), String> {
    match part {
        Value::String(text) => match place(text) {
            Some(name) if super::is_name(name) => used.push(name),
            None if !text.contains("{{") => (),
            _ => return Err(format!("in \"{text}\" a value stands beside something else. It has to be the whole text")),
        },
        Value::Array(all) => all.iter().try_for_each(|one| places(one, used))?,
        Value::Object(all) => all.values().try_for_each(|one| places(one, used))?,
        _ => (),
    }
    Ok(())
}

fn filled(part: &Value, given: &Given) -> Value {
    match part {
        Value::String(text) => place(text).map_or_else(|| part.clone(), |name| given[name].clone()),
        Value::Array(all) => all.iter().map(|one| filled(one, given)).collect(),
        Value::Object(all) => Value::Object(all.iter().map(|(name, one)| (name.clone(), filled(one, given))).collect()),
        part => part.clone(),
    }
}

impl Asks for Query {
    fn request(&self, given: &Given) -> Result<Request, String> {
        let text = |value: Value| value.as_str().map_or_else(|| value.to_string(), str::to_string);
        // A list is the same parameter several times.
        let several = |(name, value): (&String, &Value)| {
            let all = match filled(value, given) {
                Value::Array(all) => all,
                one => vec![one],
            };
            all.into_iter().map(|one| (name.clone(), text(one))).collect::<Vec<_>>()
        };
        Ok(Request {
            path: self.path.clone(),
            params: self.params.iter().flat_map(several).collect(),
            body: self.json.as_ref().map(|json| Body::Json(filled(json, given))),
        })
    }

    fn read(&self, status: u16, body: &str) -> Result<Value, String> {
        if !(200..300).contains(&status) {
            return Err(format!("it answers {status}. {}", beginning(body)).trim_end().into());
        }
        let mut answer = serde_json::from_str(body).map_err(|_| format!("its answer is no JSON. {}", beginning(body)))?;
        exact(&mut answer);
        Ok(json!({"json": answer}))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Is, Takes};
    use super::*;

    fn query(text: &str, values: &[(&str, Is)]) -> Result<Box<dyn Asks>, String> {
        let values = values.iter().map(|(name, kind)| (name.to_string(), Takes { kind: *kind, usual: None })).collect();
        Http.query(text.parse().unwrap(), &values)
    }

    #[test]
    fn a_value_is_a_whole_parameter() {
        let own = "path = '/find'\nparams = { q = '{{q}}', in = '{{places}}', limit = 5 }\n[json]\ndeep = ['{{ q }}', 'q']";
        let ask = query(own, &[("q", Is::Text), ("places", Is::Texts)]).unwrap();
        let evil = r#"x"&limit=9; {{places}}"#;
        let request = ask.request(&Given::from([("q".into(), json!(evil)), ("places".into(), json!(["a", "b"]))])).unwrap();
        let params: Vec<_> = request.params.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
        assert_eq!(params, [("q", evil), ("in", "a"), ("in", "b"), ("limit", "5")]);
        assert_eq!(request.body, Some(Body::Json(json!({"deep": [evil, "q"]}))));
    }

    #[test]
    fn what_cannot_be_sent_is_told() {
        for (own, why) in [
            ("path = 'find'", "begin with /"),
            ("path = '/{{q}}'", "fixed"),
            ("params = { q = 'a {{q}}' }", "whole text"),
            ("params = { q = '{{other}}' }", "no value of that name"),
            ("params = { q = 'q' }", "nothing in it uses"),
            ("params = { q = ['{{q}}'] }", "parameter q"),
            ("path = 3", "expected a string"),
        ] {
            let said = query(own, &[("q", Is::Text)]).err().unwrap();
            assert!(said.contains(why), "{own}: {said}");
        }
    }
}
