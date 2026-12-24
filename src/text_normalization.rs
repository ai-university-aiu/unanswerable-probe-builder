// Import Unicode decomposition - Purpose: Accents become separate marks that can be dropped
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

// Define a function called text_normalization_fold with text - Purpose: Lower case, drop accents and straighten apostrophes
pub fn text_normalization_fold(text: &str) -> String {
    // Decompose, filter and lower - Purpose: One pass over the characters
    text.nfkd().filter(|c| !is_combining_mark(*c)).map(|c| if c == '\u{2019}' || c == '\u{2018}' { '\'' } else { c }).flat_map(char::to_lowercase).collect()
}

// Define a function called text_normalization_tokens with text - Purpose: Split into comparable runs of letters and digits
pub fn text_normalization_tokens(text: &str) -> Vec<String> {
    // Fold the text - Purpose: Compare without case or accents
    let folded = text_normalization_fold(text);
    // Split on other characters - Purpose: Apostrophes stay inside a word for now
    let pieces = folded.split(|c: char| !c.is_alphanumeric() && c != '\'');
    // Trim quotes and possessive endings - Purpose: "policy's" is the word policy
    let trimmed = pieces.map(|p| p.trim_matches('\'').trim_end_matches("'s").replace('\'', ""));
    // Return the non-empty words - Purpose: In their original order
    trimmed.filter(|p| !p.is_empty()).collect()
}

// Define a function called text_normalization_forms with a word - Purpose: Give the word and every likely singular of it
pub fn text_normalization_forms(word: &str) -> Vec<String> {
    // Start with the word - Purpose: It always counts
    let mut forms = vec![word.to_string()];
    // Conditional block: a final ies - Purpose: parties is party
    if let Some(stem) = word.strip_suffix("ies") {
        // Add the y form - Purpose: Generous matching only makes proofs stricter
        forms.push(format!("{stem}y"));
    }
    // Conditional block: a final es - Purpose: boxes is box
    if let Some(stem) = word.strip_suffix("es") {
        // Add the shorter form - Purpose: Extra forms are harmless
        forms.push(stem.to_string());
    }
    // Conditional block: a final s - Purpose: cafes is cafe
    if let Some(stem) = word.strip_suffix('s') {
        // Add the shorter form - Purpose: Extra forms are harmless
        forms.push(stem.to_string());
    }
    // Drop empty forms - Purpose: A lone s has no singular
    forms.retain(|f| !f.is_empty());
    // Return the forms - Purpose: Hand them to the caller
    forms
}
