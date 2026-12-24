// Import the tokenizer - Purpose: Number words are found among tokens
use crate::text_normalization::{text_normalization_fold, text_normalization_tokens};

// Declare the words below twenty - Purpose: Their position is their value
const UNITS: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
// Declare the tens words - Purpose: Position times ten plus twenty
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
// Declare the ordinal words below twenty - Purpose: first is one
const ORDINALS: [&str; 19] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth", "sixteenth", "seventeenth", "eighteenth", "nineteenth"];

// Declare the longest number phrase - Purpose: No real number needs more words, and unbounded runs would be slow
const PHRASE_LIMIT: usize = 16;

// Define a function called number_words_small with a word - Purpose: Read a word worth less than one hundred
fn number_words_small(word: &str) -> Option<u64> {
    // Conditional block: a unit or teen - Purpose: Its position is its value
    if let Some(at) = UNITS.iter().position(|u| *u == word) { return Some(at as u64); }
    // Conditional block: an ordinal - Purpose: fifth is five
    if let Some(at) = ORDINALS.iter().position(|u| *u == word) { return Some(at as u64 + 1); }
    // Return a tens word - Purpose: Also accept the ordinal form such as thirtieth
    TENS.iter().position(|t| *t == word || word.strip_suffix("ieth").is_some_and(|stem| t.strip_suffix('y') == Some(stem))).map(|at| at as u64 * 10 + 20)
}

// Define a function called number_words_scale with a word - Purpose: Read a multiplier word
pub fn number_words_scale(word: &str) -> Option<u64> {
    // Conditional block: choose by word - Purpose: The four English multipliers in use
    match word.trim_end_matches("th").trim_end_matches('s') {
        // Arm for hundred - Purpose: Value
        "hundred" => Some(100),
        // Arm for thousand - Purpose: Value
        "thousand" => Some(1000),
        // Arm for million - Purpose: Value
        "million" => Some(1_000_000),
        // Arm for billion - Purpose: Value
        "billion" => Some(1_000_000_000),
        // Arm for dozen - Purpose: Twelve
        "dozen" => Some(12),
        // Arm for other words - Purpose: Not a multiplier
        _ => None,
    }
}

// Define a function called number_words_is_number with a word - Purpose: Say whether a word takes part in a number
pub fn number_words_is_number(word: &str) -> bool {
    // Return the test - Purpose: Small words and multipliers
    number_words_small(word).is_some() || number_words_scale(word).is_some()
}

// Define a function called number_words_phrase with tokens - Purpose: Read one run of number words as a single value
pub fn number_words_phrase(tokens: &[String]) -> u64 {
    // Start the sums - Purpose: Finished groups and the group being read
    let (mut total, mut group) = (0u64, 0u64);
    // Loop block: read each word - Purpose: Standard English number grammar
    for token in tokens {
        // Conditional block: a small word - Purpose: Add to the group
        if let Some(value) = number_words_small(token) {
            // Add the value - Purpose: Saturate so that nonsense cannot overflow
            group = group.saturating_add(value);
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if let Some(scale) = number_words_scale(token) {
            // Multiply the group - Purpose: A bare multiplier counts as one of it
            group = group.max(1).saturating_mul(scale);
            // Conditional block: a large multiplier ends the group - Purpose: Thousands and above
            if scale >= 1000 {
                // Move the group to the total - Purpose: Begin the next group
                total = total.saturating_add(group);
                // Clear the group - Purpose: Ready for more words
                group = 0;
            }
        }
    }
    // Return the sum - Purpose: Total plus the last group
    total.saturating_add(group)
}

// Define a function called number_words_canonical with digit text - Purpose: Write a number one way, without extra zeros
pub fn number_words_canonical(text: &str) -> String {
    // Split at the decimal point - Purpose: Whole and fraction parts
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    // Trim the zeros - Purpose: 045.50 is 45.5
    let (whole, fraction) = (whole.trim_start_matches('0'), fraction.trim_end_matches('0'));
    // Keep one zero for an empty whole part - Purpose: .5 is 0.5
    let whole = if whole.is_empty() { "0" } else { whole };
    // Return the joined text - Purpose: No point for whole numbers
    if fraction.is_empty() { whole.to_string() } else { format!("{whole}.{fraction}") }
}

// Define a function called number_words_digits with folded text - Purpose: Find every number written with digits
fn number_words_digits(folded: &str, found: &mut Vec<String>) {
    // Collect the characters - Purpose: Scanning needs look ahead
    let chars: Vec<char> = folded.chars().collect();
    // Start at the beginning - Purpose: Position in the text
    let mut at = 0;
    // Loop block: walk the text - Purpose: Stop at each run of digits
    while at < chars.len() {
        // Conditional block: not a digit - Purpose: Move on
        if !chars[at].is_ascii_digit() {
            // Advance - Purpose: One character
            at += 1;
            // Continue the loop - Purpose: Look again
            continue;
        }
        // Start the number text - Purpose: Commas are dropped as they are read
        let mut number = String::new();
        // Remember a decimal point - Purpose: Only one belongs to a number, and rescanning would be slow
        let mut point = false;
        // Loop block: read digits, group commas and one point - Purpose: The full written number
        while at < chars.len() {
            // Look at the next character - Purpose: Separators need a digit after them
            let next_is_digit = chars.get(at + 1).is_some_and(|c| c.is_ascii_digit());
            // Judge a space before exactly three digits - Purpose: 1 500 is one number
            let spaced = [' ', '\u{a0}', '\u{202f}'].contains(&chars[at]) && !point && (1..4).all(|d| chars.get(at + d).is_some_and(|c| c.is_ascii_digit())) && !chars.get(at + 4).is_some_and(|c| c.is_ascii_digit());
            // Conditional block: a digit, a point or a group separator - Purpose: Anything else ends the number
            if chars[at].is_ascii_digit() { number.push(chars[at]); } else if chars[at] == '.' && next_is_digit && !point { number.push('.'); point = true; } else if !(spaced || (chars[at] == ',' && next_is_digit)) { break; }
            // Advance - Purpose: One character
            at += 1;
        }
        // Keep the whole number - Purpose: For example 2.5 or 1500
        found.push(number_words_canonical(&number));
        // Keep the parts of a decimal - Purpose: Versions such as 1.2 also count as 1 and 2
        found.extend(number.split('.').map(number_words_canonical));
        // Read a magnitude letter - Purpose: 10k is ten thousand
        let letter = chars.get(at).copied().unwrap_or(' ');
        // Choose its size - Purpose: Only k, m and b
        let size = match letter { 'k' => 1e3, 'm' => 1e6, 'b' => 1e9, _ => 0.0 };
        // Conditional block: a magnitude follows - Purpose: Add the multiplied value as well
        if size > 0.0 && let Ok(value) = number.parse::<f64>() {
            // Keep the multiplied value - Purpose: Rounded to a whole number
            found.push(format!("{:.0}", value * size));
        }
        // Conditional block: a multiplier word follows - Purpose: 5 million is also five million
        let rest: String = chars[at..].iter().take(12).collect();
        // Read the following word - Purpose: The first run of letters
        let following = rest.trim_start().split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
        // Conditional block: it is a multiplier - Purpose: Add the product
        if let (Some(scale), Ok(value)) = (number_words_scale(following), number.parse::<f64>()) {
            // Keep the product - Purpose: Rounded to a whole number
            found.push(format!("{:.0}", value * scale as f64));
        }
    }
}

// Define a function called number_words_in_text with text - Purpose: List the value of every number in any written form
pub fn number_words_in_text(text: &str) -> Vec<String> {
    // Start the list - Purpose: Values as canonical digit text
    let mut found = Vec::new();
    // Find digit numbers - Purpose: Including separators and magnitudes
    number_words_digits(&text_normalization_fold(text), &mut found);
    // Split into words - Purpose: Hyphens separate the parts of forty-five
    let tokens = text_normalization_tokens(text);
    // Start at the first word - Purpose: Position in the list
    let mut at = 0;
    // Loop block: find runs of number words - Purpose: One phrase at a time
    while at < tokens.len() {
        // Remember the start - Purpose: The phrase begins here
        let start = at;
        // Loop block: extend the phrase - Purpose: "and" may join two number words
        while at < tokens.len() && at - start < PHRASE_LIMIT && (number_words_is_number(&tokens[at]) || (at > start && tokens[at] == "and" && tokens.get(at + 1).is_some_and(|t| number_words_is_number(t)))) {
            // Keep each word value - Purpose: Generous matching only makes proofs stricter
            if number_words_is_number(&tokens[at]) { found.push(number_words_phrase(&tokens[at..=at]).to_string()); }
            // Advance - Purpose: One word
            at += 1;
        }
        // Conditional block: a phrase was read - Purpose: Keep its total and every shorter ending
        for from in start..at {
            // Keep the value of the ending - Purpose: Covers lists such as "five, twenty"
            found.push(number_words_phrase(&tokens[from..at]).to_string());
        }
        // Move past a word that is not a number - Purpose: Guarantee progress
        if at == start { at += 1; }
    }
    // Return the values - Purpose: Duplicates are harmless
    found
}

// Define a function called number_words_spell with a value - Purpose: Write a number below one million in English
pub fn number_words_spell(value: u64) -> String {
    // Conditional block: below twenty - Purpose: A single word
    if value < 20 { return UNITS[value as usize].to_string(); }
    // Conditional block: below one hundred - Purpose: Tens and an optional unit
    if value < 100 {
        // Take the tens word - Purpose: Position by division
        let tens = TENS[(value / 10 - 2) as usize];
        // Return it, hyphenated when needed - Purpose: forty-five
        return if value.is_multiple_of(10) { tens.to_string() } else { format!("{tens}-{}", UNITS[(value % 10) as usize]) };
    }
    // Choose the multiplier - Purpose: Hundreds or thousands
    let (size, name) = if value < 1000 { (100, "hundred") } else { (1000, "thousand") };
    // Spell the leading part - Purpose: Recurse on the quotient
    let head = format!("{} {name}", number_words_spell(value / size));
    // Return it with the rest - Purpose: Recurse on the remainder
    if value.is_multiple_of(size) { head } else { format!("{head} {}", number_words_spell(value % size)) }
}
