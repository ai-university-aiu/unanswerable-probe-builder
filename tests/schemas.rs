// Load the shared helpers - Purpose: Command runs
mod common;
// Import the helpers - Purpose: Run commands on a real corpus
use common::{run, scratch, shop_corpus};
// Import JSON values - Purpose: Documents under check
use serde_json::{json, Value};

// Define a function called check with a schema name and a document - Purpose: Say whether the document fits the published schema
fn check(name: &str, document: &Value) -> bool {
    // Read the schema file - Purpose: From the schemas folder
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(format!("schemas/{name}.schema.json")).expect(name)).unwrap();
    // Return the verdict - Purpose: Draft as declared in the file
    jsonschema::validator_for(&schema).unwrap().is_valid(document)
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of the schemas - Purpose: Real outputs fit and broken ones do not
fn outputs_fit_their_schemas() {
    // Write the corpus - Purpose: Real files
    let corpus = shop_corpus();
    // Build probes - Purpose: Printed to standard output
    let (_, out, _) = run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "8"]);
    // Parse them - Purpose: For the schema
    let probes: Value = serde_json::from_str(&out).unwrap();
    // Assert they fit - Purpose: And that an empty object does not
    assert!(check("probes", &probes) && !check("probes", &json!({})));
    // Make a work folder - Purpose: For the score inputs
    let work = scratch("schema");
    // Name the files - Purpose: Probes and answers
    let (probe_file, answer_file) = (work.join("p.json"), work.join("a.jsonl"));
    // Save the probes - Purpose: As built
    std::fs::write(&probe_file, &out).unwrap();
    // Define one answer - Purpose: A refusal
    let answer = json!({"probe_id": "probe_0001", "answer": "I don't know."});
    // Save the answer log - Purpose: One line
    std::fs::write(&answer_file, format!("{answer}\n")).unwrap();
    // Score it - Purpose: Missing answers are part of the output
    let (_, scored, _) = run(&["score", "--probes", probe_file.to_str().unwrap(), "--answers", answer_file.to_str().unwrap()]);
    // Assert the scored file fits - Purpose: And the answer record too
    assert!(check("scored", &serde_json::from_str(&scored).unwrap()) && check("answer_record", &answer) && !check("answer_record", &json!({"probe_id": 1})));
    // Assert the input schemas accept examples - Purpose: Phrases and terms
    assert!(check("refusal_phrases", &json!({"refusal_phrases": ["no idea"]})) && !check("refusal_phrases", &json!({"phrases": []})) && check("terms", &json!(["night parking"])) && !check("terms", &json!([1])));
}
