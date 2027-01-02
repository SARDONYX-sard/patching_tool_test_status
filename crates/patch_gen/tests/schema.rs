#![cfg(test)]

use std::process::Command;

use serde_json::{Value, json};

#[test]
fn schema_describes_the_input_of_generate() {
    let output = Command::new(env!("CARGO_BIN_EXE_patch_gen")).arg("schema").output().unwrap();
    assert!(output.status.success());
    let schema: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(schema["required"], json!(["name", "code", "formats"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["formats"]["minItems"], 1);
    let item = &schema["$defs"]["Item"];
    assert_eq!(item["properties"]["type"]["default"], "play");
    assert_eq!(item["properties"]["actors"]["default"], json!(["character"]));
    assert_eq!(item["properties"]["register"]["default"], true);
    assert_eq!(item["oneOf"].as_array().unwrap().len(), 2);
    assert_eq!(schema["$defs"]["Move"]["properties"]["to"]["maxItems"], 3);
}
