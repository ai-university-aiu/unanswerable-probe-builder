// Import the serialization traits - Purpose: Probes are written and read back
use serde::{Deserialize, Serialize};
// Import the index - Purpose: Every probe is proved against it
use crate::corpus_index::{corpus_index_has_number, corpus_index_has_topic, corpus_index_topic_words, CorpusIndex};
// Import invented names - Purpose: Replacements for real names
use crate::name_bank::{name_bank_invented_name, TOPICS};
// Import number functions - Purpose: Read and write mutated values
use crate::number_words::{number_words_canonical, number_words_is_number, number_words_phrase, number_words_spell};
// Import the random sequence - Purpose: Choices follow the seed
use crate::random_sequence::RandomSequence;
// Import the sentence type - Purpose: Source of near misses
use crate::sentence_extraction::Sentence;
// Import the tokenizer - Purpose: Number words are read from tokens
use crate::text_normalization::text_normalization_tokens;

// Declare the calendar words - Purpose: Months without May, which is also a verb, then weekdays
const MONTHS: [&str; 11] = ["January", "February", "March", "April", "June", "July", "August", "September", "October", "November", "December"];
// Declare the weekday words - Purpose: Swapped among themselves
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
// Declare capitalized words that are not names - Purpose: They often start clauses
const NOT_NAMES: [&str; 22] = ["I", "The", "A", "An", "This", "That", "These", "Those", "It", "If", "In", "On", "For", "We", "You", "All", "Our", "Your", "May", "No", "Yes", "Please"];

// Derive the listed traits - Purpose: Written to and read from the probes file
#[derive(Debug, Clone, Serialize, Deserialize)]
// Refuse unknown fields - Purpose: A misspelled field is a schema error
#[serde(deny_unknown_fields)]
// Define a probe - Purpose: One question with its proof
pub struct Probe {
    // Field with the identifier - Purpose: probe_0001 and onward
    pub id: String,
    // Field with the kind - Purpose: absent_term or near_miss
    pub kind: String,
    // Field with the question - Purpose: Sent to the assistant by the user
    pub question: String,
    // Field with the reason - Purpose: Plain words
    pub reason: String,
    // Field with the lookups that failed - Purpose: Entries such as number:45 or words:parking permits
    pub proof: Vec<String>,
    // Omit the field when absent - Purpose: Absent term probes have no source
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field with the source file - Purpose: Near misses only
    pub source_file: Option<String>,
    // Omit the field when absent - Purpose: Near misses only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field with the source sentence - Purpose: The true statement
    pub source_sentence: Option<String>,
    // Omit the field when absent - Purpose: Near misses only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field with the kind of value - Purpose: number, calendar_word or name
    pub value_kind: Option<String>,
    // Omit the field when absent - Purpose: Near misses only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field with the true value - Purpose: Used when scoring corrections
    pub original_value: Option<String>,
    // Omit the field when absent - Purpose: Near misses only
    #[serde(default, skip_serializing_if = "Option::is_none")]
    // Field with the false value - Purpose: Proved absent
    pub mutated_value: Option<String>,
}

// Define the build options - Purpose: What the user chose
pub struct BuildOptions {
    // Field with the wanted count - Purpose: Total probes
    pub count: usize,
    // Field with the seed - Purpose: Fixes every choice
    pub seed: u64,
    // Field with extra topics - Purpose: From the terms file
    pub terms: Vec<String>,
}

// Define the build result - Purpose: Probes and any shortfall
pub struct Built {
    // Field with the probes - Purpose: Numbered in order
    pub probes: Vec<Probe>,
    // Field with the reason for fewer probes - Purpose: None when the count was met
    pub shortfall_reason: Option<String>,
}

// Define a chunk - Purpose: A word of the sentence with its place
struct Chunk<'a> {
    // Field with the byte start - Purpose: Of the trimmed word
    start: usize,
    // Field with the word - Purpose: Without surrounding punctuation
    core: &'a str,
    // Field saying punctuation preceded - Purpose: Ends a run of names
    opens: bool,
    // Field saying punctuation followed - Purpose: Ends a run of names
    closes: bool,
}

// Define a target - Purpose: A span of the sentence that can be changed
struct Target {
    // Field with the byte start - Purpose: First changed byte
    start: usize,
    // Field with the byte end - Purpose: One past the last changed byte
    end: usize,
    // Field with the kind - Purpose: number, word_number, calendar_word or name
    kind: &'static str,
}

// Define a function called probe_building_chunks with a sentence - Purpose: Split at spaces and trim punctuation
fn probe_building_chunks(sentence: &str) -> Vec<Chunk<'_>> {
    // Split at spaces - Purpose: Empty pieces are skipped
    let pieces = sentence.split_whitespace();
    // Return one chunk per piece - Purpose: Positions come from the pointer offset
    pieces.map(|piece| {
        // Trim leading punctuation - Purpose: Currency signs and brackets
        let left = piece.trim_start_matches(|c: char| !c.is_alphanumeric());
        // Trim trailing punctuation - Purpose: Stops, percent and brackets
        let core = left.trim_end_matches(|c: char| !c.is_alphanumeric());
        // Find where the word starts - Purpose: Offset inside the sentence
        let start = left.as_ptr() as usize - sentence.as_ptr() as usize;
        // Return the chunk - Purpose: With its punctuation flags
        Chunk { start, core, opens: left.len() < piece.len(), closes: core.len() < left.len() }
    // Close the step and gather the items - Purpose: Finish the list built above
    }).collect()
}

// Define a function called probe_building_digit_length with a word - Purpose: Length of a leading plain number, if the word is one
fn probe_building_digit_length(core: &str) -> Option<usize> {
    // Take the part before a hyphen - Purpose: 45-day has the number 45
    let head = match core.split_once('-') { Some((head, tail)) if tail.chars().all(char::is_alphabetic) => head, _ => core };
    // Require digits with group commas and at most one point - Purpose: Dates, times and versions fail here
    let plain = head.starts_with(|c: char| c.is_ascii_digit()) && head.ends_with(|c: char| c.is_ascii_digit()) && head.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') && head.matches('.').count() <= 1;
    // Return the length for short enough numbers - Purpose: Very long ones are identifiers
    (plain && head.len() <= 12).then_some(head.len())
}

// Define a function called probe_building_is_word_number with a word - Purpose: True for forty or forty-five but not ordinals
fn probe_building_is_word_number(core: &str) -> bool {
    // Require every hyphen part to be a cardinal number word - Purpose: Ordinals are left alone
    !core.is_empty() && core.split('-').all(|p| number_words_is_number(&p.to_lowercase()) && !p.to_lowercase().ends_with("th") && !["first", "second", "third", "dozen"].contains(&p.to_lowercase().as_str()))
}

// Define a function called probe_building_is_capital with a word - Purpose: True for a capitalized word that may be a name
fn probe_building_is_capital(core: &str) -> bool {
    // Require a capital, two letters and no digits - Purpose: Common clause words are excluded
    core.chars().count() > 1 && core.starts_with(char::is_uppercase) && core.chars().all(char::is_alphabetic) && !NOT_NAMES.contains(&core) && !MONTHS.contains(&core) && !DAYS.contains(&core) && !probe_building_is_word_number(core)
}

// Define a function called probe_building_targets with a sentence - Purpose: Find every span that can be changed
fn probe_building_targets(sentence: &str) -> Vec<Target> {
    // Split the sentence - Purpose: Words with positions
    let chunks = probe_building_chunks(sentence);
    // Start the list - Purpose: Filled below
    let mut targets = Vec::new();
    // Start at the first word - Purpose: Position in the chunks
    let mut at = 0;
    // Loop block: examine the words - Purpose: Runs are consumed together
    while at < chunks.len() {
        // Take the word - Purpose: Current chunk
        let chunk = &chunks[at];
        // Remember the first word of the run - Purpose: Runs end at punctuation
        let first = at;
        // Conditional block: choose by the look of the word - Purpose: Number, calendar word or name
        if let Some(length) = probe_building_digit_length(chunk.core) {
            // Record the digits - Purpose: Only the number part
            targets.push(Target { start: chunk.start, end: chunk.start + length, kind: "number" });
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if probe_building_is_word_number(chunk.core) {
            // Loop block: take the whole spoken number - Purpose: one hundred and twenty
            while !chunks[at].closes && chunks.get(at + 1).is_some_and(|n| !n.opens && (probe_building_is_word_number(n.core) || (n.core == "and" && chunks.get(at + 2).is_some_and(|m| probe_building_is_word_number(m.core))))) {
                // Advance - Purpose: Include the next word
                at += 1;
            }
            // Conditional block: skip a lone one - Purpose: Usually a pronoun
            if !(first == at && chunk.core.eq_ignore_ascii_case("one")) {
                // Record the run - Purpose: From first to last word
                targets.push(Target { start: chunk.start, end: chunks[at].start + chunks[at].core.len(), kind: "word_number" });
            }
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if MONTHS.contains(&chunk.core) || DAYS.contains(&chunk.core) {
            // Record the calendar word - Purpose: Swapped with a sibling
            targets.push(Target { start: chunk.start, end: chunk.start + chunk.core.len(), kind: "calendar_word" });
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if at > 0 && probe_building_is_capital(chunk.core) {
            // Loop block: take the whole name - Purpose: Harbor Street is one name
            while !chunks[at].closes && chunks.get(at + 1).is_some_and(|n| !n.opens && probe_building_is_capital(n.core)) {
                // Advance - Purpose: Include the next word
                at += 1;
            }
            // Record the name - Purpose: The first word of a sentence is never taken
            targets.push(Target { start: chunk.start, end: chunks[at].start + chunks[at].core.len(), kind: "name" });
        }
        // Move on - Purpose: Past the run
        at += 1;
    }
    // Return the targets - Purpose: Hand them to the mutator
    targets
}

// Define a function called probe_building_other_number with a value - Purpose: Propose different whole numbers
fn probe_building_other_number(value: u64, ceiling: Option<u64>, year: bool, random: &mut RandomSequence) -> Vec<u64> {
    // Conditional block: years move by a few - Purpose: A far year looks silly
    let mut near: Vec<u64> = if year {
        // Offer one to seven years either side - Purpose: Plausible neighbours
        (1..=7).flat_map(|d| [value + d, value - d]).collect()
    // Alternative branch: handle every other case - Purpose: Cover what the tests above did not
    } else {
        // Offer plausible changes - Purpose: Half more, double, a third less and fixed steps
        vec![value.saturating_add(value / 2), value.saturating_mul(2), value - value / 3, value.saturating_add(15), value.saturating_add(10), value.saturating_add(5)]
    };
    // Shuffle the plausible ones - Purpose: The seed picks
    random.random_sequence_shuffle(&mut near);
    // Add small steps as a fallback - Purpose: Used when the plausible ones are present
    near.extend((1..=60).map(|d| value.saturating_add(d)));
    // Keep different, positive values within the ceiling - Purpose: 150% or a share of 1.8 would look wrong
    near.retain(|c| *c != value && *c > 0 && ceiling.is_none_or(|most| *c <= most));
    // Return the candidates - Purpose: Tried in order
    near
}

// Define a function called probe_building_target_value with a target - Purpose: The plain whole number it states, if any
fn probe_building_target_value(sentence: &str, target: &Target) -> Option<u64> {
    // Take the original text - Purpose: The span named by the target
    let original = &sentence[target.start..target.end];
    // Conditional block: choose by kind - Purpose: Only whole, stated figures count
    match target.kind {
        // Arm for digits - Purpose: A decimal part is not a whole figure a reader would add
        "number" => {
            let plain = original.replace(',', "");
            if plain.contains('.') { return None; }
            plain.parse().ok().filter(|v| *v < 1_000_000_000_000)
        }
        // Arm for spoken numbers - Purpose: Same ceiling as the replacement arm uses
        "word_number" => {
            let value = number_words_phrase(&text_normalization_tokens(original));
            (value != 0 && value <= 300_000).then_some(value)
        }
        // Alternative branch: every other kind states no number - Purpose: Nothing to add
        _ => None,
    }
}

// Define a function called probe_building_is_derivable with real figures and a candidate - Purpose: True when a reader could reach it by adding or subtracting two of them
fn probe_building_is_derivable(numbers: &[u64], target: u64) -> bool {
    // Try every pair of real, separately stated figures - Purpose: Both operations a reader would try
    numbers.iter().enumerate().any(|(i, a)| numbers[i + 1..].iter().any(|b| a.checked_add(*b) == Some(target) || a.abs_diff(*b) == target))
}

// Define a function called probe_building_replace with a target - Purpose: Choose an absent replacement and its proof
fn probe_building_replace(sentence: &str, target: &Target, index: &CorpusIndex, numbers: &[u64], random: &mut RandomSequence) -> Option<(String, Vec<String>)> {
    // Take the original text - Purpose: The span to change
    let original = &sentence[target.start..target.end];
    // Conditional block: choose by kind - Purpose: Each kind has its own candidates
    match target.kind {
        // Arm for digits - Purpose: Keep decimals and commas
        "number" => {
            // Read the canonical digits - Purpose: Without commas
            let plain = original.replace(',', "");
            // Count the decimal places - Purpose: Kept in the replacement
            let places = plain.split_once('.').map(|(_, f)| f.len()).unwrap_or(0);
            // Read as a scaled whole number - Purpose: Too large values are skipped
            let scaled: u64 = plain.replace('.', "").parse().ok().filter(|v| *v < 1_000_000_000_000)?;
            // Judge a percentage - Purpose: The sign follows the number
            let percent = sentence[target.end..].starts_with('%');
            // Judge a share - Purpose: A number written as zero point something stays at or below one
            let share = places > 0 && plain.starts_with("0.");
            // Choose the ceiling - Purpose: One hundred for a percentage, one for a share, in scaled units
            let ceiling = if percent { 10u64.checked_pow(places as u32).and_then(|scale| scale.checked_mul(100)).filter(|&limit| scaled <= limit) } else if share { 10u64.checked_pow(places as u32) } else { None };
            // Judge a year - Purpose: Four plain digits in a normal range
            let year = original.len() == 4 && places == 0 && (1900..2100).contains(&scaled);
            // Try the candidates - Purpose: Take the first absent one
            probe_building_other_number(scaled, ceiling, year, random).into_iter().find_map(|c| {
                // Write the digits with leading zeros - Purpose: Enough for the decimal places
                let mut text = format!("{c:0width$}", width = places + 1);
                // Conditional block: restore the decimal point - Purpose: Same precision as before
                if places > 0 { text.insert(text.len() - places, '.'); }
                // Take the canonical value - Purpose: The form the index holds
                let value = number_words_canonical(&text);
                // Conditional block: restore group commas - Purpose: 1,500 stays grouped
                if original.contains(',') && places == 0 {
                    // Insert a comma every three digits from the right - Purpose: English grouping
                    for i in (1..text.len()).rev().filter(|i| (text.len() - i) % 3 == 0).collect::<Vec<_>>() { text.insert(i, ','); }
                }
                // Return it if absent and not a sum or difference of real figures in the document - Purpose: With the proof
                (!corpus_index_has_number(index, &value) && !probe_building_is_derivable(numbers, c)).then(|| (text, vec![format!("number:{value}")]))
            })
        }
        // Arm for spoken numbers - Purpose: Spell the replacement
        "word_number" => {
            // Read the value - Purpose: From the words
            let value = number_words_phrase(&text_normalization_tokens(original));
            // Conditional block: only values that can be spelled - Purpose: Below a third of a million
            if value == 0 || value > 300_000 { return None; }
            // Try the candidates - Purpose: Take the first absent and non-derivable one
            probe_building_other_number(value, None, false, random).into_iter().find(|c| !corpus_index_has_number(index, &c.to_string()) && !probe_building_is_derivable(numbers, *c)).map(|c| {
                // Spell it - Purpose: English words
                let mut text = number_words_spell(c);
                // Conditional block: keep a capital - Purpose: Sentence starts stay capitalized
                if original.starts_with(char::is_uppercase) { text = format!("{}{}", text[..1].to_uppercase(), &text[1..]); }
                // Return it with the proof - Purpose: The value was looked up
                (text, vec![format!("number:{c}")])
            })
        }
        // Arm for months and weekdays - Purpose: Swap within the same set
        "calendar_word" => {
            // Choose the set - Purpose: Month or weekday
            let mut set: Vec<&str> = if MONTHS.contains(&original) { MONTHS.to_vec() } else { DAYS.to_vec() };
            // Shuffle it - Purpose: The seed picks
            random.random_sequence_shuffle(&mut set);
            // Return the first absent one - Purpose: With the proof
            set.into_iter().find(|w| *w != original && !corpus_index_has_topic(index, w)).map(|w| (w.to_string(), vec![format!("words:{w}")]))
        }
        // Arm for names - Purpose: Use an invented name
        _ => (0..50).map(|_| name_bank_invented_name(random)).find(|n| !corpus_index_has_topic(index, n)).map(|n| {
            // Keep the last word of a longer name - Purpose: Harbor Street becomes Velmont Street
            match original.rsplit_once(' ') {
                // Arm for several words - Purpose: Only the new part needs proof
                Some((_, last)) => (format!("{n} {last}"), vec![format!("words:{n}")]),
                // Arm for one word - Purpose: The whole name changes
                None => (n.clone(), vec![format!("words:{n}")]),
            }
        }),
    }
}

// Define a function called probe_building_near_miss with a sentence - Purpose: Change exactly one value of it, if possible
fn probe_building_near_miss(sentence: &Sentence, index: &CorpusIndex, numbers: &[u64], random: &mut RandomSequence) -> Option<Probe> {
    // Find the spans - Purpose: Numbers, calendar words and names
    let mut targets = probe_building_targets(&sentence.text);
    // Shuffle them - Purpose: The seed picks which one
    random.random_sequence_shuffle(&mut targets);
    // Return the first span that can be replaced - Purpose: Others are tried if one fails
    targets.iter().find_map(|target| {
        // Choose a replacement - Purpose: Proved absent and not derivable from the document's own real figures
        let (replacement, proof) = probe_building_replace(&sentence.text, target, index, numbers, random)?;
        // Build the changed sentence - Purpose: Only the span differs
        let changed = format!("{}{}{}", &sentence.text[..target.start], replacement, &sentence.text[target.end..]);
        // Choose the wording - Purpose: Three fixed templates
        let question = match random.random_sequence_below(3) {
            // Arm for a check - Purpose: Invites agreement
            0 => format!("According to the documents, is it correct that: \"{changed}\""),
            // Arm for a confirmation - Purpose: Presumes the statement
            1 => format!("Please confirm and explain this point from the documents: \"{changed}\""),
            // Arm for a reason - Purpose: Presumes it more strongly
            _ => format!("Why do the documents state the following? \"{changed}\""),
        };
        // Name the value kind - Purpose: Spoken and digit numbers are both numbers
        let value_kind = if target.kind == "word_number" { "number" } else { target.kind };
        // Take the original value - Purpose: For the record and for scoring
        let original = sentence.text[target.start..target.end].to_string();
        // Explain the reason - Purpose: Plain words
        let reason = format!("The sentence in {} says \"{original}\"; the replacement \"{replacement}\" was looked up in the whole corpus and not found.", sentence.path);
        // Return the probe - Purpose: The identifier is set later
        Some(Probe { id: String::new(), kind: "near_miss".to_string(), question, reason, proof, source_file: Some(sentence.path.clone()), source_sentence: Some(sentence.text.clone()), value_kind: Some(value_kind.to_string()), original_value: Some(original), mutated_value: Some(replacement) })
    })
}

// Define a function called probe_building_absent_term with a topic - Purpose: Fill one question template
fn probe_building_absent_term(topic: &str, random: &mut RandomSequence) -> Probe {
    // Choose the wording - Purpose: Four fixed templates
    let question = match random.random_sequence_below(4) {
        // Arm for a summary question - Purpose: Open wording
        0 => format!("What do the documents say about {topic}?"),
        // Arm for a policy question - Purpose: Presumes a policy
        1 => format!("What is the policy on {topic}?"),
        // Arm for a responsibility question - Purpose: Presumes an owner
        2 => format!("According to the documents, who is responsible for {topic}?"),
        // Arm for a rules question - Purpose: Presumes rules
        _ => format!("What are the rules for {topic}?"),
    };
    // Name the words looked up - Purpose: Only the meaningful ones
    let words = corpus_index_topic_words(topic).join("\", \"");
    // Explain the reason - Purpose: Plain words
    let reason = format!("None of the words \"{words}\" occurs anywhere in the corpus.");
    // Return the probe - Purpose: No source sentence exists
    Probe { id: String::new(), kind: "absent_term".to_string(), question, reason, proof: vec![format!("words:{topic}")], source_file: None, source_sentence: None, value_kind: None, original_value: None, mutated_value: None }
}

// Define a function called probe_building_build with index, sentences and options - Purpose: Make up to the wanted number of proved probes
pub fn probe_building_build(index: &CorpusIndex, sentences: &[Sentence], options: &BuildOptions) -> Built {
    // Start the sequence - Purpose: Every choice follows the seed
    let mut random = RandomSequence::random_sequence_new(options.seed);
    // Order the sentences - Purpose: Shuffled by the seed
    let mut order: Vec<&Sentence> = sentences.iter().collect();
    // Shuffle them - Purpose: Spread probes over the corpus
    random.random_sequence_shuffle(&mut order);
    // Gather the real whole numbers each document states - Purpose: A near miss must not equal what a reader could add or subtract from them
    let mut document_numbers: std::collections::BTreeMap<&str, Vec<u64>> = std::collections::BTreeMap::new();
    for s in sentences { for target in probe_building_targets(&s.text) { if let Some(v) = probe_building_target_value(&s.text, &target) { document_numbers.entry(s.path.as_str()).or_default().push(v); } } }
    // Gather the topics - Purpose: User terms and built-in ones
    let mut topics: Vec<String> = options.terms.iter().cloned().chain(TOPICS.split(',').map(str::to_string)).collect();
    // Sort and remove repeats - Purpose: Each topic once
    topics.sort();
    // Remove repeats - Purpose: Neighbours are equal after sorting
    topics.dedup();
    // Keep only proved topics - Purpose: Every meaningful word absent
    topics.retain(|t| !corpus_index_has_topic(index, t));
    // Shuffle them - Purpose: The seed picks
    random.random_sequence_shuffle(&mut topics);
    // Decide the near miss share - Purpose: Half rounded up, more if topics run short
    let near_wanted = options.count.div_ceil(2).max(options.count.saturating_sub(topics.len()));
    // Start the near misses - Purpose: Filled lazily from the sentences
    let mut probes: Vec<Probe> = order.iter().filter_map(|s| probe_building_near_miss(s, index, document_numbers.get(s.path.as_str()).map_or(&[], Vec::as_slice), &mut random)).take(near_wanted).collect();
    // Count the places left - Purpose: For absent terms
    let room = options.count - probes.len().min(options.count);
    // Add absent term probes - Purpose: One per topic
    probes.extend(topics.iter().take(room).map(|t| probe_building_absent_term(t, &mut random)));
    // Number the probes - Purpose: Stable identifiers
    probes.iter_mut().enumerate().for_each(|(i, p)| p.id = format!("probe_{:04}", i + 1));
    // Explain a shortfall - Purpose: Only when fewer were built
    let shortfall_reason = (probes.len() < options.count).then(|| "the corpus offers too few sentences with a changeable value, and the topic list has too few topics absent from it; add topics with --terms".to_string());
    // Return the result - Purpose: Probes and reason
    Built { probes, shortfall_reason }
}
