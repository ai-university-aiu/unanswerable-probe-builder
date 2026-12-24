// Import the filesystem module - Purpose: Local reading and writing
use std::fs;
// Import the reader trait - Purpose: Reads are capped
use std::io::Read;
// Import the path type - Purpose: Walk folders
use std::path::Path;
// Import the error types - Purpose: Every failure is unreadable input
use crate::error_model::{Outcome, ProbeError};

// Define a listed file - Purpose: One document found under a root
pub struct ListedFile {
    // Field with the path below the root - Purpose: Shown in the output
    pub name: String,
    // Field with the full location - Purpose: Used to read it
    pub location: String,
    // Field with the size in bytes - Purpose: Checked before reading
    pub size: u64,
    // Field saying this is a link - Purpose: Links are reported and not followed
    pub linked: bool,
}

// Define the storage seam - Purpose: Tests replace it with a pretend store
pub trait StorageAccess {
    // Declare reading with a size limit - Purpose: One whole object
    fn location_access_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>>;
    // Declare listing - Purpose: Every file below a root
    fn location_access_list(&self, root: &str) -> Outcome<Vec<ListedFile>>;
    // Declare writing - Purpose: One whole object
    fn location_access_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
}

// Define a function called location_access_is_cloud with a location - Purpose: Recognize the three cloud address forms
pub fn location_access_is_cloud(location: &str) -> bool {
    // Return whether it starts with a cloud scheme - Purpose: gs, s3 or abfss
    ["gs://", "s3://", "abfss://"].iter().any(|scheme| location.starts_with(scheme))
}

// Define a function called location_access_too_large with a location and limit - Purpose: One wording for every size refusal
pub fn location_access_too_large(location: &str, limit: u64) -> ProbeError {
    // Return the error - Purpose: Exit three
    ProbeError::Unreadable(format!("{location} is larger than the limit of {limit} bytes"))
}

// Define local storage - Purpose: Files on this computer
pub struct LocalStorage;

// Define a function called location_access_local with a location - Purpose: Refuse addresses this build cannot serve
fn location_access_local(location: &str) -> Outcome<&Path> {
    // Conditional block: a scheme was given - Purpose: Never treat it as a file name
    if location.contains("://") {
        // Return the refusal - Purpose: Say which build option helps
        return Err(ProbeError::Unreadable(format!("{location} is not a local path; gs://, s3:// and abfss:// need a build with the feature cloud_storage")));
    }
    // Return the path - Purpose: Use it as given
    Ok(Path::new(location))
}

// Define a function called location_access_walk with a folder - Purpose: Collect files below it, skipping hidden entries and links
fn location_access_walk(folder: &Path, prefix: &str, depth: usize, found: &mut Vec<ListedFile>) -> Outcome<()> {
    // Conditional block: guard depth and count - Purpose: A runaway tree stops here
    if depth > 32 || found.len() > 20_000 { return Err(ProbeError::Unreadable("the corpus folder is too deep or holds too many files".to_string())); }
    // Define the failure wording - Purpose: Name the folder
    let fail = |e: std::io::Error| ProbeError::Unreadable(format!("cannot read folder {}: {}", folder.display(), e.kind()));
    // Loop block: look at each entry - Purpose: Order is fixed later
    for entry in fs::read_dir(folder).map_err(fail)? {
        // Take the entry - Purpose: Fail on a broken listing
        let entry = entry.map_err(fail)?;
        // Read its name - Purpose: Unusual bytes are replaced
        let name = entry.file_name().to_string_lossy().into_owned();
        // Read its kind without following links - Purpose: Links could leave the corpus
        let kind = entry.file_type().map_err(fail)?;
        // Conditional block: hidden or linked - Purpose: Not part of the corpus
        if name.starts_with('.') { continue; }
        // Build the relative name - Purpose: Forward slashes on every system
        let relative = format!("{prefix}{name}");
        // Conditional block: folder, file or other - Purpose: Pipes and devices are ignored
        if kind.is_symlink() {
            // Record the link - Purpose: The reader lists it as skipped
            found.push(ListedFile { name: relative, location: String::new(), size: 0, linked: true });
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if kind.is_dir() {
            // Walk the folder - Purpose: One level deeper
            location_access_walk(&entry.path(), &format!("{relative}/"), depth + 1, found)?;
        // Alternative branch: test the next case - Purpose: Handle the case the first test did not
        } else if kind.is_file() {
            // Record the file - Purpose: With its size
            found.push(ListedFile { name: relative, location: entry.path().to_string_lossy().into_owned(), size: entry.metadata().map_err(fail)?.len(), linked: false });
        }
    }
    // Return success - Purpose: The folder was read
    Ok(())
}

// Implement local storage - Purpose: Plain files
impl StorageAccess for LocalStorage {
    // Define reading - Purpose: Never more than the limit
    fn location_access_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Check the address - Purpose: Local only
        let path = location_access_local(location)?;
        // Define the failure wording - Purpose: Name the file
        let fail = |e: std::io::Error| ProbeError::Unreadable(format!("cannot read {location}: {}", e.kind()));
        // Conditional block: only regular files - Purpose: A pipe or device could never end
        if !fs::metadata(path).map_err(fail)?.is_file() { return Err(ProbeError::Unreadable(format!("cannot read {location}: not a regular file"))); }
        // Start the buffer - Purpose: Filled below
        let mut bytes = Vec::new();
        // Read one byte past the limit at most - Purpose: Enough to notice an oversize file
        fs::File::open(path).map_err(fail)?.take(limit + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Conditional block: too large - Purpose: Refuse
        if bytes.len() as u64 > limit { return Err(location_access_too_large(location, limit)); }
        // Return the bytes - Purpose: Hand them to the caller
        Ok(bytes)
    }
    // Define listing - Purpose: Walk the folder
    fn location_access_list(&self, root: &str) -> Outcome<Vec<ListedFile>> {
        // Check the address - Purpose: Local only
        let path = location_access_local(root)?;
        // Start the list - Purpose: Filled by the walk
        let mut found = Vec::new();
        // Walk from the root - Purpose: Depth zero
        location_access_walk(path, "", 0, &mut found)?;
        // Return the files - Purpose: Sorted by the reader
        Ok(found)
    }
    // Define writing - Purpose: Replace the file
    fn location_access_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Check the address - Purpose: Local only
        let path = location_access_local(location)?;
        // Write the file - Purpose: Report failures as unreadable location
        fs::write(path, bytes).map_err(|e| ProbeError::Unreadable(format!("cannot write {location}: {}", e.kind())))
    }
}
