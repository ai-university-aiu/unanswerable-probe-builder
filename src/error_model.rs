// Derive the listed traits - Purpose: Errors are printed in test failures
#[derive(Debug)]
// Define the error kinds - Purpose: One per failing exit code
pub enum ProbeError {
    // Variant for configuration or schema errors - Purpose: Exit two
    Configuration(String),
    // Variant for unreadable input or location - Purpose: Exit three
    Unreadable(String),
    // Variant for internal errors - Purpose: Exit four
    Internal(String),
}

// Define the result type - Purpose: Every fallible function returns it
pub type Outcome<T> = Result<T, ProbeError>;

// Define a function called error_model_exit_code with an error - Purpose: Map each kind to its documented code
pub fn error_model_exit_code(error: &ProbeError) -> i32 {
    // Conditional block: choose by kind - Purpose: The contract of the command line
    match error {
        // Arm for configuration errors - Purpose: Two
        ProbeError::Configuration(_) => 2,
        // Arm for unreadable input - Purpose: Three
        ProbeError::Unreadable(_) => 3,
        // Arm for internal errors - Purpose: Four
        ProbeError::Internal(_) => 4,
    }
}

// Define a function called error_model_message with an error - Purpose: Give the text shown to the user
pub fn error_model_message(error: &ProbeError) -> &str {
    // Conditional block: take the text of any kind - Purpose: All carry one message
    match error {
        // Arm for every kind - Purpose: Return the stored message
        ProbeError::Configuration(text) | ProbeError::Unreadable(text) | ProbeError::Internal(text) => text,
    }
}
