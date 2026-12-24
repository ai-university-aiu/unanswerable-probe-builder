// Import the command entry - Purpose: The unit under test
use unanswerable_probe_builder::command_line::command_line_run;
// Import the storage seam - Purpose: The pretend store implements it
use unanswerable_probe_builder::location_access::{ListedFile, StorageAccess};
// Import the error types - Purpose: The pretend store returns them
use unanswerable_probe_builder::error_model::{Outcome, ProbeError};
// Import the call recorder - Purpose: Remember what was asked of the store
use std::cell::RefCell;

// Define a pretend store - Purpose: It records calls and serves fixed bytes
struct PretendStore {
    // Field with every call made - Purpose: Checked by the tests
    calls: RefCell<Vec<String>>,
    // Field with the size the listing reports - Purpose: Lets a test claim a huge file
    size: u64,
}

// Implement the seam - Purpose: No disk is touched
impl StorageAccess for PretendStore {
    // Define reading - Purpose: Serve one sentence
    fn location_access_read(&self, location: &str, _limit: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Checked later
        self.calls.borrow_mut().push(format!("read {location}"));
        // Return fixed text - Purpose: Enough for one near miss
        Ok(b"The warranty lasts 24 months for every Blue Lamp sold.".to_vec())
    }
    // Define listing - Purpose: One document
    fn location_access_list(&self, root: &str) -> Outcome<Vec<ListedFile>> {
        // Record the call - Purpose: Checked later
        self.calls.borrow_mut().push(format!("list {root}"));
        // Return one file - Purpose: With the claimed size
        Ok(vec![ListedFile { name: "w.txt".to_string(), location: format!("{root}/w.txt"), size: self.size, linked: false }])
    }
    // Define writing - Purpose: Only record it
    fn location_access_write(&self, location: &str, _bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Checked later
        self.calls.borrow_mut().push(format!("write {location}"));
        // Refuse special names - Purpose: Lets a test see a failed write
        if location.ends_with("refused.json") { return Err(ProbeError::Unreadable("refused".to_string())); }
        // Report success - Purpose: Nothing is stored
        Ok(())
    }
}

// Define a function called build with a store and an output - Purpose: Run the build command against the pretend store
fn build(store: &PretendStore, output: &str) -> i32 {
    // List the arguments - Purpose: A cloud style corpus
    let arguments: Vec<String> = ["build", "--corpus", "s3://bucket/docs", "--count", "2", "--output", output].iter().map(|a| a.to_string()).collect();
    // Run it - Purpose: Output text is not needed
    command_line_run(&arguments, store, &mut String::new(), &mut String::new())
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of the conversation - Purpose: List, read and one write in that order
fn build_lists_reads_then_writes() {
    // Make the store - Purpose: Small file
    let store = PretendStore { calls: RefCell::new(Vec::new()), size: 60 };
    // Assert success - Purpose: Exit zero
    assert_eq!(build(&store, "s3://bucket/out/p.json"), 0);
    // Assert the calls - Purpose: Exactly these, in order
    assert_eq!(*store.calls.borrow(), ["list s3://bucket/docs", "read s3://bucket/docs/w.txt", "write s3://bucket/out/p.json"]);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of the size limit - Purpose: A file claimed to be huge is never read
fn huge_file_is_refused_before_reading() {
    // Make the store - Purpose: Nine mebibytes claimed
    let store = PretendStore { calls: RefCell::new(Vec::new()), size: 9 * 1024 * 1024 };
    // Assert the refusal - Purpose: Unreadable input
    assert_eq!(build(&store, "s3://bucket/out/p.json"), 3);
    // Assert only the listing happened - Purpose: No bytes were fetched
    assert_eq!(*store.calls.borrow(), ["list s3://bucket/docs"]);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of output placement and failure - Purpose: Inside the corpus is refused before any call and write errors surface
fn output_is_checked_and_write_errors_surface() {
    // Make the store - Purpose: Small file
    let store = PretendStore { calls: RefCell::new(Vec::new()), size: 60 };
    // Assert refusal inside the corpus - Purpose: Exit two
    assert_eq!(build(&store, "s3://bucket/docs/p.json"), 2);
    // Assert nothing was asked of the store - Purpose: Checked first
    assert!(store.calls.borrow().is_empty());
    // Assert a failed write is exit three - Purpose: The store error is passed on
    assert_eq!(build(&store, "s3://bucket/out/refused.json"), 3);
}
