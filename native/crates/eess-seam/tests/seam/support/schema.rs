//! A JSON Schema (draft 2020-12) validator for the keywords the plan schema uses, and no more: a
//! schema with any other keyword is refused, so the schema cannot say something this check would
//! quietly not test (finding 4161). Patterns are ECMAScript regular expressions, as JSON Schema
//! defines them, read by regress.
use serde_json::{Map, Value};

/// The keywords that only describe.
const ANNOTATIONS: &[&str] = &["$schema", "$id", "$comment", "title", "description"];
/// The keywords this validator reads.
const READ: &[&str] = &[
    "$defs",
    "$ref",
    "type",
    "const",
    "enum",
    "required",
    "properties",
    "additionalProperties",
    "items",
    "prefixItems",
    "minItems",
    "maxItems",
    "oneOf",
    "anyOf",
    "allOf",
    "pattern",
    "minimum",
];

pub struct Schema {
    root: Value,
}

impl Schema {
    pub fn read(path: &std::path::Path) -> Schema {
        let root: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let schema = Schema { root };
        schema.refuse_unknown(&schema.root, "#");
        schema
    }

    pub fn id(&self) -> &str {
        self.root["$id"].as_str().unwrap()
    }

    /// The `$defs` this schema names, by name.
    pub fn defs(&self) -> Vec<&str> {
        self.root["$defs"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect()
    }

    /// The values of the `enum` of a property of a definition (`declined`'s reasons, say).
    pub fn enum_of(&self, def: &str, property: &str) -> Vec<String> {
        self.root["$defs"][def]["properties"][property]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    }

    fn refuse_unknown(&self, schema: &Value, at: &str) {
        let Value::Object(o) = schema else {
            assert!(
                schema.is_boolean(),
                "{at}: a schema is an object or a boolean"
            );
            return;
        };
        for (key, value) in o {
            assert!(
                ANNOTATIONS.contains(&key.as_str()) || READ.contains(&key.as_str()),
                "{at}: the keyword {key:?} is not read by this check"
            );
            match key.as_str() {
                "$defs" | "properties" => {
                    for (name, sub) in value.as_object().unwrap() {
                        self.refuse_unknown(sub, &format!("{at}/{key}/{name}"));
                    }
                }
                "oneOf" | "anyOf" | "allOf" | "prefixItems" => {
                    for (i, sub) in value.as_array().unwrap().iter().enumerate() {
                        self.refuse_unknown(sub, &format!("{at}/{key}/{i}"));
                    }
                }
                "items" | "additionalProperties" => {
                    self.refuse_unknown(value, &format!("{at}/{key}"))
                }
                "$ref" => {
                    self.resolve(value.as_str().unwrap());
                }
                "pattern" => {
                    regress::Regex::new(value.as_str().unwrap()).unwrap();
                }
                _ => {}
            }
        }
    }

    fn resolve(&self, reference: &str) -> &Value {
        let name = reference
            .strip_prefix("#/$defs/")
            .unwrap_or_else(|| panic!("only local $defs are read: {reference}"));
        let found = &self.root["$defs"][name];
        assert!(!found.is_null(), "no $defs/{name}");
        found
    }

    /// Why `value` is not valid as `$defs/<def>`, or `Ok`.
    pub fn check(&self, def: &str, value: &Value) -> Result<(), String> {
        self.valid(self.resolve(&format!("#/$defs/{def}")), value, "$")
    }

    fn valid(&self, schema: &Value, value: &Value, at: &str) -> Result<(), String> {
        let o: &Map<String, Value> = match schema {
            Value::Bool(true) => return Ok(()),
            Value::Bool(false) => return Err(format!("{at}: nothing is allowed here")),
            Value::Object(o) => o,
            _ => unreachable!(),
        };
        if let Some(reference) = o.get("$ref") {
            self.valid(self.resolve(reference.as_str().unwrap()), value, at)?;
        }
        if let Some(types) = o.get("type") {
            let types: Vec<&str> = match types {
                Value::String(t) => vec![t.as_str()],
                Value::Array(ts) => ts.iter().map(|t| t.as_str().unwrap()).collect(),
                _ => unreachable!(),
            };
            if !types.iter().any(|t| is_type(t, value)) {
                return Err(format!("{at}: {value} is not of type {types:?}"));
            }
        }
        if let Some(c) = o.get("const")
            && c != value
        {
            return Err(format!("{at}: {value} is not {c}"));
        }
        if let Some(e) = o.get("enum")
            && !e.as_array().unwrap().contains(value)
        {
            return Err(format!("{at}: {value} is not one of {e}"));
        }
        if let Some(p) = o.get("pattern")
            && let Value::String(s) = value
            && regress::Regex::new(p.as_str().unwrap())
                .unwrap()
                .find(s)
                .is_none()
        {
            return Err(format!("{at}: {s:?} does not match {p}"));
        }
        if let Some(m) = o.get("minimum")
            && let Some(n) = value.as_f64()
            && n < m.as_f64().unwrap()
        {
            return Err(format!("{at}: {n} is under {m}"));
        }
        if let Value::Object(fields) = value {
            for key in o
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let key = key.as_str().unwrap();
                if !fields.contains_key(key) {
                    return Err(format!("{at}: {key:?} is required"));
                }
            }
            let properties = o.get("properties").and_then(Value::as_object);
            for (key, field) in fields {
                match properties.and_then(|p| p.get(key)) {
                    Some(sub) => self.valid(sub, field, &format!("{at}.{key}"))?,
                    None => {
                        if let Some(more) = o.get("additionalProperties") {
                            self.valid(more, field, &format!("{at}.{key}"))?;
                        }
                    }
                }
            }
        }
        if let (Some(items), Value::Array(elements)) = (o.get("items"), value) {
            for (i, element) in elements.iter().enumerate() {
                self.valid(items, element, &format!("{at}[{i}]"))?;
            }
        }
        if let (Some(prefix), Value::Array(elements)) = (o.get("prefixItems"), value) {
            for (i, (sub, element)) in prefix.as_array().unwrap().iter().zip(elements).enumerate() {
                self.valid(sub, element, &format!("{at}[{i}]"))?;
            }
        }
        if let Value::Array(elements) = value {
            if let Some(least) = o.get("minItems").and_then(Value::as_u64)
                && (elements.len() as u64) < least
            {
                return Err(format!("{at}: {value} holds fewer than {least} items"));
            }
            if let Some(most) = o.get("maxItems").and_then(Value::as_u64)
                && (elements.len() as u64) > most
            {
                return Err(format!("{at}: {value} holds more than {most} items"));
            }
        }
        if let Some(all) = o.get("allOf") {
            for sub in all.as_array().unwrap() {
                self.valid(sub, value, at)?;
            }
        }
        if let Some(any) = o.get("anyOf") {
            let errors: Vec<String> = any
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|sub| self.valid(sub, value, at).err())
                .collect();
            if errors.len() == any.as_array().unwrap().len() {
                return Err(format!(
                    "{at}: none of anyOf's schemas hold: {}",
                    errors.join("; ")
                ));
            }
        }
        if let Some(one) = o.get("oneOf") {
            let errors: Vec<String> = one
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|sub| self.valid(sub, value, at).err())
                .collect();
            let passed = one.as_array().unwrap().len() - errors.len();
            if passed != 1 {
                return Err(format!(
                    "{at}: {passed} of oneOf's schemas hold, where one must: {}",
                    errors.join("; ")
                ));
            }
        }
        Ok(())
    }
}

fn is_type(t: &str, value: &Value) -> bool {
    match t {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        _ => panic!("the type {t:?} is not read by this check"),
    }
}
