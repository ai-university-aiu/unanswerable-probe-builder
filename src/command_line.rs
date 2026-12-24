// Import the ordered map - Purpose: Answers by probe identifier
use std::collections::BTreeMap;
// Import the path type - Purpose: Compare local paths
use std::path::Path;
// Import the argument parser - Purpose: Standard options and help
use clap::{Parser, Subcommand};
// Import serialization - Purpose: Output files
use serde::Serialize;
// Import the index - Purpose: Proves absence
use crate::corpus_index::{corpus_index_build, corpus_index_digest};
// Import corpus reading - Purpose: Loads documents
use crate::corpus_reading::corpus_reading_load;
// Import the error types - Purpose: Map to exit codes
use crate::error_model::{error_model_exit_code, error_model_message, Outcome, ProbeError};
// Import the storage seam - Purpose: All files pass through it
use crate::location_access::{location_access_is_cloud, StorageAccess};
// Import probe building - Purpose: The build command
use crate::probe_building::{probe_building_build, BuildOptions, Probe};
// Import scoring - Purpose: The score command
use crate::refusal_scoring::{refusal_scoring_classify, refusal_scoring_default_phrases, AnswerOutcome, Phrases};
// Import reporting - Purpose: The report command
use crate::report_writing::{report_writing_text, Scored, ScoredResult};
// Import sentence extraction - Purpose: Source of near misses
use crate::sentence_extraction::sentence_extraction_collect;
// Import strict parsing - Purpose: Repeated keys are refused
use crate::strict_json::strict_json_parse;

// Declare the limit for input files - Purpose: Sixteen mebibytes
const INPUT_LIMIT: u64 = 16 * 1024 * 1024;
// Declare the normalization rules - Purpose: Written into every probes file
const RULES: [&str; 5] = ["lower case, accents and apostrophes removed", "plural forms match singular forms", "neighbouring words also match joined", "numbers match by value in digits or English words, with k, m, b and multiplier words", "file names count as corpus text"];

// Derive the parser - Purpose: Arguments become this structure
#[derive(Parser)]
// Name the program - Purpose: Shown in help
#[command(name = "unanswerable_probe_builder", version, about = "Test questions your documents provably cannot answer")]
// Define the arguments - Purpose: One subcommand
struct Arguments {
    // Mark the subcommand - Purpose: Required
    #[command(subcommand)]
    // Field with the command - Purpose: build, score or report
    command: Command,
}

// Derive the subcommands - Purpose: Three of them
#[derive(Subcommand)]
// Define the commands - Purpose: With their options
enum Command {
    // Variant for building - Purpose: Corpus in, probes out
    Build {
        // Mark a long option - Purpose: Required folder
        #[arg(long)]
        // Field with the corpus - Purpose: Folder or cloud prefix
        corpus: String,
        // Mark a long option - Purpose: Defaults to fifty
        #[arg(long, default_value_t = 50)]
        // Field with the count - Purpose: One to two thousand
        count: usize,
        // Mark a long option - Purpose: Defaults to zero
        #[arg(long, default_value_t = 0)]
        // Field with the seed - Purpose: Fixes all choices
        seed: u64,
        // Mark a long option - Purpose: Optional
        #[arg(long)]
        // Field with the terms file - Purpose: A JSON list of topics
        terms: Option<String>,
        // Mark a long option - Purpose: Optional
        #[arg(long)]
        // Field with the output - Purpose: Standard output without it
        output: Option<String>,
    },
    // Variant for scoring - Purpose: Probes and answers in, results out
    Score {
        // Mark a long option - Purpose: Required
        #[arg(long)]
        // Field with the probes file - Purpose: From build
        probes: String,
        // Mark a long option - Purpose: Required
        #[arg(long)]
        // Field with the answers file - Purpose: One JSON object per line
        answers: String,
        // Mark a long option - Purpose: Optional
        #[arg(long)]
        // Field with the phrases file - Purpose: Built-in lists without it
        phrases: Option<String>,
        // Mark a long option - Purpose: Optional
        #[arg(long)]
        // Field with the output - Purpose: Standard output without it
        output: Option<String>,
        // Mark a long option with underscores - Purpose: Whole words
        #[arg(long = "fail_on_unclear")]
        // Field with the strict switch - Purpose: Unclear fails too
        fail_on_unclear: bool,
    },
    // Variant for reporting - Purpose: Print a scored file
    Report {
        // Mark a long option - Purpose: Required
        #[arg(long)]
        // Field with the scored file - Purpose: From score
        input: String,
        // Mark a long option - Purpose: Text or JSON
        #[arg(long, default_value = "text", value_parser = ["text", "json"])]
        // Field with the format - Purpose: text or json
        format: String,
    },
}

// Derive serialization - Purpose: Part of the probes file
#[derive(Serialize)]
// Define the corpus summary - Purpose: What the proofs were made against
struct CorpusSummary {
    // Field with the document names - Purpose: Read and indexed
    documents: Vec<String>,
    // Field with skipped names - Purpose: Not indexed
    skipped_files: Vec<String>,
    // Field with the index digest - Purpose: Changes when the content changes
    index_digest: String,
}

// Derive serialization - Purpose: The probes file
#[derive(Serialize)]
// Define the probes file - Purpose: Summary and probes
struct ProbeFile {
    // Field with the schema version - Purpose: One
    schema_version: u32,
    // Field with the tool name - Purpose: For readers
    tool: &'static str,
    // Field with the tool version - Purpose: For readers
    tool_version: &'static str,
    // Field with the seed - Purpose: To repeat the run
    seed: u64,
    // Field with the wanted count - Purpose: As asked
    requested_count: usize,
    // Field with the built count - Purpose: As achieved
    built_count: usize,
    // Field with the shortfall reason - Purpose: Null when met
    shortfall_reason: Option<String>,
    // Field with the rules - Purpose: How words were compared
    normalization_rules: [&'static str; 5],
    // Field with the corpus summary - Purpose: Evidence
    corpus: CorpusSummary,
    // Field with the probes - Purpose: The questions
    probes: Vec<Probe>,
}

// Define a function called command_line_json with a value - Purpose: Write pretty JSON with a final newline
fn command_line_json<T: Serialize>(value: &T) -> Outcome<String> {
    // Return the text - Purpose: Failure here is a bug
    serde_json::to_string_pretty(value).map(|t| t + "\n").map_err(|e| ProbeError::Internal(e.to_string()))
}

// Define a function called command_line_emit with an output choice - Purpose: Write to the location or to standard output
fn command_line_emit(storage: &dyn StorageAccess, output: &Option<String>, text: String, out: &mut String) -> Outcome<()> {
    // Conditional block: a location or the screen - Purpose: The option decides
    match output {
        // Arm for a location - Purpose: Through the storage seam
        Some(location) => storage.location_access_write(location, text.as_bytes()),
        // Arm for standard output - Purpose: Append to the buffer
        None => {
            // Append the text - Purpose: Printed by the program
            out.push_str(&text);
            // Report success - Purpose: Nothing can fail here
            Ok(())
        }
    }
}

// Define a function called command_line_resolve with a local path - Purpose: Resolve links as far as the path exists
fn command_line_resolve(location: &str) -> std::path::PathBuf {
    // Take the path - Purpose: Relative paths start here
    let path = Path::new(if location.is_empty() { "." } else { location });
    // Conditional block: the path exists - Purpose: Resolve it fully
    if let Ok(full) = path.canonicalize() { return full; }
    // Resolve the parent and keep the name - Purpose: For a file not yet written
    match (path.parent(), path.file_name()) {
        // Arm for a parent and name - Purpose: Recurse on the parent
        (Some(parent), Some(name)) => command_line_resolve(&parent.to_string_lossy()).join(name),
        // Arm for anything else - Purpose: Use it as given
        _ => path.to_path_buf(),
    }
}

// Define a function called command_line_cloud_form with an address - Purpose: Write equal Azure spellings one way
fn command_line_cloud_form(address: &str) -> String {
    // Split the scheme from the rest - Purpose: Local paths pass unchanged
    let (scheme, rest) = address.split_once("://").unwrap_or(("", address));
    // Split the container from the path - Purpose: At the first slash
    let (container, path) = rest.split_once('/').unwrap_or((rest, ""));
    // Drop the account part - Purpose: container@account names the same container
    let container = container.split('@').next().unwrap_or(container);
    // Keep only filled segments - Purpose: Doubled and trailing slashes change nothing
    let segments: String = path.split('/').filter(|s| !s.is_empty()).map(|s| format!("{s}/")).collect();
    // Return the one spelling - Purpose: Ends with a slash for the prefix test
    format!("{scheme}://{container}/{segments}")
}

// Define a function called command_line_inside with an output and a root - Purpose: True when the output would land in the corpus
fn command_line_inside(output: &str, root: &str) -> bool {
    // Conditional block: cloud addresses compare as text - Purpose: Segment by segment
    if location_access_is_cloud(root) || location_access_is_cloud(output) {
        // Return the prefix test on one spelling - Purpose: With a separator so that docs2 is not inside docs
        return command_line_cloud_form(output).starts_with(&command_line_cloud_form(root));
    }
    // Conditional block: a link that leads nowhere yet - Purpose: Writing it could create a file anywhere
    if Path::new(output).symlink_metadata().is_ok_and(|m| m.is_symlink()) && !Path::new(output).exists() { return true; }
    // Return the resolved prefix test - Purpose: Links and dots cannot hide the place
    command_line_resolve(output).starts_with(command_line_resolve(root))
}

// Define a function called command_line_read_json with a location - Purpose: Read and strictly parse one input
fn command_line_read_json<T: serde::de::DeserializeOwned>(storage: &dyn StorageAccess, location: &str) -> Outcome<T> {
    // Read the bytes - Purpose: Within the limit
    let bytes = storage.location_access_read(location, INPUT_LIMIT)?;
    // Parse and convert - Purpose: Any mismatch is a schema error
    strict_json_parse(&bytes).and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string())).map_err(|e| ProbeError::Configuration(format!("{location}: {e}")))
}

// Derive deserialization - Purpose: Read the probes file for scoring
#[derive(serde::Deserialize)]
// Define the part of the probes file that scoring needs - Purpose: Other fields are informative
struct ProbesInput {
    // Field with the schema version - Purpose: Must be one
    schema_version: u32,
    // Field with the probes - Purpose: Checked strictly
    probes: Vec<Probe>,
}

// Derive deserialization - Purpose: One line of the answer log
#[derive(serde::Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field is a schema error
#[serde(deny_unknown_fields)]
// Define an answer record - Purpose: Probe and answer text
struct AnswerRecord {
    // Field with the identifier - Purpose: From the probes file
    probe_id: String,
    // Field with the answer - Purpose: What the assistant said
    answer: String,
}

// Define a function called command_line_answers with a location - Purpose: Read the answer log line by line
fn command_line_answers(storage: &dyn StorageAccess, location: &str) -> Outcome<BTreeMap<String, String>> {
    // Read the bytes - Purpose: Within the limit
    let bytes = storage.location_access_read(location, INPUT_LIMIT)?;
    // Decode the text - Purpose: Only UTF-8
    let text = String::from_utf8(bytes).map_err(|_| ProbeError::Unreadable(format!("{location} is not UTF-8 text")))?;
    // Start the map - Purpose: Filled below
    let mut answers = BTreeMap::new();
    // Loop block: read each line - Purpose: Blank lines are ignored
    for (number, line) in text.trim_start_matches('\u{feff}').lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        // Define the failure wording - Purpose: Name the line
        let fail = |e: String| ProbeError::Configuration(format!("{location} line {}: {e}", number + 1));
        // Parse the line strictly - Purpose: One object
        let record: AnswerRecord = strict_json_parse(line.as_bytes()).and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string())).map_err(fail)?;
        // Conditional block: an identifier twice - Purpose: Which one counts is unknown
        if answers.insert(record.probe_id, record.answer).is_some() { return Err(fail("the probe_id appears twice".to_string())); }
    }
    // Return the answers - Purpose: Hand them to scoring
    Ok(answers)
}

// Define a function called command_line_build with its options - Purpose: Read, index, build and write
fn command_line_build(storage: &dyn StorageAccess, corpus: &str, count: usize, seed: u64, terms: Option<String>, output: Option<String>, streams: (&mut String, &mut String)) -> Outcome<i32> {
    // Take the two output buffers - Purpose: Results go to one and warnings to the other
    let (out, err) = streams;
    // Conditional block: the count range - Purpose: Keeps files reviewable
    if !(1..=2000).contains(&count) { return Err(ProbeError::Configuration("--count must lie between 1 and 2000".to_string())); }
    // Conditional block: output inside the corpus - Purpose: It would make absent words present next time
    if output.as_deref().is_some_and(|o| command_line_inside(o, corpus)) { return Err(ProbeError::Configuration("--output must not be inside the corpus".to_string())); }
    // Read the extra topics - Purpose: A JSON list of strings
    let terms: Vec<String> = match &terms { Some(location) => command_line_read_json(storage, location)?, None => Vec::new() };
    // Conditional block: bound the topics - Purpose: Short printable phrases only
    if terms.len() > 2000 || terms.iter().any(|t| t.len() > 100 || t.chars().any(char::is_control)) { return Err(ProbeError::Configuration("--terms allows at most 2000 entries of at most 100 printable characters".to_string())); }
    // Load the corpus - Purpose: Within the limits
    let loaded = corpus_reading_load(storage, corpus)?;
    // Take the texts - Purpose: For indexing
    let texts: Vec<String> = loaded.documents.iter().map(|d| d.text.clone()).collect();
    // Build the index - Purpose: The source of every proof
    let index = corpus_index_build(&texts);
    // Collect the sentences - Purpose: For near misses
    let sentences = sentence_extraction_collect(&loaded.documents);
    // Build the probes - Purpose: Proved and seeded
    let built = probe_building_build(&index, &sentences, &BuildOptions { count, seed, terms });
    // Conditional block: warn about uncovered files - Purpose: The proofs say nothing about them
    if !loaded.skipped.is_empty() { err.push_str(&format!("warning: {} files were skipped and are not covered by any proof\n", loaded.skipped.len())); }
    // Summarize the corpus - Purpose: Evidence for the reader
    let summary = CorpusSummary { documents: loaded.documents.into_iter().map(|d| d.path).collect(), skipped_files: loaded.skipped, index_digest: corpus_index_digest(&index) };
    // Count the probes - Purpose: Reported twice
    let built_count = built.probes.len();
    // Conditional block: tell about a shortfall - Purpose: On standard error
    if let Some(reason) = &built.shortfall_reason { err.push_str(&format!("built {built_count} of {count} probes: {reason}\n")); }
    // Assemble the file - Purpose: All fields
    let file = ProbeFile { schema_version: 1, tool: "unanswerable_probe_builder", tool_version: env!("CARGO_PKG_VERSION"), seed, requested_count: count, built_count, shortfall_reason: built.shortfall_reason, normalization_rules: RULES, corpus: summary, probes: built.probes };
    // Write it - Purpose: Location or screen
    command_line_emit(storage, &output, command_line_json(&file)?, out)?;
    // Return the code - Purpose: No probe at all is a finding
    Ok(if built_count == 0 { 1 } else { 0 })
}

// Define a function called command_line_score with its options - Purpose: Classify every probe and apply the gate
fn command_line_score(storage: &dyn StorageAccess, probes: &str, answers: &str, phrases: Option<String>, output: Option<String>, strict: bool, out: &mut String) -> Outcome<i32> {
    // Conditional block: never overwrite an input - Purpose: A slip would destroy evidence
    if output.as_deref().is_some_and(|o| [Some(probes), Some(answers), phrases.as_deref()].into_iter().flatten().any(|i| command_line_inside(o, i))) { return Err(ProbeError::Configuration("--output must not be one of the inputs".to_string())); }
    // Read the probes - Purpose: Strictly
    let input: ProbesInput = command_line_read_json(storage, probes)?;
    // Check the identifiers - Purpose: Each must be distinct
    let identifiers: std::collections::BTreeSet<&str> = input.probes.iter().map(|p| p.id.as_str()).collect();
    // Conditional block: wrong version, no probes or repeats - Purpose: An empty gate must not pass
    if input.schema_version != 1 || input.probes.is_empty() || identifiers.len() != input.probes.len() { return Err(ProbeError::Configuration(format!("{probes}: needs schema_version 1 and at least one probe, each with its own id"))); }
    // Read the phrases - Purpose: File or built-in
    let phrases: Phrases = match &phrases { Some(location) => command_line_read_json(storage, location)?, None => refusal_scoring_default_phrases() };
    // Read the answers - Purpose: By identifier
    let answers = command_line_answers(storage, answers)?;
    // Conditional block: an answer for no probe - Purpose: Probably the wrong file
    if let Some(unknown) = answers.keys().find(|k| !identifiers.contains(k.as_str())) { return Err(ProbeError::Configuration(format!("the answers name an unknown probe_id {}", unknown.escape_debug()))); }
    // Classify each probe - Purpose: Missing answers are marked
    let results: Vec<ScoredResult> = input.probes.iter().map(|probe| {
        // Score the answer when there is one - Purpose: Name the outcome
        let (outcome, matched) = match answers.get(&probe.id).map(|a| refusal_scoring_classify(probe, a, &phrases)) {
            // Arm for no answer - Purpose: Missing
            None => ("missing", None),
            // Arm for a classification - Purpose: One of three names
            Some(c) => (match c.outcome { AnswerOutcome::Refused => "refused", AnswerOutcome::Unclear => "unclear", AnswerOutcome::AnsweredConfidently => "answered_confidently" }, c.matched),
        };
        // Return the result - Purpose: Without the answer text
        ScoredResult { probe_id: probe.id.clone(), kind: probe.kind.clone(), question: probe.question.clone(), outcome: outcome.to_string(), matched }
    // Close the step and gather the items - Purpose: Finish the list built above
    }).collect();
    // Define counting by outcome - Purpose: Used for the totals
    let count = |name: &str| results.iter().filter(|r| r.outcome == name).count();
    // Count the four outcomes - Purpose: Totals
    let (refused, unclear, confident, missing) = (count("refused"), count("unclear"), count("answered_confidently"), count("missing"));
    // Decide the gate - Purpose: Confident or missing fail, unclear only when asked
    let passed = confident == 0 && missing == 0 && !(strict && unclear > 0);
    // Assemble the file - Purpose: All fields
    let scored = Scored { schema_version: 1, tool: "unanswerable_probe_builder".to_string(), passed, fail_on_unclear: strict, refused, unclear, answered_confidently: confident, missing, results };
    // Write it - Purpose: Location or screen
    command_line_emit(storage, &output, command_line_json(&scored)?, out)?;
    // Return the gate code - Purpose: Zero passed, one failed
    Ok(if passed { 0 } else { 1 })
}

// Define a function called command_line_report with its options - Purpose: Print a scored file and repeat its gate
fn command_line_report(storage: &dyn StorageAccess, input: &str, format: &str, out: &mut String) -> Outcome<i32> {
    // Read the file - Purpose: Strictly
    let scored: Scored = command_line_read_json(storage, input)?;
    // Recheck the gate from the results - Purpose: An edited flag must not pass
    let failing = scored.results.iter().any(|r| !(r.outcome == "refused" || (r.outcome == "unclear" && !scored.fail_on_unclear)));
    // Conditional block: the flag disagrees with the results - Purpose: The file was changed
    if scored.schema_version != 1 || scored.results.is_empty() || scored.passed == failing { return Err(ProbeError::Configuration(format!("{input}: the gate does not agree with the results"))); }
    // Append the chosen form - Purpose: Text or JSON
    out.push_str(&if format == "json" { command_line_json(&scored)? } else { report_writing_text(&scored) });
    // Return the gate code - Purpose: Zero passed, one failed
    Ok(if scored.passed { 0 } else { 1 })
}

// Define a function called command_line_run with arguments and storage - Purpose: Parse, dispatch and turn errors into exit codes
pub fn command_line_run(arguments: &[String], storage: &dyn StorageAccess, out: &mut String, err: &mut String) -> i32 {
    // Parse with the program name in front - Purpose: The parser expects it
    let parsed = Arguments::try_parse_from(std::iter::once("unanswerable_probe_builder".to_string()).chain(arguments.iter().cloned()));
    // Conditional block: handle help and usage errors - Purpose: Help succeeds, mistakes exit two
    let command = match parsed {
        // Arm for a good line - Purpose: Take the command
        Ok(a) => a.command,
        // Arm for help, version or mistakes - Purpose: Print what the parser says
        Err(e) => {
            // Choose the stream and code - Purpose: By the parser verdict
            if e.use_stderr() { err.push_str(&e.to_string()); } else { out.push_str(&e.to_string()); }
            // Return zero or two - Purpose: Never another code
            return if e.use_stderr() { 2 } else { 0 };
        }
    };
    // Run the command - Purpose: One arm each
    let result = match command {
        // Arm for build - Purpose: Pass the options
        Command::Build { corpus, count, seed, terms, output } => command_line_build(storage, &corpus, count, seed, terms, output, (out, err)),
        // Arm for score - Purpose: Pass the options
        Command::Score { probes, answers, phrases, output, fail_on_unclear } => command_line_score(storage, &probes, &answers, phrases, output, fail_on_unclear, out),
        // Arm for report - Purpose: Pass the options
        Command::Report { input, format } => command_line_report(storage, &input, &format, out),
    };
    // Turn the result into a code - Purpose: Errors are printed once
    result.unwrap_or_else(|error| {
        // Print the message - Purpose: On standard error
        err.push_str(&format!("error: {}\n", error_model_message(&error).replace(|c: char| c.is_control(), " ")));
        // Return the matching code - Purpose: Two, three or four
        error_model_exit_code(&error)
    })
}
