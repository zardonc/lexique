use serde_json::Value;

#[test]
fn public_json_matches_independent_learning_and_sync_fixtures() {
    let mut fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/learning.json")).unwrap();
    fixtures.extend(
        serde_json::from_str::<Vec<Value>>(include_str!("fixtures/learning-host.json")).unwrap(),
    );
    fixtures.extend(
        serde_json::from_str::<Vec<Value>>(include_str!("fixtures/web-sync.json")).unwrap(),
    );
    for fixture in fixtures {
        let input = fixture["input"]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| fixture["input"].to_string());
        let output: Value = serde_json::from_slice(&lexique_core::json::execute_json(
            fixture["entry"].as_u64().unwrap() as u32,
            input.as_bytes(),
        ))
        .unwrap();
        if let Some(expected) = fixture["expected"].as_object() {
            for (pointer, value) in expected {
                if value.is_number() && output.pointer(pointer).is_some_and(Value::is_number) {
                    assert_eq!(
                        output.pointer(pointer).and_then(Value::as_f64),
                        value.as_f64(),
                        "{} {pointer}",
                        fixture["name"]
                    );
                    continue;
                }
                assert_eq!(
                    output.pointer(pointer),
                    Some(value),
                    "{} {pointer}: {output}",
                    fixture["name"]
                );
            }
        } else {
            assert!(
                output["Err"]
                    .as_str()
                    .is_some_and(|error| error.contains(fixture["error"].as_str().unwrap())),
                "{}: {output}",
                fixture["name"]
            );
        }
    }
}

#[test]
fn public_resolution_json_rejects_unknown_fields_and_invalid_content() {
    let fixtures: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/web-sync.json")).unwrap();
    let input = &fixtures
        .iter()
        .find(|fixture| fixture["name"] == "google_resolve_saved_category_branch")
        .unwrap()["input"];
    let mut unknown_field = input.clone();
    unknown_field["incoming"]["unexpected"] = serde_json::json!(true);
    let mut invalid_content = input.clone();
    invalid_content["incoming"]["operation"]["payload"]["result"]["value"]["name_key"] =
        serde_json::json!("wrong");
    for (request, error) in [
        (unknown_field, "unknown field"),
        (invalid_content, "Committed conflict category key mismatch"),
    ] {
        let output: Value = serde_json::from_slice(&lexique_core::json::execute_json(
            6,
            request.to_string().as_bytes(),
        ))
        .unwrap();
        assert!(output["Err"].as_str().unwrap().contains(error), "{output}");
    }
}
