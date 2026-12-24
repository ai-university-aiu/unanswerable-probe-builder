// Compile these tests only with the feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Import the cloud adapter - Purpose: The unit under test
use unanswerable_probe_builder::cloud_storage::{cloud_storage_parse, CloudStorage};
// Import the storage seam - Purpose: The adapter implements it
use unanswerable_probe_builder::location_access::StorageAccess;
// Import the store types - Purpose: A pretend store in memory
use object_store::{memory::InMemory, ObjectStore};
// Import Arc from std - Purpose: Share the pretend store
use std::sync::Arc;

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test of address parsing - Purpose: Three forms and their mistakes
fn addresses_are_parsed() {
    // Parse the long Azure form - Purpose: Container and account
    let parsed = cloud_storage_parse("abfss://box@acct.dfs.core.windows.net/a/b.json").unwrap();
    // Assert the parts - Purpose: Each in its place
    assert_eq!((parsed.scheme.as_str(), parsed.container.as_str(), parsed.account.as_deref(), parsed.path.as_str()), ("abfss", "box", Some("acct"), "a/b.json"));
    // Assert bad addresses are refused - Purpose: Empty names and dotted segments
    for bad in ["s3://", "s3:///x", "gs://b/../x", "gs://b/a//b", "ftp://b/x", "abfss://@acct.dfs.core.windows.net/x"] {
        // Assert the refusal - Purpose: Name the address
        assert!(cloud_storage_parse(bad).is_err(), "{bad}");
    }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define a test with a pretend store - Purpose: Write, list below a prefix and read with a limit
fn pretend_store_round_trip() {
    // Make the shared memory store - Purpose: All containers use it
    let memory: Arc<dyn ObjectStore> = Arc::new(InMemory::new());
    // Build the adapter around it - Purpose: No network
    let storage = CloudStorage::cloud_storage_new(Box::new(move |_| Ok(memory.clone()))).unwrap();
    // Write two objects - Purpose: One under the prefix and one beside it
    storage.location_access_write("s3://b/docs/sub/a.txt", b"hello").unwrap();
    // Write the neighbour - Purpose: It must not be listed
    storage.location_access_write("s3://b/docs2/z.txt", b"no").unwrap();
    // List the prefix - Purpose: Names are relative
    let files = storage.location_access_list("s3://b/docs/").unwrap();
    // Assert the listing - Purpose: One file with its size and address
    assert_eq!(files.iter().map(|f| (f.name.as_str(), f.location.as_str(), f.size)).collect::<Vec<_>>(), [("sub/a.txt", "s3://b/docs/sub/a.txt", 5)]);
    // Assert reading within the limit - Purpose: The bytes come back
    assert_eq!(storage.location_access_read("s3://b/docs/sub/a.txt", 5).unwrap(), b"hello");
    // Assert the limit - Purpose: One byte too many is refused
    assert!(storage.location_access_read("s3://b/docs/sub/a.txt", 4).is_err());
    // Assert an empty prefix is unreadable - Purpose: Like a missing folder
    assert!(storage.location_access_list("s3://b/nothing").is_err());
}
