// Import ordered sets - Purpose: A stable order gives a stable digest
use std::collections::BTreeSet;
// Import the hash function - Purpose: The digest names the index in the output
use sha2::{Digest, Sha256};
// Import number reading - Purpose: Numbers are compared by value
use crate::number_words::number_words_in_text;
// Import normalization - Purpose: Words are compared in folded form
use crate::text_normalization::{text_normalization_forms, text_normalization_tokens};

// Declare the words that carry no topic - Purpose: A topic is judged by its other words
const COMMON_WORDS: [&str; 16] = ["a", "an", "and", "at", "by", "for", "from", "in", "of", "on", "or", "program", "the", "to", "with", "plan"];

// Define the index - Purpose: Every word and number of the corpus
pub struct CorpusIndex {
    // Field with the words - Purpose: Including singular and joined forms
    words: BTreeSet<String>,
    // Field with the numbers - Purpose: Canonical digit text
    numbers: BTreeSet<String>,
}

// Define a function called corpus_index_build with texts - Purpose: Index every document
pub fn corpus_index_build(texts: &[String]) -> CorpusIndex {
    // Start empty - Purpose: Filled below
    let mut index = CorpusIndex { words: BTreeSet::new(), numbers: BTreeSet::new() };
    // Loop block: add each document - Purpose: Words then numbers
    for text in texts {
        // Split into words - Purpose: Folded and trimmed
        let tokens = text_normalization_tokens(text);
        // Add each word in all forms - Purpose: Plurals match singulars
        for token in &tokens { index.words.extend(text_normalization_forms(token)); }
        // Add each neighbouring pair joined - Purpose: "data base" covers "database"
        for pair in tokens.windows(2) { index.words.extend(text_normalization_forms(&format!("{}{}", pair[0], pair[1]))); }
        // Add every number - Purpose: In digits or words
        index.numbers.extend(number_words_in_text(text));
    }
    // Return the index - Purpose: Hand it to the caller
    index
}

// Define a function called corpus_index_has_word with a word - Purpose: True when any form of it is in the corpus
pub fn corpus_index_has_word(index: &CorpusIndex, word: &str) -> bool {
    // Fold the word like the corpus - Purpose: Compare like with like
    let tokens = text_normalization_tokens(word);
    // Return whether any part or the joined whole is present - Purpose: Errs toward present
    tokens.iter().chain(std::iter::once(&tokens.concat())).any(|t| text_normalization_forms(t).iter().any(|f| index.words.contains(f)))
}

// Define a function called corpus_index_has_number with canonical digits - Purpose: True when the value occurs in any written form
pub fn corpus_index_has_number(index: &CorpusIndex, number: &str) -> bool {
    // Look the value up - Purpose: Already canonical
    index.numbers.contains(number)
}

// Define a function called corpus_index_topic_words with a topic - Purpose: Give the words that carry its meaning
pub fn corpus_index_topic_words(topic: &str) -> Vec<String> {
    // Return the words that are not common - Purpose: "the" proves nothing
    text_normalization_tokens(topic).into_iter().filter(|w| !COMMON_WORDS.contains(&w.as_str())).collect()
}

// Define a function called corpus_index_has_topic with a topic - Purpose: True when any meaningful word of it is present
pub fn corpus_index_has_topic(index: &CorpusIndex, topic: &str) -> bool {
    // Take the meaningful words - Purpose: Common words are ignored
    let words = corpus_index_topic_words(topic);
    // Return present for an empty list or any present word - Purpose: A topic with nothing to check cannot be proved absent
    words.is_empty() || words.iter().any(|w| corpus_index_has_word(index, w)) || corpus_index_has_word(index, &words.concat())
}

// Define a function called corpus_index_digest with an index - Purpose: Name the indexed content by hash
pub fn corpus_index_digest(index: &CorpusIndex) -> String {
    // Start the hash - Purpose: SHA-256
    let mut hash = Sha256::new();
    // Loop block: feed every entry - Purpose: Tagged so words and numbers differ
    for (tag, set) in [("w", &index.words), ("n", &index.numbers)] {
        // Feed each entry - Purpose: In sorted order
        for entry in set { hash.update(format!("{tag}{entry}\n")); }
    }
    // Return the digest as hexadecimal - Purpose: Readable text
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
