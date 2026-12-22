//! Generates `contract.schema.json` from the contract types in `contract.rs`.
//!
//! The schema is not hand-written: `crates/scaffold-core/examples/render-contract-schema.rs` writes it from the `serde` types,
//! and `contract_drift.the_committed_schema_is_what_the_generator_writes` fails when the committed file is not what that
//! generator writes. The shipped runner still reads the committed file (it is the published declaration), so the generator is
//! behind the `schema` feature and is not compiled into a release binary. `docs/contract-drift.md` is the page.

use serde_json::{Map, Value, json};

use crate::contract::SUPPORTED_SCHEMA_VERSION;

/// The pattern the schema uses for a Preset path.
const PRESET_PATTERN: &str =
    r"^(\.scaffold/)?presets/([A-Za-z0-9_-][A-Za-z0-9_.-]*/)*[A-Za-z0-9_-][A-Za-z0-9_.-]*\.pkl$";

/// The schema as the Rust types describe it, with the constraints a `serde` derive cannot express.
///
/// # Panics
///
/// Panics if the generated schema cannot be serialised to JSON, which cannot happen for these types.
pub fn render() -> Value {
    let settings = schemars::generate::SchemaSettings::draft2020_12().with(|settings| {
        // The in-house validator in `schema.rs` has no `$ref`/`$defs`: every nested object is inline.
        settings.inline_subschemas = true;
    });
    let schema = settings
        .into_generator()
        .into_root_schema_for::<crate::contract::Contract>();
    let mut schema = serde_json::to_value(schema).expect("a generated schema is JSON");
    normalise(&mut schema);
    refine(&mut schema);
    root(&mut schema);
    schema
}

/// `render`, formatted the way `contract.schema.json` is committed.
///
/// # Panics
///
/// Panics if the generated schema cannot be serialised to JSON, which cannot happen for these types.
pub fn render_pretty() -> String {
    let mut text = serde_json::to_string_pretty(&render()).expect("a generated schema is JSON");
    text.push('\n');
    text
}

/// The first of an optional field is omitted by `serde`, never written as `null`, so its type is the plain one. `format` is a
/// hint the in-house validator does not read, and a keyword it ignores is a rule nothing enforces (`docs/contract-drift.md`).
fn normalise(value: &mut Value) {
    let Some(map) = value.as_object_mut() else {
        return;
    };
    map.remove("format");
    let types = map.get("type").and_then(Value::as_array).cloned();
    if let Some(types) = types {
        let non_null: Vec<Value> = types
            .into_iter()
            .filter(|t| t.as_str() != Some("null"))
            .collect();
        match non_null.len() {
            0 => {
                map.remove("type");
            }
            1 => {
                map.insert("type".to_owned(), non_null.into_iter().next().unwrap());
            }
            _ => {
                map.insert("type".to_owned(), Value::Array(non_null));
            }
        }
    }
    if let Some(Value::Object(properties)) = map.get_mut("properties") {
        for child in properties.values_mut() {
            normalise(child);
        }
    }
    if let Some(items) = map.get_mut("items") {
        normalise(items);
    }
    if let Some(additional) = map.get_mut("additionalProperties") {
        normalise(additional);
    }
}

/// The constraints a derive cannot read from `String`, `u32` and the two small enums.
fn refine(schema: &mut Value) {
    *at(schema, &["properties", "schemaVersion"]) = json!({ "const": SUPPORTED_SCHEMA_VERSION });

    for path in [
        &["properties", "packageUri"][..],
        &["properties", "files", "items", "properties", "path"][..],
        &["properties", "pins", "items", "properties", "action"][..],
        &["properties", "pins", "items", "properties", "version"][..],
        &["properties", "requires", "properties", "runner"][..],
        &[
            "properties",
            "securityBuiltins",
            "items",
            "properties",
            "name",
        ][..],
        &["properties", "builtinTools", "items", "properties", "name"][..],
    ] {
        at(schema, path)["minLength"] = json!(1);
    }

    at(
        schema,
        &["properties", "pins", "items", "properties", "sha"],
    )["pattern"] = json!("^[0-9a-f]{40}$");
    at(schema, &["properties", "presets", "items"])["pattern"] = json!(PRESET_PATTERN);
}

/// The published header. `schemars` titles the root after the type; the schema keeps the repository's own name and address.
fn root(schema: &mut Value) {
    let object = schema.as_object_mut().expect("the root is an object");
    let required = object.remove("required").unwrap_or_else(|| json!([]));
    let properties = object
        .remove("properties")
        .expect("the root has properties");
    let mut root = Map::new();
    root.insert(
        "$id".to_owned(),
        json!("https://github.com/pantheon-org/pantheon-scaffold/contract.schema.json"),
    );
    root.insert(
        "$schema".to_owned(),
        json!("https://json-schema.org/draft/2020-12/schema"),
    );
    root.insert("title".to_owned(), json!("pantheon-scaffold contract"));
    root.insert(
        "description".to_owned(),
        json!(
            "The one JSON document the pkl package renders and the runner reads (decision 44 of the plan). Generated from the contract \
             types in crates/scaffold-core/src/contract.rs; do not edit it by hand."
        ),
    );
    root.insert("type".to_owned(), json!("object"));
    root.insert("additionalProperties".to_owned(), json!(false));
    root.insert("required".to_owned(), required);
    root.insert("properties".to_owned(), properties);
    *schema = Value::Object(root);
}

fn at<'a>(value: &'a mut Value, path: &[&str]) -> &'a mut Value {
    let mut current = value;
    for key in path {
        current = &mut current[*key];
    }
    current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_that_is_only_null_loses_its_type() {
        let mut schema = json!({ "type": ["null"] });
        normalise(&mut schema);
        assert!(schema.get("type").is_none());
    }

    #[test]
    fn a_nullable_type_keeps_the_real_one() {
        let mut schema = json!({ "type": ["string", "null"] });
        normalise(&mut schema);
        assert_eq!(schema["type"], json!("string"));
    }

    #[test]
    fn a_type_list_without_null_keeps_its_list() {
        let mut schema = json!({ "type": ["string", "integer"] });
        normalise(&mut schema);
        assert_eq!(schema["type"], json!(["string", "integer"]));
    }

    #[test]
    fn format_is_removed_and_nested_schemas_are_normalised() {
        let mut schema = json!({
            "type": "object",
            "properties": {
                "a": { "type": ["string", "null"], "format": "uint32" },
                "b": {
                    "type": "array",
                    "items": { "type": ["integer", "null"], "format": "uint64" }
                }
            },
            "additionalProperties": { "type": ["boolean", "null"], "format": "x" }
        });
        normalise(&mut schema);
        assert!(schema["properties"]["a"].get("format").is_none());
        assert_eq!(schema["properties"]["a"]["type"], json!("string"));
        assert_eq!(schema["properties"]["b"]["items"]["type"], json!("integer"));
        assert_eq!(schema["additionalProperties"]["type"], json!("boolean"));
    }
}
