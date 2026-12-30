//! Guards `contract.schema.json` against the Rust types that read the contract.
//!
//! The schema is generated from those types (`contract_schema.rs`, behind the `schema` feature) and committed, so the file and
//! the types cannot drift by hand: the tests below compare the committed file with the types, and
//! `the_committed_schema_is_what_the_generator_writes` fails when the file is stale. The package's renderer (`pkl/Config.pkl`)
//! is the producer, guarded by `scaffold-package-tests/tests/contract_schema.rs`. A change to one side that the others do not
//! follow is drift. It stays silent until a released package and a released runner meet, and then a consumer's render fails or a
//! field is read as `null`. The pull request that introduces drift fails before anything is released. `docs/contract-drift.md` is
//! the page for the whole guard.

use crate::workflow_path;
use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::contract::{
    BuiltinTools, Contract, ContractFile, Deprecation, EscapeHatch, FileClass, FileMove, LocalFile,
    Mode, Pin, Requires, SCHEMA, SUPPORTED_SCHEMA_VERSION, SecurityBuiltin, SecuritySettings,
    WorkflowRename, parse_contract,
};

fn schema() -> Value {
    serde_json::from_str(SCHEMA).expect("contract.schema.json is valid JSON")
}

fn to_value<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("the contract types serialize")
}

fn keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .expect("the value is an object")
        .keys()
        .cloned()
        .collect()
}

fn strings(value: Option<&Value>) -> BTreeSet<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|v| v.as_str().expect("a string").to_owned())
        .collect()
}

fn properties(node: &Value) -> BTreeSet<String> {
    keys(&node["properties"])
}

fn required(node: &Value) -> BTreeSet<String> {
    strings(node.get("required"))
}

/// The type name JavaScript's checks give, as `schema.rs` reports it.
fn json_type(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// A field the Rust type can leave out is optional in the schema. One it cannot leave out is required. Both are read back from a
/// serialized value, so a rename or a field added to one side alone fails, and the declared type is checked against the value.
fn assert_object(name: &str, node: &Value, full: &Value, minimal: &Value) {
    assert_eq!(
        keys(full),
        properties(node),
        "{name}: the fields the Rust type can write are not the schema's properties"
    );
    assert_eq!(
        keys(minimal),
        required(node),
        "{name}: the fields the Rust type cannot leave out are not the schema's required ones"
    );
    let declared = node["properties"].as_object().expect("an object schema");
    for (key, value) in full.as_object().expect("a serialized object") {
        let property = &declared[key];
        if let Some(expected) = property.get("type").and_then(Value::as_str) {
            assert_eq!(
                json_type(value),
                expected,
                "{name}.{key}: the schema declares a type the Rust value does not have"
            );
        } else {
            assert!(
                property.get("enum").is_some() || property.get("const").is_some(),
                "{name}.{key}: the schema declares neither a type, an enum nor a const"
            );
        }
    }
}

fn full_file() -> ContractFile {
    ContractFile {
        path: "a.txt".to_owned(),
        class: FileClass::Owned,
        mode: Mode::Executable,
        content: Some("x\n".to_owned()),
        template: Some("y\n".to_owned()),
        context: Some(Map::new()),
        remove_on_detach: Some(true),
        builtins: vec!["hk".to_owned()],
        replaced_jobs: vec!["build-test".to_owned()],
        added_jobs: vec!["extra".to_owned()],
        removed_jobs: vec!["gone".to_owned()],
    }
}

fn minimal_file() -> ContractFile {
    ContractFile {
        path: "a.txt".to_owned(),
        class: FileClass::Seed,
        mode: Mode::Regular,
        content: None,
        template: None,
        context: None,
        remove_on_detach: None,
        builtins: Vec::new(),
        replaced_jobs: Vec::new(),
        added_jobs: Vec::new(),
        removed_jobs: Vec::new(),
    }
}

fn pin() -> Pin {
    Pin {
        action: "actions/checkout".to_owned(),
        sha: "0123456789abcdef0123456789abcdef01234567".to_owned(),
        version: "v4.2.2".to_owned(),
    }
}

fn requires() -> Requires {
    Requires {
        runner: "0.0.0".to_owned(),
    }
}

fn security_builtin() -> SecurityBuiltin {
    SecurityBuiltin {
        name: "codeql".to_owned(),
        enabled: true,
    }
}

fn builtin_tools() -> BuiltinTools {
    BuiltinTools {
        name: "zizmor".to_owned(),
        commands: vec!["zizmor".to_owned()],
        actions: vec!["zizmorcore/zizmor-action".to_owned()],
        recipe: Some("analysis".to_owned()),
        switch_on: Some("set `zizmor = true` in options".to_owned()),
        hooks_only: true,
        preferred: Some("actionlint".to_owned()),
    }
}

fn local_file() -> LocalFile {
    LocalFile {
        path: ".github/scripts/own.sh".to_owned(),
        reason: "only this repository needs it".to_owned(),
    }
}

fn security_settings() -> SecuritySettings {
    SecuritySettings {
        private_vulnerability_reporting: true,
        secret_scanning: true,
        secret_scanning_push_protection: false,
        dependabot_alerts: true,
    }
}

fn bare_builtin_tools() -> BuiltinTools {
    BuiltinTools {
        name: "aislop".to_owned(),
        commands: Vec::new(),
        actions: Vec::new(),
        recipe: None,
        switch_on: None,
        hooks_only: false,
        preferred: None,
    }
}

/// A contract that sets every optional field, so serializing it shows every key the Rust types can write. It is not a *valid*
/// contract on purpose (`content` and `template` together): validity is `parse_contract`'s job, and this one measures the shape.
fn maximal() -> Contract {
    Contract {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        files: vec![full_file()],
        pins: vec![pin()],
        escape_hatch: EscapeHatch {
            uses: 1,
            constructs: 2,
        },
        package_uri: Some("package://example.invalid/pantheon@1.0.0".to_owned()),
        requires: Some(requires()),
        security_builtins: Some(vec![security_builtin()]),
        builtin_tools: Some(vec![builtin_tools()]),
        duplicate_ignore: Some(vec![workflow_path!("ai-hygiene.yml").to_owned()]),
        local_files: Some(vec![local_file()]),
        presets: Some(vec!["presets/ci.pkl".to_owned()]),
        deprecations: Some(vec![Deprecation {
            option: "backlogReadiness".to_owned(),
            instead: "set backlogGate = \"status\" instead".to_owned(),
        }]),
        moves: Some(vec![FileMove {
            from: "old.txt".to_owned(),
            to: "a.txt".to_owned(),
            since: "1.0.0".to_owned(),
            reason: "consumer config lives under .scaffold/".to_owned(),
            manual: Some("change the path your script passes".to_owned()),
        }]),
        renamed_workflows: Some(vec![WorkflowRename {
            from: "Cargo Deny".to_owned(),
            to: "Scan: cargo-deny".to_owned(),
        }]),
        security_settings: Some(security_settings()),
    }
}

/// A contract with every optional field unset: it shows exactly the fields the Rust types cannot leave out.
fn minimal() -> Contract {
    Contract {
        schema_version: SUPPORTED_SCHEMA_VERSION,
        files: Vec::new(),
        pins: Vec::new(),
        escape_hatch: EscapeHatch {
            uses: 0,
            constructs: 0,
        },
        package_uri: None,
        requires: None,
        security_builtins: None,
        builtin_tools: None,
        duplicate_ignore: None,
        local_files: None,
        presets: None,
        deprecations: None,
        moves: None,
        renamed_workflows: None,
        security_settings: None,
    }
}

#[test]
fn the_top_level_shape_is_the_rust_contract() {
    let s = schema();
    assert_object("#", &s, &to_value(&maximal()), &to_value(&minimal()));
}

#[test]
fn every_nested_object_is_the_rust_type_that_serializes_it() {
    let s = schema();
    let files = &s["properties"]["files"]["items"];
    assert_object(
        "files[]",
        files,
        &to_value(&full_file()),
        &to_value(&minimal_file()),
    );
    let pins = &s["properties"]["pins"]["items"];
    assert_object("pins[]", pins, &to_value(&pin()), &to_value(&pin()));
    let hatch = &s["properties"]["escapeHatch"];
    let empty = EscapeHatch {
        uses: 0,
        constructs: 0,
    };
    assert_object("escapeHatch", hatch, &to_value(&empty), &to_value(&empty));
    let requires_node = &s["properties"]["requires"];
    assert_object(
        "requires",
        requires_node,
        &to_value(&requires()),
        &to_value(&requires()),
    );
    let security = &s["properties"]["securityBuiltins"]["items"];
    assert_object(
        "securityBuiltins[]",
        security,
        &to_value(&security_builtin()),
        &to_value(&security_builtin()),
    );
    let tools = &s["properties"]["builtinTools"]["items"];
    assert_object(
        "builtinTools[]",
        tools,
        &to_value(&builtin_tools()),
        &to_value(&bare_builtin_tools()),
    );
    assert_object(
        "localFiles[]",
        &s["properties"]["localFiles"]["items"],
        &to_value(&local_file()),
        &to_value(&local_file()),
    );
    let settings = &s["properties"]["securitySettings"];
    assert_object(
        "securitySettings",
        settings,
        &to_value(&security_settings()),
        &to_value(&security_settings()),
    );
}

#[test]
fn the_enums_and_the_schema_version_are_the_rust_ones() {
    let s = schema();
    let classes: BTreeSet<String> = [FileClass::Owned, FileClass::Seed, FileClass::External]
        .iter()
        .map(|c| {
            serde_json::to_value(c)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let declared = strings(Some(
        &s["properties"]["files"]["items"]["properties"]["class"]["enum"],
    ));
    assert_eq!(classes, declared, "FileClass");

    let modes: BTreeSet<String> = [Mode::Regular, Mode::Executable]
        .iter()
        .map(|m| {
            serde_json::to_value(m)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let declared = strings(Some(
        &s["properties"]["files"]["items"]["properties"]["mode"]["enum"],
    ));
    assert_eq!(modes, declared, "Mode");

    assert_eq!(
        s["properties"]["schemaVersion"]["const"],
        json!(SUPPORTED_SCHEMA_VERSION),
        "SUPPORTED_SCHEMA_VERSION"
    );
}

#[test]
fn the_schema_accepts_the_document_the_rust_types_write_and_the_rust_types_read_it_back() {
    let full = to_value(&maximal());
    let problems = crate::schema::validate(&full, &schema(), "#");
    assert!(
        problems.is_empty(),
        "the schema refuses what the Rust types write: {problems:?}"
    );

    // A valid contract: a file carries content or a template, not both, and a context needs a template.
    let mut valid = maximal();
    valid.files[0].template = None;
    valid.files[0].context = None;
    let json = to_value(&valid);
    let parsed = parse_contract(&json).expect("the runner reads the document it writes");
    assert_eq!(to_value(&parsed), json);
    assert_eq!(parsed.schema_version, SUPPORTED_SCHEMA_VERSION);
}

#[test]
fn every_object_level_refuses_an_unknown_key() {
    let s = schema();
    let nodes: [(&str, &Value); 8] = [
        ("securitySettings", &s["properties"]["securitySettings"]),
        ("moves[]", &s["properties"]["moves"]["items"]),
        ("#", &s),
        ("files[]", &s["properties"]["files"]["items"]),
        ("pins[]", &s["properties"]["pins"]["items"]),
        ("escapeHatch", &s["properties"]["escapeHatch"]),
        ("requires", &s["properties"]["requires"]),
        (
            "securityBuiltins[]",
            &s["properties"]["securityBuiltins"]["items"],
        ),
    ];
    for (name, node) in nodes {
        assert_eq!(
            node["additionalProperties"],
            json!(false),
            "{name}: an object level is open, so the Rust types and the schema can drift without this test seeing it"
        );
    }
}

/// The keywords `crate::schema::validate` understands. The runner validates every contract with it, so a keyword it does not
/// know is a rule the schema declares and nothing enforces. Adding a keyword here means teaching `schema.rs` to check it first.
const SUPPORTED_KEYWORDS: &[&str] = &[
    "$schema",
    "$id",
    "title",
    "description",
    "type",
    "const",
    "enum",
    "required",
    "additionalProperties",
    "properties",
    "items",
    "pattern",
    "minLength",
    "minimum",
];

#[test]
fn the_schema_uses_only_the_keywords_the_runner_validates() {
    fn walk(node: &Value, path: &str, bad: &mut Vec<String>) {
        let Some(map) = node.as_object() else {
            return;
        };
        for (keyword, value) in map {
            match keyword.as_str() {
                "properties" => {
                    for (name, child) in value.as_object().expect("properties is an object") {
                        walk(child, &format!("{path}/properties/{name}"), bad);
                    }
                }
                "items" => walk(value, &format!("{path}/items"), bad),
                "additionalProperties" if !value.is_boolean() => {
                    bad.push(format!("{path}: additionalProperties is not a boolean"));
                }
                keyword if SUPPORTED_KEYWORDS.contains(&keyword) => {}
                other => bad.push(format!("{path}: {other}")),
            }
        }
    }
    let mut bad = Vec::new();
    walk(&schema(), "#", &mut bad);
    assert!(
        bad.is_empty(),
        "the schema uses a keyword the runner's validator ignores: {bad:?}"
    );
}

/// The committed file is what the generator writes. `contract.schema.json` is a build artifact: the generator derives it from
/// the types, and editing it by hand is the drift this guard exists to stop. The test needs the `schema` feature, which the
/// `contract-schema` hook step and the `Contract schema drift` job enable.
#[cfg(feature = "schema")]
const COMMITTED: &str = include_str!("../../../contract.schema.json");

#[cfg(feature = "schema")]
#[test]
fn the_committed_schema_is_what_the_generator_writes() {
    assert_eq!(
        COMMITTED,
        crate::contract_schema::render_pretty(),
        "contract.schema.json is stale: run `cargo run -p scaffold-core --example render-contract-schema --features schema` and commit it"
    );
}
