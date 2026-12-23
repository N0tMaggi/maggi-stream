//! Compares the Rust side with `packages/core/src/enhance.ts`.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use maggi_mpv::enhance::{EnhanceSettings, built_in_presets, controls, groups};
use serde_json::{Value, json};

#[test]
fn matches_the_typescript_contract() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/src/enhance.ts");
    let script = format!(
        "import({}).then(m => console.log(JSON.stringify({{ controls: m.ENHANCE_CONTROLS, \
         groups: m.ENHANCE_GROUPS, presets: m.BUILT_IN_PRESETS, defaults: m.DEFAULT_ENHANCE }})))",
        json!(format!(
            "file:///{}",
            core.display().to_string().replace('\\', "/")
        ))
    );
    let Ok(output) = Command::new("node").args(["-e", &script]).output() else {
        eprintln!("skipped: node is not installed");
        return;
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let contract: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        numbers(json!(EnhanceSettings::default())),
        numbers(contract["defaults"].clone())
    );

    let expected_groups: Vec<Value> = groups()
        .iter()
        .map(|(id, label)| json!({ "id": id, "label": label }))
        .collect();
    assert_eq!(json!(expected_groups), contract["groups"]);

    let wanted = contract["controls"].as_array().unwrap();
    assert_eq!(controls().len(), wanted.len());
    for (ours, theirs) in controls().iter().zip(wanted) {
        let ours = serde_json::to_value(ours).unwrap();
        for key in [
            "key",
            "group",
            "label",
            "description",
            "type",
            "min",
            "max",
            "step",
        ] {
            assert_eq!(
                numbers(ours[key].clone()),
                numbers(theirs[key].clone()),
                "{key} of {theirs}"
            );
        }
        let options: Vec<Value> = theirs["options"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|o| json!([o["value"], o["label"]]))
            .collect();
        assert_eq!(
            ours["options"].as_array().cloned().unwrap_or_default(),
            options
        );
    }

    // The TypeScript presets leave framing out. Here it keeps its default.
    let without_framing = |settings: EnhanceSettings| {
        let default = EnhanceSettings::default();
        assert_eq!(settings, settings.clone().with_framing_of(&default));
        let mut settings = json!(settings);
        settings
            .as_object_mut()
            .unwrap()
            .retain(|key, _| !["fit", "aspect", "zoom"].contains(&key.as_str()));
        settings
    };
    let presets: Vec<Value> = built_in_presets()
        .into_iter()
        .map(|p| {
            json!({ "id": p.id, "name": p.name, "description": p.description,
                    "builtIn": true, "settings": without_framing(p.settings) })
        })
        .collect();
    assert_eq!(
        numbers(json!(presets)),
        numbers(contract["presets"].clone())
    );
}

/// JavaScript prints 1.0 as 1, so all numbers are compared as floats.
fn numbers(value: Value) -> Value {
    match value {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(list) => list.into_iter().map(numbers).collect(),
        Value::Object(map) => map.into_iter().map(|(k, v)| (k, numbers(v))).collect(),
        other => other,
    }
}
