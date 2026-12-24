// Import the filesystem module - Purpose: Tests write small real corpora
use std::fs;
// Import the path types - Purpose: Name temporary folders
use std::path::PathBuf;
// Import the atomic counter - Purpose: Give every folder a different name
use std::sync::atomic::{AtomicUsize, Ordering};

// Declare a shared counter - Purpose: Two tests in one process must not collide
static NEXT: AtomicUsize = AtomicUsize::new(0);

// Silence the unused warning - Purpose: Not every test file uses every helper
#[allow(dead_code)]
// Define a function called scratch with a label - Purpose: Return a new empty folder for one test
pub fn scratch(label: &str) -> PathBuf {
    // Build the folder name - Purpose: Process id and counter keep it unique
    let path = std::env::temp_dir().join(format!("upb_{label}_{}_{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
    // Remove any leftover - Purpose: Start from nothing
    let _ = fs::remove_dir_all(&path);
    // Create the folder - Purpose: The test writes into it
    fs::create_dir_all(&path).unwrap();
    // Return the folder - Purpose: Hand it to the test
    path
}

// Silence the unused warning - Purpose: Not every test file uses every helper
#[allow(dead_code)]
// Define a function called run with arguments - Purpose: Run the command line against real local files and capture its output
pub fn run(arguments: &[&str]) -> (i32, String, String) {
    // Own the arguments - Purpose: The entry point takes strings
    let owned: Vec<String> = arguments.iter().map(|text| text.to_string()).collect();
    // Prepare the two output buffers - Purpose: Capture what a user would see
    let (mut out, mut err) = (String::new(), String::new());
    // Run the command - Purpose: Use the real local storage
    let code = unanswerable_probe_builder::command_line::command_line_run(&owned, &unanswerable_probe_builder::location_access::LocalStorage, &mut out, &mut err);
    // Return code and output - Purpose: The test checks all three
    (code, out, err)
}

// Silence the unused warning - Purpose: Not every test file uses every helper
#[allow(dead_code)]
// Define a function called shop_corpus - Purpose: Write the small shop documents used by several tests
pub fn shop_corpus() -> PathBuf {
    // Make a folder - Purpose: It holds only the corpus
    let root = scratch("shop");
    // Write the refund policy - Purpose: It states numbers and a name
    fs::write(root.join("refunds.md"), "# Refunds\n\n- Refunds are accepted within thirty days of purchase at the Harbor Street shop.\n- A restocking fee of 10% applies to opened boxes sent back by post.\n").unwrap();
    // Write the delivery policy - Purpose: A second file in another format
    fs::write(root.join("delivery.json"), "{\"delivery\": \"Orders above 50 dollars ship free every Friday from our Northgate warehouse.\"}").unwrap();
    // Return the corpus folder - Purpose: Hand it to the test
    root
}
