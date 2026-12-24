// Import JSON values - Purpose: JSON documents are flattened
use serde_json::Value;
// Import the error types - Purpose: Reading can fail
use crate::error_model::{Outcome, ProbeError};
// Import the storage seam - Purpose: Files come from it
use crate::location_access::{location_access_too_large, StorageAccess};
// Import strict parsing - Purpose: Repeated keys are refused
use crate::strict_json::strict_json_parse;

// Declare the per file limit - Purpose: Eight mebibytes
pub const FILE_LIMIT: u64 = 8 * 1024 * 1024;
// Declare the total limit - Purpose: Sixty four mebibytes
pub const TOTAL_LIMIT: u64 = 64 * 1024 * 1024;
// Declare the file count limit - Purpose: Ten thousand documents
pub const COUNT_LIMIT: usize = 10_000;

// Define a document - Purpose: One readable file
pub struct Document {
    // Field with the relative path - Purpose: Shown in probes
    pub path: String,
    // Field with all content - Purpose: Indexed for absence proofs
    pub text: String,
    // Field with the prose - Purpose: Sentences are taken from it
    pub prose: String,
}

// Define the corpus - Purpose: What was read and what was not
pub struct Corpus {
    // Field with the documents - Purpose: Sorted by path
    pub documents: Vec<Document>,
    // Field with skipped names - Purpose: Listed in the output
    pub skipped: Vec<String>,
}

// Define a function called corpus_reading_flatten with a JSON value - Purpose: Collect keys and values as text and strings as prose
fn corpus_reading_flatten(value: &Value, text: &mut String, prose: &mut String) {
    // Conditional block: choose by type - Purpose: Containers recurse
    match value {
        // Arm for strings - Purpose: Both index and prose
        Value::String(s) => {
            // Add to the index text - Purpose: One per line
            text.push_str(s);
            // End the line - Purpose: Keep strings apart
            text.push('\n');
            // Add to the prose - Purpose: One paragraph per string
            prose.push_str(s);
            // End the paragraph - Purpose: Sentences never cross strings
            prose.push_str("\n\n");
        }
        // Arm for numbers and flags - Purpose: Index only
        Value::Number(_) | Value::Bool(_) => text.push_str(&format!("{value}\n")),
        // Arm for arrays - Purpose: Every item
        Value::Array(items) => items.iter().for_each(|i| corpus_reading_flatten(i, text, prose)),
        // Arm for objects - Purpose: Keys count as corpus words too
        Value::Object(map) => map.iter().for_each(|(k, v)| {
            // Add the key - Purpose: Then the value
            text.push_str(&format!("{k}\n"));
            // Recurse into the value - Purpose: Same rules
            corpus_reading_flatten(v, text, prose);
        }),
        // Arm for null - Purpose: Nothing to add
        Value::Null => {}
    }
}

// Define a function called corpus_reading_load with storage and a root - Purpose: Read every supported document within the limits
pub fn corpus_reading_load(storage: &dyn StorageAccess, root: &str) -> Outcome<Corpus> {
    // List the files - Purpose: Unreadable roots fail here
    let mut files = storage.location_access_list(root)?;
    // Sort by name - Purpose: The same order on every platform
    files.sort_by(|a, b| a.name.cmp(&b.name));
    // Start the corpus - Purpose: Filled below
    let mut corpus = Corpus { documents: Vec::new(), skipped: Vec::new() };
    // Start the running total - Purpose: Bytes read so far
    let mut total = 0u64;
    // Loop block: read each file - Purpose: Skip other kinds
    for file in files {
        // Take the ending in lower case - Purpose: It decides the format
        let ending = file.name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        // Conditional block: an unsupported ending - Purpose: List it as skipped
        if file.linked || !["txt", "md", "markdown", "json"].contains(&ending.as_str()) {
            // Record the name - Purpose: The user can see what was left out
            corpus.skipped.push(file.name);
            // Continue with the next file - Purpose: Nothing to read
            continue;
        }
        // Conditional block: a file too large - Purpose: Refuse before reading
        if file.size > FILE_LIMIT { return Err(location_access_too_large(&file.location, FILE_LIMIT)); }
        // Read the bytes - Purpose: Still capped
        let bytes = storage.location_access_read(&file.location, FILE_LIMIT)?;
        // Add to the total - Purpose: For the overall limit
        total += bytes.len() as u64;
        // Conditional block: the corpus is too large - Purpose: Refuse
        if total > TOTAL_LIMIT || corpus.documents.len() >= COUNT_LIMIT { return Err(ProbeError::Unreadable("the corpus is larger than 64 MiB or 10000 documents".to_string())); }
        // Decode the text - Purpose: Only UTF-8 is accepted
        let content = String::from_utf8(bytes).map_err(|_| ProbeError::Unreadable(format!("{} is not UTF-8 text", file.name)))?;
        // Drop a leading byte order mark - Purpose: Some editors add one
        let content = content.trim_start_matches('\u{feff}').to_string();
        // Start the text with the path - Purpose: File names count as corpus words, which only makes proofs stricter
        let (mut text, mut prose) = (format!("{}\n", file.name), String::new());
        // Conditional block: JSON or plain - Purpose: JSON is flattened
        if ending == "json" {
            // Parse strictly - Purpose: A bad document is a schema error
            let value = strict_json_parse(content.as_bytes()).map_err(|e| ProbeError::Configuration(format!("{}: {e}", file.name)))?;
            // Flatten it - Purpose: Keys, strings and numbers
            corpus_reading_flatten(&value, &mut text, &mut prose);
        // Alternative branch: handle every other case - Purpose: Cover what the tests above did not
        } else {
            // Index the whole content - Purpose: Code blocks and headings included
            text.push_str(&content);
            // Use it as prose - Purpose: Sentence extraction filters it
            prose = content;
        }
        // Keep the document - Purpose: In path order
        corpus.documents.push(Document { path: file.name, text, prose });
    }
    // Conditional block: nothing readable - Purpose: A proof over nothing means nothing
    if corpus.documents.iter().all(|d| d.prose.trim().is_empty()) { return Err(ProbeError::Configuration(format!("no readable text was found in {root}"))); }
    // Return the corpus - Purpose: Hand it to the caller
    Ok(corpus)
}
