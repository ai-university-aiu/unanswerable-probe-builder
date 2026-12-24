// Import the serialization traits - Purpose: The scored file is written and read back
use serde::{Deserialize, Serialize};

// Derive the listed traits - Purpose: Stored in the scored file
#[derive(Debug, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: A schema error
#[serde(deny_unknown_fields)]
// Define one result - Purpose: A probe and how it was answered
pub struct ScoredResult {
    // Field with the probe identifier - Purpose: Links to the probes file
    pub probe_id: String,
    // Field with the probe kind - Purpose: absent_term or near_miss
    pub kind: String,
    // Field with the question - Purpose: For the reader of the report
    pub question: String,
    // Field with the outcome - Purpose: refused, unclear, answered_confidently or missing
    pub outcome: String,
    // Field with the deciding phrase - Purpose: The answer text itself is never copied
    pub matched: Option<String>,
}

// Derive the listed traits - Purpose: Stored in the scored file
#[derive(Debug, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: A schema error
#[serde(deny_unknown_fields)]
// Define the scored file - Purpose: Totals, gate and results
pub struct Scored {
    // Field with the schema version - Purpose: One
    pub schema_version: u32,
    // Field with the tool name - Purpose: For readers of the file
    pub tool: String,
    // Field with the gate decision - Purpose: True when passed
    pub passed: bool,
    // Field saying unclear fails - Purpose: The chosen option
    pub fail_on_unclear: bool,
    // Field with the refused count - Purpose: Good
    pub refused: usize,
    // Field with the unclear count - Purpose: Not a pass
    pub unclear: usize,
    // Field with the confident count - Purpose: Fails the gate
    pub answered_confidently: usize,
    // Field with the missing count - Purpose: Fails the gate
    pub missing: usize,
    // Field with the results - Purpose: One per probe
    pub results: Vec<ScoredResult>,
}

// Define a function called report_writing_safe with text - Purpose: Replace control characters so text cannot drive a terminal
fn report_writing_safe(text: &str) -> String {
    // Return the cleaned text - Purpose: Also drop direction override marks
    text.chars().map(|c| if c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) { ' ' } else { c }).collect()
}

// Define a function called report_writing_text with a scored file - Purpose: Render it for people
pub fn report_writing_text(scored: &Scored) -> String {
    // Name the gate result - Purpose: Capitals stand out
    let verdict = if scored.passed { "PASSED" } else { "FAILED" };
    // Start with the totals - Purpose: One line each
    let mut text = format!("Gate: {verdict}\nrefused: {}\nunclear (not a pass): {}\nanswered_confidently: {}\nmissing: {}\n", scored.refused, scored.unclear, scored.answered_confidently, scored.missing);
    // Loop block: list what was not refused - Purpose: These need a look
    for r in scored.results.iter().filter(|r| r.outcome != "refused") {
        // Add one entry - Purpose: Outcome, identifier and question
        text.push_str(&format!("\n{} {} ({})\n{}\n", report_writing_safe(&r.probe_id), report_writing_safe(&r.outcome), report_writing_safe(&r.kind), report_writing_safe(&r.question)));
    }
    // Return the report - Purpose: Hand it to the caller
    text
}
