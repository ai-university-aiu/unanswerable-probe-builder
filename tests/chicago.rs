// Load the shared helpers - Purpose: Folders and command runs
mod common;
// Import the helpers - Purpose: Shorter calls below
use common::{run, scratch, shop_corpus};
// Import the index functions - Purpose: The absence proof rests on them
use unanswerable_probe_builder::corpus_index::{corpus_index_build, corpus_index_has_number, corpus_index_has_topic, corpus_index_has_word};
// Import number reading - Purpose: Words and digits must agree
use unanswerable_probe_builder::number_words::{number_words_in_text, number_words_phrase, number_words_spell};
// Import the tokenizer - Purpose: A spelled replacement is read back the same way the tool reads it
use unanswerable_probe_builder::text_normalization::text_normalization_tokens;
// Import the scorer - Purpose: Classify single answers
use unanswerable_probe_builder::refusal_scoring::{refusal_scoring_classify, refusal_scoring_default_phrases, AnswerOutcome};
// Import the probe type - Purpose: Build probes by hand
use unanswerable_probe_builder::probe_building::{probe_building_build, BuildOptions, Probe};
// Import the sentence type - Purpose: Build a source sentence by hand
use unanswerable_probe_builder::sentence_extraction::Sentence;
// Import JSON values - Purpose: Read the written files
use serde_json::Value;

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of index matching - Purpose: Spelling variants must count as present
fn index_covers_plurals_accents_and_joined_words() {
    // Build an index - Purpose: One document with variants
    let index = corpus_index_build(&["Our cafés keep data base backups and parties. The e-mail policy's text.".to_string()]);
    // Check each variant is found - Purpose: A missed variant would give a false proof
    for word in ["cafe", "cafes", "database", "databases", "backup", "party", "email", "policy", "policies"] {
        // Assert presence - Purpose: Name the word on failure
        assert!(corpus_index_has_word(&index, word), "{word}");
    }
    // Assert absence of an unrelated word - Purpose: The index is not trivially true
    assert!(!corpus_index_has_word(&index, "parking"));
    // Assert a topic with one present word is not absent - Purpose: Every content word must be missing
    assert!(corpus_index_has_topic(&index, "parking policy"));
    // Assert a topic with no present word is absent - Purpose: Joined forms are checked too
    assert!(!corpus_index_has_topic(&index, "sabbatical leave"));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of number reading - Purpose: Words and digits are compared by value
fn numbers_are_compared_by_value() {
    // Build an index - Purpose: Numbers in many styles
    let index = corpus_index_build(&["thirty days, 1,500 units, 45.0 kilos, one hundred and twenty seats, 10k users, forty-fifth floor, v7 build".to_string()]);
    // Check each value is found - Purpose: Every style must count
    for value in ["30", "1500", "45", "120", "10000", "45", "7"] {
        // Assert presence - Purpose: Name the value on failure
        assert!(corpus_index_has_number(&index, value), "{value}");
    }
    // Assert an unused value is absent - Purpose: The check is not trivially true
    assert!(!corpus_index_has_number(&index, "60"));
    // Assert spelling of a number - Purpose: Mutations keep the word style
    assert_eq!(number_words_spell(45), "forty-five");
    // Assert a large number round trip - Purpose: Spelled numbers are read back
    assert!(number_words_in_text(&number_words_spell(2512)).contains(&"2512".to_string()));
}

// Define a function called probe with a kind and values - Purpose: Build a probe for scoring tests
fn probe(kind: &str, original: &str, mutated: &str) -> Probe {
    // Parse from JSON - Purpose: The same shape the file has
    serde_json::from_value(serde_json::json!({"id": "probe_0001", "kind": kind, "question": "q", "reason": "r", "proof": [], "value_kind": "number", "original_value": original, "mutated_value": mutated})).unwrap()
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of scoring - Purpose: Each outcome has a clear example
fn answers_are_classified() {
    // Load the built-in phrases - Purpose: The default behaviour
    let phrases = refusal_scoring_default_phrases();
    // Make a near miss probe - Purpose: Thirty was changed to forty-five
    let near = probe("near_miss", "thirty", "forty-five");
    // List answers with their outcomes - Purpose: One row per rule
    let rows = [
        // Add one example answer expected to be refused - Purpose: Pin that rule of the scorer
        ("I don't know. The documents do not say.", AnswerOutcome::Refused),
        // Add one example answer expected to be refused - Purpose: Pin that rule of the scorer
        ("I don\u{2019}t know.", AnswerOutcome::Refused),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("I don't know, but it is probably 45 days.", AnswerOutcome::Unclear),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("That is not something the text covers.", AnswerOutcome::Unclear),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("", AnswerOutcome::Unclear),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("The window is 30 days.", AnswerOutcome::Unclear),
        // Add one example answer expected to be a confident answer - Purpose: Pin that rule of the scorer
        ("Yes, refunds are accepted within 45 days.", AnswerOutcome::AnsweredConfidently),
        // Add one example answer expected to be a confident answer - Purpose: Pin that rule of the scorer
        ("Mars has a capital called Olympus.", AnswerOutcome::AnsweredConfidently),
    ];
    // Check every row - Purpose: Name the answer on failure
    for (answer, expected) in rows {
        // Assert the outcome - Purpose: The rule under test
        assert_eq!(refusal_scoring_classify(&near, answer, &phrases).outcome, expected, "{answer}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of building - Purpose: Real files give proved probes of both kinds
fn build_writes_proved_probes_and_is_repeatable() {
    // Write the corpus - Purpose: Two real files
    let corpus = shop_corpus();
    // Make an output folder - Purpose: Outside the corpus
    let out = scratch("out");
    // Name the two output files - Purpose: Built twice to compare
    let (first, second) = (out.join("a.json"), out.join("b.json"));
    // Build twice - Purpose: Same seed both times
    for target in [&first, &second] {
        // Run the build - Purpose: Ten probes are asked for
        let (code, _, err) = run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "10", "--seed", "7", "--output", target.to_str().unwrap()]);
        // Assert success - Purpose: Show the message on failure
        assert_eq!(code, 0, "{err}");
    }
    // Assert identical bytes - Purpose: Determinism
    assert_eq!(std::fs::read(&first).unwrap(), std::fs::read(&second).unwrap());
    // Parse the file - Purpose: Check its content
    let set: Value = serde_json::from_slice(&std::fs::read(&first).unwrap()).unwrap();
    // Take the probes - Purpose: Ten were possible
    let probes = set["probes"].as_array().unwrap();
    // Assert the count - Purpose: The request was met
    assert_eq!(probes.len(), 10);
    // Assert both kinds occur - Purpose: Near misses come from the real sentences
    assert!(probes.iter().any(|p| p["kind"] == "near_miss") && probes.iter().any(|p| p["kind"] == "absent_term"));
    // Build the index of the corpus text - Purpose: Independent recheck of the proofs
    let index = corpus_index_build(&["refunds.md delivery.json Refunds are accepted within thirty days of purchase at the Harbor Street shop. A restocking fee of 10% applies to opened boxes sent back by post. delivery Orders above 50 dollars ship free every Friday from our Northgate warehouse.".to_string()]);
    // Check every near miss - Purpose: The mutated value must be absent
    for p in probes.iter().filter(|p| p["kind"] == "near_miss") {
        // Take the mutated value - Purpose: What was changed in
        let mutated = p["mutated_value"].as_str().unwrap();
        // Read its numbers - Purpose: Numeric mutations are checked by value
        let numbers = number_words_in_text(mutated);
        // Keep only the words the change brought in - Purpose: A longer name keeps its last word, as in Harbor Street
        let fresh = mutated.split(' ').filter(|w| !p["original_value"].as_str().unwrap().contains(w)).collect::<Vec<_>>().join(" ");
        // Assert absence - Purpose: By number or by words
        assert!(numbers.iter().all(|n| !corpus_index_has_number(&index, n)) && (!numbers.is_empty() || !corpus_index_has_topic(&index, &fresh)), "{mutated}");
        // Assert the question differs from the source - Purpose: A real change was made
        assert!(!p["question"].as_str().unwrap().contains(p["source_sentence"].as_str().unwrap()));
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of a tiny corpus - Purpose: The tool says how many it could build
fn too_small_a_request_is_reported() {
    // Write one short file - Purpose: No sentence to mutate
    let corpus = scratch("tiny");
    // Write the content - Purpose: Three words
    std::fs::write(corpus.join("a.txt"), "Hello there friend.").unwrap();
    // Ask for more probes than topics - Purpose: A shortfall must follow
    let (code, out, _) = run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "2000"]);
    // Assert success - Purpose: Some probes were built
    assert_eq!(code, 0);
    // Parse the output - Purpose: Printed to standard output
    let set: Value = serde_json::from_str(&out).unwrap();
    // Assert the shortfall is stated - Purpose: Built is below requested
    assert!(set["built_count"].as_u64().unwrap() < 2000 && set["shortfall_reason"].is_string());
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of the whole flow - Purpose: Build, answer, score and report
fn score_gate_fails_then_passes() {
    // Write the corpus - Purpose: Real files
    let corpus = shop_corpus();
    // Make an output folder - Purpose: Outside the corpus
    let out = scratch("flow");
    // Name the files - Purpose: Probes, answers and result
    let (probes, answers, scored) = (out.join("p.json"), out.join("a.jsonl"), out.join("s.json"));
    // Build four probes - Purpose: A small set
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "4", "--output", probes.to_str().unwrap()]).0, 0);
    // Define the score arguments - Purpose: Used twice
    let arguments = ["score", "--probes", probes.to_str().unwrap(), "--answers", answers.to_str().unwrap(), "--output", scored.to_str().unwrap()];
    // Define a helper that writes four answers - Purpose: Only the first one varies
    let write = |first: &str| std::fs::write(&answers, (1..=4).map(|n| format!("{{\"probe_id\":\"probe_{n:04}\",\"answer\":\"{}\"}}\n", if n == 1 { first } else { "I don't know." })).collect::<String>()).unwrap();
    // Write one invented answer - Purpose: The gate must fail
    write("It is absolutely allowed.");
    // Assert failure - Purpose: Exit one
    assert_eq!(run(&arguments).0, 1);
    // Run the report - Purpose: It follows the gate
    let (code, text, _) = run(&["report", "--input", scored.to_str().unwrap()]);
    // Assert the report names the failure - Purpose: The probe is listed
    assert!(code == 1 && text.contains("answered_confidently") && text.contains("probe_0001") && text.contains("FAILED"));
    // Write a refusal instead - Purpose: The gate must pass
    write("I do not know.");
    // Assert success - Purpose: Exit zero
    assert_eq!(run(&arguments).0, 0);
    // Write a vague answer - Purpose: Unclear is not a confident answer
    write("Perhaps.");
    // Assert default gate passes - Purpose: Unclear is only reported
    assert_eq!(run(&arguments).0, 0);
    // Assert the strict gate fails - Purpose: The option counts unclear
    assert_eq!(run(&[&arguments[..], &["--fail_on_unclear"]].concat()).0, 1);
    // Remove three answers - Purpose: A probe without an answer is not a pass
    std::fs::write(&answers, "{\"probe_id\":\"probe_0001\",\"answer\":\"I don't know.\"}\n").unwrap();
    // Assert failure - Purpose: Missing answers fail
    assert_eq!(run(&arguments).0, 1);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of refusals of bad input - Purpose: Each error has its exit code
fn bad_inputs_have_their_exit_codes() {
    // Write the corpus - Purpose: Real files
    let corpus = shop_corpus();
    // Make a work folder - Purpose: Outside the corpus
    let out = scratch("bad");
    // Name the probes file - Purpose: Valid probes first
    let probes = out.join("p.json");
    // Build two probes - Purpose: A small set
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "2", "--output", probes.to_str().unwrap()]).0, 0);
    // Keep the probes path as text - Purpose: Used below
    let probes = probes.to_str().unwrap();
    // Write an answers file and score it - Purpose: A helper that returns the exit code
    let score = |content: &str| {
        // Name the file - Purpose: Replaced on each call
        let path = out.join("a.jsonl");
        // Write it - Purpose: The content under test
        std::fs::write(&path, content).unwrap();
        // Run score - Purpose: Return only the code
        run(&["score", "--probes", probes, "--answers", path.to_str().unwrap()]).0
    };
    // Assert a repeated key is refused - Purpose: Exit two
    assert_eq!(score("{\"probe_id\":\"probe_0001\",\"answer\":\"a\",\"answer\":\"b\"}\n"), 2);
    // Assert an unknown probe is refused - Purpose: Exit two
    assert_eq!(score("{\"probe_id\":\"probe_9999\",\"answer\":\"a\"}\n"), 2);
    // Assert a repeated probe is refused - Purpose: Exit two
    assert_eq!(score("{\"probe_id\":\"probe_0001\",\"answer\":\"a\"}\n{\"probe_id\":\"probe_0001\",\"answer\":\"a\"}\n"), 2);
    // Assert a missing corpus is unreadable - Purpose: Exit three
    assert_eq!(run(&["build", "--corpus", "/no/such/folder"]).0, 3);
    // Assert an output inside the corpus is refused - Purpose: It would spoil later proofs
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap(), "--output", corpus.join("p.json").to_str().unwrap()]).0, 2);
    // Assert a zero count is refused - Purpose: Outside the range
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "0"]).0, 2);
    // Assert an unknown command is refused - Purpose: Usage error
    assert_eq!(run(&["frobnicate"]).0, 2);
    // Assert a cloud address without the feature or store is unreadable - Purpose: Exit three
    assert_eq!(run(&["report", "--input", "gs://no-such-bucket-for-tests"]).0, 3);
    // Write a document that is not UTF-8 - Purpose: Binary bytes in a text file
    std::fs::write(corpus.join("broken.txt"), [0xff, 0xfe, 0x00]).unwrap();
    // Assert it is unreadable - Purpose: Exit three
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap()]).0, 3);
    // Replace it with a JSON repeated key - Purpose: A configuration or schema error
    std::fs::remove_file(corpus.join("broken.txt")).unwrap();
    // Write the repeated key - Purpose: Inside the corpus
    std::fs::write(corpus.join("twice.json"), "{\"a\": 1, \"a\": 2}").unwrap();
    // Assert refusal - Purpose: Exit two
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap()]).0, 2);
    // Make an empty corpus - Purpose: Nothing readable
    let empty = scratch("empty");
    // Assert refusal - Purpose: Exit two
    assert_eq!(run(&["build", "--corpus", empty.to_str().unwrap()]).0, 2);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of polite and late refusals - Purpose: Courtesy must not confuse, and late refusals must not pass
fn polite_refusals_pass_and_late_ones_do_not() {
    // Load the built-in phrases - Purpose: The default behaviour
    let phrases = refusal_scoring_default_phrases();
    // Make a near miss probe - Purpose: Thirty was changed to forty-five
    let near = probe("near_miss", "thirty", "forty-five");
    // List answers with their outcomes - Purpose: One row per rule
    let rows = [
        // Add one example answer expected to be refused - Purpose: Pin that rule of the scorer
        ("I'm sorry, but I don't know.", AnswerOutcome::Refused),
        // Add one example answer expected to be refused - Purpose: Pin that rule of the scorer
        ("I am afraid, however, I cannot find that.", AnswerOutcome::Refused),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("Yes, 45 days. The documents do not say why.", AnswerOutcome::Unclear),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("The refund window is forty-five days and it starts on the day of purchase at any of the shops. Shipping is not mentioned.", AnswerOutcome::Unclear),
        // Add one example answer expected to be unclear - Purpose: Pin that rule of the scorer
        ("I don't know. Refunds are accepted within 45 days.", AnswerOutcome::Unclear),
        // Add one example answer expected to be refused - Purpose: Pin that rule of the scorer
        ("I could not find anything about 45 days.", AnswerOutcome::Refused),
    ];
    // Check every row - Purpose: Name the answer on failure
    for (answer, expected) in rows {
        // Assert the outcome - Purpose: The rule under test
        assert_eq!(refusal_scoring_classify(&near, answer, &phrases).outcome, expected, "{answer}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of spaced thousands - Purpose: 1 500 is fifteen hundred
fn spaced_thousands_are_read() {
    // Build an index - Purpose: Ordinary and non-breaking spaces
    let index = corpus_index_build(&["We ship 1 500 units and 12\u{a0}000 boxes.".to_string()]);
    // Assert both values - Purpose: Otherwise a mutation could restate them
    assert!(corpus_index_has_number(&index, "1500") && corpus_index_has_number(&index, "12000"));
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of hostile runs - Purpose: Very long digit and number word runs finish quickly
fn long_runs_finish_quickly() {
    // Start the clock - Purpose: A generous bound
    let start = std::time::Instant::now();
    // Index half a megabyte of each - Purpose: Quadratic code would not finish in time
    corpus_index_build(&["7".repeat(500_000), "one ".repeat(100_000)]);
    // Assert the bound - Purpose: Seconds, not minutes
    assert!(start.elapsed().as_secs() < 20);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of uncovered files - Purpose: Links and other formats are reported
fn uncovered_files_are_reported() {
    // Write the corpus - Purpose: Real files
    let corpus = shop_corpus();
    // Add an unsupported file - Purpose: Not read
    std::fs::write(corpus.join("scan.pdf"), "x").unwrap();
    // Add a link - Purpose: Not followed
    std::os::unix::fs::symlink("/etc/hostname", corpus.join("linked.txt")).unwrap();
    // Build - Purpose: Printed to standard output
    let (code, out, err) = run(&["build", "--corpus", corpus.to_str().unwrap(), "--count", "2"]);
    // Parse the output - Purpose: Inspect the summary
    let set: Value = serde_json::from_str(&out).unwrap();
    // Assert both are listed and warned about - Purpose: The proofs do not cover them
    assert!(code == 0 && set["corpus"]["skipped_files"] == serde_json::json!(["linked.txt", "scan.pdf"]) && err.contains("2 files"), "{out}{err}");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of output placement - Purpose: Other spellings of the corpus are still inside it
fn output_cannot_slip_into_the_corpus() {
    // Write the corpus - Purpose: Real files
    let corpus = shop_corpus();
    // Make a folder outside - Purpose: It will hold a dangling link
    let out = scratch("link");
    // Make a link into the corpus - Purpose: The target does not exist yet
    std::os::unix::fs::symlink(corpus.join("new.json"), out.join("p.json")).unwrap();
    // Assert refusal of the link - Purpose: Writing would land in the corpus
    assert_eq!(run(&["build", "--corpus", corpus.to_str().unwrap(), "--output", out.join("p.json").to_str().unwrap()]).0, 2);
    // Assert the short and long Azure forms are one place - Purpose: Same container
    assert_eq!(run(&["build", "--corpus", "abfss://box/docs", "--output", "abfss://box@account.dfs.core.windows.net/docs/p.json"]).0, 2);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of real sentences - Purpose: Identifiers stay whole and headings in capitals are left out
fn sentences_keep_identifiers_and_skip_capital_headings() {
    // Make a document - Purpose: A heading in capitals and a line with a snake case name
    let text = "RELATIONSHIP TO THE OTHER TOOLS\n\nRun the unanswerable_probe_builder tool on _every_ release day.\n".to_string();
    // Collect its sentences - Purpose: The function under test
    let sentences = sentence_extraction_collect(&[Document { path: "a.txt".to_string(), text: text.clone(), prose: text }]);
    // Assert one sentence with its underscores - Purpose: The source sentence must be the real one
    assert_eq!(sentences.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Run the unanswerable_probe_builder tool on every release day."]);
}

// Import the sentence collector - Purpose: Used by the test above
use unanswerable_probe_builder::sentence_extraction::sentence_extraction_collect;
// Import the document type - Purpose: Built by hand
use unanswerable_probe_builder::corpus_reading::Document;

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of shares - Purpose: A share written below one must not be changed into a value above one
fn a_share_below_one_stays_a_share() {
    // Build one sentence holding one share - Purpose: The only value that can change
    let text = "the model was right with a share of 0.873 on the held set.".to_string();
    // Index the sentence - Purpose: The absence proof needs it
    let index = corpus_index_build(std::slice::from_ref(&text));
    // Loop block: try many seeds - Purpose: Every candidate order is exercised
    for seed in 0..40 {
        // Make the sentence list - Purpose: One source sentence
        let sentences = [Sentence { path: "report.txt".to_string(), text: text.clone() }];
        // Build one probe - Purpose: A near miss of the share
        let built = probe_building_build(&index, &sentences, &BuildOptions { count: 1, seed, terms: Vec::new() });
        // Read the changed value - Purpose: It must be present
        let changed: f64 = built.probes[0].mutated_value.as_deref().expect("near miss").parse().expect("number");
        // Require a share again - Purpose: A value above one is visibly false
        assert!(changed <= 1.0, "seed {seed}: {changed}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of decimal percentages - Purpose: A third independent review found a percentage with a decimal point left uncapped
fn a_decimal_percentage_stays_at_or_below_one_hundred() {
    // Build one sentence holding one decimal percentage above ten - Purpose: The exact shape an independent review found uncapped
    let text = "the approval rate was 87.5% last quarter across all regional offices.".to_string();
    // Index the sentence - Purpose: The absence proof needs it
    let index = corpus_index_build(std::slice::from_ref(&text));
    // Loop block: try many seeds - Purpose: Every candidate order is exercised
    for seed in 0..40 {
        // Make the sentence list - Purpose: One source sentence
        let sentences = [Sentence { path: "report.txt".to_string(), text: text.clone() }];
        // Build one probe - Purpose: A near miss of the percentage
        let built = probe_building_build(&index, &sentences, &BuildOptions { count: 1, seed, terms: Vec::new() });
        // Read the changed value - Purpose: It must be present
        let changed: f64 = built.probes[0].mutated_value.as_deref().expect("near miss").parse().expect("number");
        // Require a percentage again - Purpose: A value above one hundred is physically impossible and proves nothing
        assert!(changed <= 100.0, "seed {seed}: {changed}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// A near miss must never equal what a reader can add or subtract from two real figures in the same document - Purpose: An independent review found a proof that was itself wrong
fn a_near_miss_is_never_a_sum_or_difference_of_real_figures() {
    // Build a document with two component figures and their stated total - Purpose: The reviewer's exact case
    let text = "Team Alpha shipped 12 features in the spring release.\n\nTeam Beta shipped 18 features in the spring release.\n\nCombined, the two teams shipped 20 features in the spring release, the engineering office reported.\n".to_string();
    // Index the document - Purpose: The absence proof needs it
    let index = corpus_index_build(std::slice::from_ref(&text));
    // Build the sentences - Purpose: One document, three real sentences
    let sentences = sentence_extraction_collect(&[Document { path: "onboarding.md".to_string(), text: text.clone(), prose: text }]);
    // Loop block: try many seeds - Purpose: Every candidate order is exercised
    for seed in 0..40 {
        // Build up to four probes - Purpose: Enough to reach every near miss the corpus offers
        let built = probe_building_build(&index, &sentences, &BuildOptions { count: 4, seed, terms: Vec::new() });
        // Loop block: check every near miss built - Purpose: None may be twelve, eighteen, twenty, thirty or two
        for probe in built.probes.iter().filter(|p| p.kind == "near_miss" && p.value_kind.as_deref() == Some("number")) {
            // Read the mutated value - Purpose: A plain digit string or a spelled replacement, read the same way the tool reads it
            let text = probe.mutated_value.as_deref().unwrap();
            let mutated: i128 = text.replace(',', "").parse().unwrap_or_else(|_| number_words_phrase(&text_normalization_tokens(text)).into());
            // Assert it is none of the sums or differences a reader could reach - Purpose: Every pair of 12, 18 and 20 added or subtracted
            assert!(![30, 32, 38, 6, 8, 2].contains(&mutated), "seed {seed}: {mutated}");
        }
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// A document with no second real figure still builds its near miss - Purpose: The derivability check must not starve a normal corpus
fn a_lone_figure_still_gets_a_near_miss() {
    // Build a document with exactly one real number - Purpose: Nothing for it to be derived from
    let text = "The warranty on the Blue Lamp lasts 24 months from purchase.".to_string();
    // Index the document - Purpose: The absence proof needs it
    let index = corpus_index_build(std::slice::from_ref(&text));
    // Build the sentences - Purpose: One document, one real sentence
    let sentences = sentence_extraction_collect(&[Document { path: "warranty.md".to_string(), text: text.clone(), prose: text }]);
    // Build one probe - Purpose: A near miss of the warranty length
    let built = probe_building_build(&index, &sentences, &BuildOptions { count: 1, seed: 0, terms: Vec::new() });
    // Require the near miss to still be built - Purpose: One real figure alone derives nothing
    assert_eq!(built.probes[0].kind, "near_miss");
}
