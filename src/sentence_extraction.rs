// Import the ordered set - Purpose: Each sentence once
use std::collections::BTreeSet;
// Import the document type - Purpose: Source of the sentences
use crate::corpus_reading::Document;

// Define a sentence - Purpose: Real text that may be mutated
pub struct Sentence {
    // Field with the source path - Purpose: Shown in the probe
    pub path: String,
    // Field with the sentence - Purpose: One line of plain text
    pub text: String,
}

// Define a function called sentence_extraction_plain with a line - Purpose: Remove list, emphasis and link marks
fn sentence_extraction_plain(line: &str) -> String {
    // Drop leading list marks, numbers and quotes - Purpose: They are not part of the sentence
    let mut rest = line.trim().trim_start_matches(['-', '*', '+', '>', '\u{2022}', '\u{25e6}']).trim_start();
    // Conditional block: a numbered list mark - Purpose: "3. Text" keeps only the text
    if let Some((head, tail)) = rest.split_once(". ") && !head.is_empty() && head.chars().all(|c| c.is_ascii_digit()) {
        // Keep the text - Purpose: The number is a position
        rest = tail;
    }
    // Start the output - Purpose: Built character by character
    let mut out = String::new();
    // Remember being inside a link address - Purpose: It is dropped
    let mut in_address = false;
    // Keep the previous character - Purpose: An address starts after a closing bracket
    let mut before = ' ';
    // Loop block: copy wanted characters - Purpose: Brackets and marks are left out
    for c in rest.chars() {
        // Conditional block: choose what to do - Purpose: Links, marks or text
        if in_address { in_address = c != ')'; } else if c == '(' && before == ']' { in_address = true; } else if !['*', '`', '[', ']'].contains(&c) { out.push(c); }
        // Remember this character - Purpose: For the next step
        before = c;
    }
    // Drop underscores that mark emphasis - Purpose: Those inside names such as a_b stay
    let words: Vec<&str> = out.split_whitespace().map(|w| w.trim_matches('_')).collect();
    // Return the plain line - Purpose: Single spaces
    words.join(" ")
}

// Define a function called sentence_extraction_split with a paragraph - Purpose: Cut at sentence ends
fn sentence_extraction_split(paragraph: &str) -> Vec<String> {
    // Start the list and the current sentence - Purpose: Words are collected one by one
    let (mut sentences, mut words) = (Vec::new(), Vec::new());
    // Loop block: read each word - Purpose: A final mark ends the sentence
    for word in paragraph.split_whitespace() {
        // Keep the word - Purpose: Part of the current sentence
        words.push(word);
        // Judge whether it ends a sentence - Purpose: Short forms such as e.g. do not
        let ends = word.ends_with(['.', '!', '?']) && !["e.g.", "i.e.", "etc.", "vs.", "mr.", "mrs.", "dr.", "st.", "no."].contains(&word.to_lowercase().as_str());
        // Conditional block: the sentence ended - Purpose: Store it
        if ends {
            // Join and store - Purpose: Single spaces
            sentences.push(words.join(" "));
            // Start afresh - Purpose: Next sentence
            words.clear();
        }
    }
    // Keep a final sentence without a mark - Purpose: Common in lists
    sentences.push(words.join(" "));
    // Return the sentences - Purpose: Some may be empty
    sentences
}

// Define a function called sentence_extraction_collect with documents - Purpose: Gather distinct sentences of useful length
pub fn sentence_extraction_collect(documents: &[Document]) -> Vec<Sentence> {
    // Remember what was seen - Purpose: Repeats add nothing
    let mut seen = BTreeSet::new();
    // Start the result - Purpose: In corpus order
    let mut result = Vec::new();
    // Loop block: read each document - Purpose: Paragraph by paragraph
    for document in documents {
        // Start the paragraph store - Purpose: Wrapped lines are joined
        let mut paragraphs = vec![String::new()];
        // Remember being inside a code block - Purpose: Code is not prose
        let mut in_code = false;
        // Loop block: read each line - Purpose: Group into paragraphs
        for line in document.prose.lines() {
            // Take the trimmed line - Purpose: Indentation does not matter
            let trimmed = line.trim();
            // Conditional block: a code fence flips the state - Purpose: The fence line itself is skipped
            if trimmed.starts_with("```") { in_code = !in_code; }
            // Judge whether the line breaks a paragraph - Purpose: Blank, heading, table, fence or code
            let breaks = in_code || trimmed.is_empty() || trimmed.starts_with(['#', '|']) || trimmed.starts_with("```");
            // Judge whether the line starts a list item - Purpose: Items are separate
            let item = trimmed.starts_with(['-', '*', '+', '\u{2022}', '\u{25e6}']);
            // Conditional block: start a new paragraph - Purpose: At breaks and list items
            if breaks || item { paragraphs.push(String::new()); }
            // Conditional block: ordinary text - Purpose: Append it
            if !breaks && let Some(last) = paragraphs.last_mut() {
                // Append with a space - Purpose: Words stay apart
                last.push_str(&format!("{} ", sentence_extraction_plain(trimmed)));
            }
        }
        // Loop block: cut paragraphs into sentences - Purpose: Keep the useful ones
        for text in paragraphs.iter().flat_map(|p| sentence_extraction_split(p)) {
            // Count the words - Purpose: Very short or very long lines make poor probes
            let words = text.split_whitespace().count();
            // Conditional block: useful and new - Purpose: Keep it
            if (5..=60).contains(&words) && text.chars().any(char::is_lowercase) && seen.insert(text.clone()) {
                // Store the sentence - Purpose: With its source
                result.push(Sentence { path: document.path.clone(), text });
            }
        }
    }
    // Return the sentences - Purpose: Hand them to the builder
    result
}
