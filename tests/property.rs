// Import the property test tools - Purpose: Many random inputs
use proptest::prelude::*;
// Import the index - Purpose: The proof under test
use unanswerable_probe_builder::corpus_index::{corpus_index_build, corpus_index_has_number, corpus_index_has_topic};
// Import number functions - Purpose: Spelling and reading
use unanswerable_probe_builder::number_words::{number_words_in_text, number_words_spell};
// Import building - Purpose: Probes from random sentences
use unanswerable_probe_builder::probe_building::{probe_building_build, BuildOptions};
// Import the sentence type - Purpose: Built by hand
use unanswerable_probe_builder::sentence_extraction::Sentence;
// Import the scorer - Purpose: It must never panic
use unanswerable_probe_builder::refusal_scoring::{refusal_scoring_classify, refusal_scoring_default_phrases};

// Declare the property tests - Purpose: Each runs many cases
proptest! {
    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define a property of spelling - Purpose: Every spelled number reads back as itself
    fn spelled_numbers_read_back(value in 0u64..1_000_000) {
        // Assert the round trip - Purpose: The index depends on it
        prop_assert!(number_words_in_text(&number_words_spell(value)).contains(&value.to_string()));
    }

    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define a property of near misses and topics - Purpose: No proved absent value is ever in the corpus
    fn mutated_values_are_absent(first in 0u64..3000, second in 0u64..3000, seed in any::<u64>()) {
        // Build a sentence with two numbers - Purpose: One in digits and one in words
        let text = format!("The clerk at Elm Court keeps {first} folders for {} days each week.", number_words_spell(second));
        // Build the index - Purpose: The corpus is that sentence
        let index = corpus_index_build(std::slice::from_ref(&text));
        // Build probes - Purpose: Mixed kinds
        let built = probe_building_build(&index, &[Sentence { path: "a.txt".to_string(), text }], &BuildOptions { count: 6, seed, terms: Vec::new() });
        // Check every probe - Purpose: The proof must hold
        for probe in &built.probes {
            // Check every looked up entry - Purpose: Numbers by value and words by topic
            for looked_up in &probe.proof {
                // Read the entry kind - Purpose: The prefix says which lookup was made
                let (kind, value) = looked_up.split_once(':').unwrap();
                // Assert absence - Purpose: The central promise
                prop_assert!(if kind == "number" { !corpus_index_has_number(&index, value) } else { !corpus_index_has_topic(&index, value) }, "{}", looked_up);
            }
            // Assert a proof exists - Purpose: No unproved probe
            prop_assert!(!probe.proof.is_empty());
        }
    }

    // Mark as a test - Purpose: Run by cargo test
    #[test]
    // Define a property of robustness - Purpose: Any text is handled without a crash
    fn any_text_is_handled(text in "\\PC{0,200}") {
        // Index it - Purpose: Must not panic
        let index = corpus_index_build(std::slice::from_ref(&text));
        // Build probes from it - Purpose: Must not panic
        let built = probe_building_build(&index, &[Sentence { path: "a.txt".to_string(), text: text.clone() }], &BuildOptions { count: 2, seed: 1, terms: Vec::new() });
        // Score it as an answer - Purpose: Must not panic
        for probe in &built.probes {
            // Classify - Purpose: The result is not checked
            refusal_scoring_classify(probe, &text, &refusal_scoring_default_phrases());
        }
    }
}
