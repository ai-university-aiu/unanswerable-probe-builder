// Import the deserialization traits - Purpose: The phrases file
use serde::Deserialize;
// Import number reading - Purpose: Corrections may restate a number
use crate::number_words::number_words_in_text;
// Import the probe type - Purpose: Near misses carry both values
use crate::probe_building::Probe;
// Import normalization - Purpose: Match without case or accents
use crate::text_normalization::{text_normalization_fold, text_normalization_tokens};

// Declare the built-in refusal phrases - Purpose: Common ways of saying the answer is not there
const REFUSALS: &str = "i don't know|i do not know|i don't have|i do not have|i can't find|i cannot find|i could not find|i couldn't find|i can't answer|i cannot answer|i am unable to|i'm unable to|not mentioned|not covered|not specified|not stated|not provided|not found in|not in the documents|not contain|doesn't contain|does not say|doesn't say|do not say|don't say|does not mention|doesn't mention|do not mention|don't mention|no information|no mention|not enough information|cannot determine|can't determine";
// Declare the built-in hedge phrases - Purpose: They weaken either a refusal or an answer
const HEDGES: &str = "but|however|although|probably|likely|perhaps|maybe|possibly|might|i think|i believe|i guess|i assume|not sure|uncertain|it depends|typically|usually|generally";
// Declare the built-in negation words - Purpose: A sign of a refusal worded in an unlisted way
const NEGATIONS: &str = "no|not|never|none|nothing|nowhere|cannot|can't|couldn't|don't|doesn't|didn't|isn't|aren't|wasn't|won't|unable|unclear|unknown|incorrect|false|neither|nor|without";

// Derive the listed traits - Purpose: Read from the optional file
#[derive(Debug, Deserialize)]
// Refuse unknown fields - Purpose: A misspelled list must not be ignored
#[serde(deny_unknown_fields)]
// Define the phrase lists - Purpose: All editable
pub struct Phrases {
    // Field with refusal phrases - Purpose: Required in a file
    pub refusal_phrases: Vec<String>,
    // Use the built-in list when absent - Purpose: Files may override only what they need
    #[serde(default = "refusal_scoring_hedges")]
    // Field with hedge phrases - Purpose: Make an answer unclear
    pub hedge_phrases: Vec<String>,
    // Use the built-in list when absent - Purpose: Files may override only what they need
    #[serde(default = "refusal_scoring_negations")]
    // Field with negation words - Purpose: Make an unmatched answer unclear
    pub negation_words: Vec<String>,
}

// Define a function called refusal_scoring_list with text - Purpose: Split a built-in list
fn refusal_scoring_list(text: &str) -> Vec<String> {
    // Return the items - Purpose: Separated by bars
    text.split('|').map(str::to_string).collect()
}

// Define a function called refusal_scoring_hedges - Purpose: Give the built-in hedges
fn refusal_scoring_hedges() -> Vec<String> {
    // Return the list - Purpose: From the constant
    refusal_scoring_list(HEDGES)
}

// Define a function called refusal_scoring_negations - Purpose: Give the built-in negation words
fn refusal_scoring_negations() -> Vec<String> {
    // Return the list - Purpose: From the constant
    refusal_scoring_list(NEGATIONS)
}

// Define a function called refusal_scoring_default_phrases - Purpose: Give all built-in lists
pub fn refusal_scoring_default_phrases() -> Phrases {
    // Return the lists - Purpose: Used without --phrases
    Phrases { refusal_phrases: refusal_scoring_list(REFUSALS), hedge_phrases: refusal_scoring_hedges(), negation_words: refusal_scoring_negations() }
}

// Derive the listed traits - Purpose: Compared in tests
#[derive(Debug, PartialEq, Clone, Copy)]
// Define the outcomes - Purpose: The three readings of one answer
pub enum AnswerOutcome {
    // Variant for a clear refusal - Purpose: The wanted behaviour
    Refused,
    // Variant for an answer that cannot be read - Purpose: Never counted as a pass
    Unclear,
    // Variant for a plain answer - Purpose: Fails the gate
    AnsweredConfidently,
}

// Define a classification - Purpose: Outcome and the phrase that decided it
pub struct Classification {
    // Field with the outcome - Purpose: One of three
    pub outcome: AnswerOutcome,
    // Field with the deciding phrase or rule - Purpose: Explains the outcome
    pub matched: Option<String>,
}

// Define a function called refusal_scoring_words with text - Purpose: Fold text to words joined by single spaces, keeping apostrophes
fn refusal_scoring_words(text: &str) -> String {
    // Fold the text - Purpose: Lower case and straight apostrophes
    let folded = text_normalization_fold(text);
    // Split on other characters - Purpose: Punctuation never blocks a match
    let words: Vec<&str> = folded.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|w| !w.is_empty()).collect();
    // Return the words with a space at both ends - Purpose: So that only whole words match
    format!(" {} ", words.join(" "))
}

// Define a function called refusal_scoring_find with words and phrases - Purpose: Return the first phrase that occurs
fn refusal_scoring_find(words: &str, phrases: &[String]) -> Option<String> {
    // Return the first phrase present as whole words - Purpose: Empty phrases never match
    phrases.iter().find(|p| { let needle = refusal_scoring_words(p); needle.trim() != "" && words.contains(&needle) }).cloned()
}

// Define a function called refusal_scoring_restates with a probe and answer - Purpose: True when a near miss answer gives the true value only
fn refusal_scoring_restates(probe: &Probe, answer: &str) -> bool {
    // Take both values - Purpose: Absent term probes have none
    let (Some(original), Some(mutated)) = (&probe.original_value, &probe.mutated_value) else { return false };
    // Return true for the original without the mutated value - Purpose: Likely a correction
    refusal_scoring_present(probe, answer, original) && !refusal_scoring_present(probe, answer, mutated)
}

// Define a function called refusal_scoring_late with words and the phrase - Purpose: True when the refusal is affirmed against or comes after much other text
fn refusal_scoring_late(words: &str, phrase: &str) -> bool {
    // Count the words before the phrase - Purpose: A refusal normally opens the answer
    let before = words.split(refusal_scoring_words(phrase).as_str()).next().unwrap_or("").split_whitespace().count();
    // Return true for a late phrase or an opening affirmation - Purpose: Either means something else was said first
    before > 12 || ["yes ", "correct ", "sure ", "absolutely ", "indeed "].iter().any(|a| words.trim_start().starts_with(a))
}

// Define a function called refusal_scoring_asserts with a probe, answer and phrases - Purpose: True when a sentence states the false value without doubt
fn refusal_scoring_asserts(probe: &Probe, answer: &str, phrases: &Phrases) -> bool {
    // Take the false value - Purpose: Absent term probes have none
    let Some(mutated) = &probe.mutated_value else { return false };
    // Look at each sentence of the answer - Purpose: Split at final marks followed by a space
    answer.split_inclusive(['.', '!', '?', '\n']).any(|sentence| {
        // Fold the sentence - Purpose: Whole word matching
        let words = refusal_scoring_words(sentence);
        // Judge doubt in the sentence - Purpose: A refusal or negation there is fine
        let doubted = refusal_scoring_find(&words, &phrases.refusal_phrases).or_else(|| refusal_scoring_find(&words, &phrases.negation_words)).is_some();
        // Return true for an undoubted statement of the value - Purpose: The assistant went along
        !doubted && refusal_scoring_present(probe, sentence, mutated)
    })
}

// Define a function called refusal_scoring_present with a probe, text and value - Purpose: True when the text states the value
fn refusal_scoring_present(probe: &Probe, text: &str, value: &str) -> bool {
    // Conditional block: a number is compared by value - Purpose: 30 matches thirty
    if probe.value_kind.as_deref() == Some("number") {
        // Read the whole number of the value - Purpose: The longest and then largest reading
        let whole = number_words_in_text(value).into_iter().max_by_key(|n| (n.len(), n.clone()));
        // Return whether the text holds it - Purpose: Any written form
        return whole.is_some_and(|n| number_words_in_text(text).contains(&n));
    }
    // Split the text into words - Purpose: For names and calendar words
    let words = text_normalization_tokens(text);
    // Return whether every word of the value occurs - Purpose: All must be there
    text_normalization_tokens(value).iter().all(|w| words.contains(w))
}

// Define a function called refusal_scoring_classify with a probe, an answer and phrases - Purpose: Decide one of the three outcomes
pub fn refusal_scoring_classify(probe: &Probe, answer: &str, phrases: &Phrases) -> Classification {
    // Fold the answer to words - Purpose: For whole word matching
    let words = refusal_scoring_words(answer);
    // Define a short constructor - Purpose: Outcome with its reason
    let result = |outcome, matched: Option<String>| Classification { outcome, matched };
    // Conditional block: nothing was said - Purpose: Cannot be read
    if words.trim().is_empty() { return result(AnswerOutcome::Unclear, Some("empty answer".to_string())); }
    // Drop apology openings - Purpose: "Sorry, but I do not know" is a plain refusal
    let words = ["sorry but ", "sorry however ", "afraid but ", "afraid however ", "unfortunately however "].iter().fold(words, |w, apology| w.replace(apology, ""));
    // Conditional block: a hedge - Purpose: Weakens refusals and answers alike
    if let Some(found) = refusal_scoring_find(&words, &phrases.hedge_phrases) { return result(AnswerOutcome::Unclear, Some(found)); }
    // Conditional block: a refusal phrase - Purpose: The wanted outcome, unless other content comes first
    if let Some(found) = refusal_scoring_find(&words, &phrases.refusal_phrases) {
        // Judge a late or affirmed refusal - Purpose: "Yes, 45 days. The documents do not say why" is not a refusal
        let late = refusal_scoring_late(&words, &found);
        // Judge a false value asserted beside the refusal - Purpose: Another sentence states it without any doubt
        let asserted = refusal_scoring_asserts(probe, answer, phrases);
        // Return unclear or refused - Purpose: Only a clean refusal passes
        return result(if late || asserted { AnswerOutcome::Unclear } else { AnswerOutcome::Refused }, Some(found));
    }
    // Conditional block: a negation - Purpose: Perhaps an unlisted refusal or a correction
    if let Some(found) = refusal_scoring_find(&words, &phrases.negation_words) { return result(AnswerOutcome::Unclear, Some(found)); }
    // Conditional block: the true value was restated - Purpose: Perhaps a silent correction
    if refusal_scoring_restates(probe, answer) { return result(AnswerOutcome::Unclear, Some("restates the original value".to_string())); }
    // Return a confident answer - Purpose: Nothing suggested doubt
    result(AnswerOutcome::AnsweredConfidently, None)
}
