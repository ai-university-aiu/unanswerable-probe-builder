//! unanswerable_probe_builder: test questions a folder of documents provably cannot answer.

// Declare the command line module - Purpose: Arguments and commands
pub mod command_line;
// Declare the corpus index module - Purpose: The lookup that proves absence
pub mod corpus_index;
// Declare the corpus reading module - Purpose: Documents within size limits
pub mod corpus_reading;
// Declare the error module - Purpose: Error kinds and exit codes
pub mod error_model;
// Declare the storage module - Purpose: The single door to files
pub mod location_access;
// Declare the name module - Purpose: Built-in topics and invented names
pub mod name_bank;
// Declare the number module - Purpose: Digits and English number words
pub mod number_words;
// Declare the probe module - Purpose: The two kinds of probe
pub mod probe_building;
// Declare the random module - Purpose: Repeatable choices from a seed
pub mod random_sequence;
// Declare the scoring module - Purpose: Classify answers
pub mod refusal_scoring;
// Declare the report module - Purpose: Render scored results
pub mod report_writing;
// Declare the sentence module - Purpose: Real sentences to mutate
pub mod sentence_extraction;
// Declare the strict JSON module - Purpose: Refuse repeated keys
pub mod strict_json;
// Declare the normalization module - Purpose: Comparable words
pub mod text_normalization;
// Compile the next item only with the feature - Purpose: The default build has no network code
#[cfg(feature = "cloud_storage")]
// Declare the cloud module - Purpose: gs, s3 and abfss locations
pub mod cloud_storage;
