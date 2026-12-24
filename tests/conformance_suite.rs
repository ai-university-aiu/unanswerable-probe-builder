// Load the shared helpers - Purpose: Command runs
mod common;
// Import the helper - Purpose: Run one command
use common::run;
// Import JSON values - Purpose: The case list
use serde_json::Value;

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the conformance test - Purpose: Every recorded case must give its exit code and exact output bytes
fn every_recorded_case_matches() {
    // Read the case list - Purpose: Arguments, code and expected file
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string("conformance/cases.json").expect("conformance/cases.json")).unwrap();
    // Assert the suite is not empty - Purpose: An empty list would prove nothing
    assert!(cases.len() >= 6);
    // Loop block: run each case - Purpose: Paths are relative to the repository root
    for case in &cases {
        // Take the arguments - Purpose: As text
        let arguments: Vec<&str> = case["arguments"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
        // Run the command - Purpose: Real local files
        let (code, out, _) = run(&arguments);
        // Assert the exit code - Purpose: Name the case
        assert_eq!(code as i64, case["exit_code"].as_i64().unwrap(), "{}", case["name"]);
        // Conditional block: the case records output - Purpose: Compare exactly
        if let Some(path) = case["expected_output"].as_str() {
            // Assert identical bytes - Purpose: Any change is visible
            assert_eq!(out, std::fs::read_to_string(path).unwrap(), "{}", case["name"]);
        }
    }
}
