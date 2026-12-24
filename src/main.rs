// Import the entry point and storage - Purpose: The program is a thin shell over the library
use unanswerable_probe_builder::{command_line::command_line_run, location_access::StorageAccess};
// Import output writing - Purpose: Avoid a crash on a closed pipe
use std::io::Write;

// Compile the next function only without the feature - Purpose: The default build is local only
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_storage - Purpose: Local files
fn main_storage() -> Result<Box<dyn StorageAccess>, String> {
    // Return local storage - Purpose: No network code exists
    Ok(Box::new(unanswerable_probe_builder::location_access::LocalStorage))
}

// Compile the next function only with the feature - Purpose: Cloud addresses as well
#[cfg(feature = "cloud_storage")]
// Define a function called main_storage - Purpose: Local files and the three clouds
fn main_storage() -> Result<Box<dyn StorageAccess>, String> {
    // Build the cloud adapter - Purpose: Uses the standard credential search of each platform
    let storage = unanswerable_probe_builder::cloud_storage::CloudStorage::cloud_storage_from_environment();
    // Return it or the reason - Purpose: A failure here is internal
    storage.map(|s| Box::new(s) as Box<dyn StorageAccess>).map_err(|e| format!("{e:?}"))
}

// Define the main function - Purpose: Run the command and exit with its code
fn main() {
    // Collect the arguments - Purpose: Unusual bytes are replaced rather than crashing
    let arguments: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // Prepare the buffers - Purpose: Printed at the end
    let (mut out, mut err) = (String::new(), String::new());
    // Run the command - Purpose: Or report that storage could not start
    let code = match main_storage() { Ok(storage) => command_line_run(&arguments, storage.as_ref(), &mut out, &mut err), Err(e) => { err = e; 4 } };
    // Print errors - Purpose: Ignore a closed pipe
    let _ = std::io::stderr().write_all(err.as_bytes());
    // Print results - Purpose: Ignore a closed pipe
    let _ = std::io::stdout().write_all(out.as_bytes());
    // Exit with the code - Purpose: The documented contract
    std::process::exit(code);
}
