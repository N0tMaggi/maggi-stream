//! Compares the picture texts with `packages/core`, which owns the wording.

#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::picture::PictureText;
use super::{de, en};

/// About the website only, left out here.
const WEBSITE: [&str; 2] = [
    " The website lowers it by itself if your graphics card cannot keep up.",
    " Die Website senkt den Wert selbst, wenn deine Grafikkarte nicht hinterherkommt.",
];

const SCRIPT: &str = "
const [core, help, german] = await Promise.all(
  ['enhance', 'enhance-help', 'enhance-text.de'].map((name) => import(`${FOLDER}/${name}.ts`)));
const de = german.PICTURE_TEXT_DE;
const texts = (group, control, option, preset) => ({
  groups: core.ENHANCE_GROUPS.map((g) => ({ id: g.id, ...group(g) })),
  controls: core.ENHANCE_CONTROLS.map((c) => ({
    key: c.key,
    ...control(c),
    options: (c.options ?? []).map((o) => ({ value: o.value, ...option(c, o) })),
  })),
  presets: core.BUILT_IN_PRESETS.map((p) => ({ id: p.id, ...preset(p) })),
});
console.log(JSON.stringify([
  texts(
    (g) => ({ label: g.label, help: help.GROUP_HELP[g.id] }),
    (c) => ({ label: c.label, description: c.description, help: help.ENHANCE_HELP[c.key] }),
    (c, o) => ({ label: o.label, help: help.OPTION_HELP[c.key][o.value] }),
    (p) => ({ name: p.name, description: p.description }),
  ),
  texts((g) => de.groups[g.id], (c) => de.controls[c.key],
    (c, o) => de.options[c.key][o.value], (p) => de.presets[p.id]),
]));";

fn ours(text: &PictureText) -> Value {
    let controls = text.controls.iter().map(|control| {
        let options = control.options.iter().map(
            |option| json!({ "value": option.value, "label": option.label, "help": option.help }),
        );
        json!({
            "key": control.key,
            "label": control.label,
            "description": control.description,
            "help": control.help,
            "options": options.collect::<Vec<_>>(),
        })
    });
    let groups = text
        .groups
        .iter()
        .map(|group| json!({ "id": group.id, "label": group.label, "help": group.help }));
    let presets = text.presets.iter().map(
        |preset| json!({ "id": preset.id, "name": preset.name, "description": preset.description }),
    );
    json!({
        "groups": groups.collect::<Vec<_>>(),
        "controls": controls.collect::<Vec<_>>(),
        "presets": presets.collect::<Vec<_>>(),
    })
}

#[test]
fn picture_texts_match_the_shared_wording() {
    let core = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/core/src");
    let folder = format!("file:///{}", core.display().to_string().replace('\\', "/"));
    let script = format!("const FOLDER = {};{SCRIPT}", json!(folder));
    let node = Command::new("node")
        .args(["--input-type=module", "-e", &script])
        .output();
    let Ok(output) = node else {
        eprintln!("skipped: node is not installed");
        return;
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut shared = String::from_utf8(output.stdout).unwrap();
    for sentence in WEBSITE {
        assert!(shared.contains(sentence), "no longer there: {sentence}");
        shared = shared.replace(sentence, "");
    }
    let shared: Value = serde_json::from_str(&shared).unwrap();
    compare(&ours(&en::PICTURE), &shared[0]);
    compare(&ours(&de::PICTURE), &shared[1]);
}

/// One entry at a time, so that a failure shows only what differs.
fn compare(ours: &Value, shared: &Value) {
    for section in ["groups", "controls", "presets"] {
        let entries = |texts: &Value| texts[section].as_array().unwrap().clone();
        let (ours, shared) = (entries(ours), entries(shared));
        assert_eq!(ours.len(), shared.len(), "{section}");
        for (ours, shared) in ours.iter().zip(&shared) {
            assert_eq!(ours, shared);
        }
    }
}
