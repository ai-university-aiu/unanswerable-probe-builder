// Import interior mutability - Purpose: One store per container is kept
use std::cell::RefCell;
// Import the ordered map - Purpose: The cache of stores
use std::collections::BTreeMap;
// Import Arc from std - Purpose: Stores are shared
use std::sync::Arc;
// Import the stream helper - Purpose: Listings arrive as a stream
use futures::TryStreamExt;
// Import the builders - Purpose: One per platform
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, gcp::GoogleCloudStorageBuilder, path::Path as ObjectPath, ObjectStore, ObjectStoreExt};
// Import the error types - Purpose: Failures are unreadable locations
use crate::error_model::{Outcome, ProbeError};
// Import the storage seam and local storage - Purpose: Local paths behave as before
use crate::location_access::{location_access_is_cloud, location_access_too_large, ListedFile, LocalStorage, StorageAccess};

// Declare the listing limit - Purpose: The same bound as for local folders
const LIST_LIMIT: usize = 20_000;

// Define a parsed cloud address - Purpose: Its four parts
pub struct CloudLocation {
    // Field with the scheme - Purpose: gs, s3 or abfss
    pub scheme: String,
    // Field with the bucket or container - Purpose: Never empty
    pub container: String,
    // Field with the Azure account - Purpose: Only the long Azure form has one
    pub account: Option<String>,
    // Field with the path below the container - Purpose: May be empty
    pub path: String,
}

// Define the store factory - Purpose: Tests replace the real platforms
pub type StoreFactory = Box<dyn Fn(&CloudLocation) -> Outcome<Arc<dyn ObjectStore>>>;

// Define a function called cloud_storage_parse with an address - Purpose: Split and check it
pub fn cloud_storage_parse(location: &str) -> Outcome<CloudLocation> {
    // Define the refusal - Purpose: Name the address
    let bad = || ProbeError::Unreadable(format!("{location} is not a usable gs://, s3:// or abfss:// address"));
    // Split the scheme - Purpose: Only cloud forms are accepted
    let (scheme, rest) = location.split_once("://").filter(|_| location_access_is_cloud(location)).ok_or_else(bad)?;
    // Split the container from the path - Purpose: A trailing slash is dropped
    let (authority, path) = rest.trim_end_matches('/').split_once('/').unwrap_or((rest.trim_end_matches('/'), ""));
    // Split the Azure account - Purpose: container@account.dfs.core.windows.net
    let (container, account) = match authority.split_once('@') {
        // Arm for the long Azure form - Purpose: The account is the first label
        Some((container, host)) if scheme == "abfss" => (container, host.split('.').next().map(str::to_string)),
        // Arm for every other use of the sign - Purpose: Not a valid address
        Some(_) => return Err(bad()),
        // Arm for the short form - Purpose: No account
        None => (authority, None),
    };
    // Conditional block: empty or dotted parts - Purpose: Refuse rather than guess
    if container.is_empty() || (!path.is_empty() && path.split('/').any(|s| s.is_empty() || s == "." || s == "..")) { return Err(bad()); }
    // Return the parts - Purpose: Hand them to the caller
    Ok(CloudLocation { scheme: scheme.to_string(), container: container.to_string(), account, path: path.to_string() })
}

// Define a function called cloud_storage_environment_store with an address - Purpose: Open a store with the standard credential search of its platform
fn cloud_storage_environment_store(location: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Define the refusal - Purpose: The library text is not copied because it could name a credential file
    let fail = |_: object_store::Error| ProbeError::Unreadable(format!("the {} store for {} could not be set up; check the standard credential and region settings", location.scheme, location.container));
    // Conditional block: choose by scheme - Purpose: One builder per platform
    let store: Arc<dyn ObjectStore> = match location.scheme.as_str() {
        // Arm for Amazon - Purpose: Environment variables and attached identity
        "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(&location.container).build().map_err(fail)?),
        // Arm for Azure - Purpose: An account in the address wins
        "abfss" => {
            // Start from the environment - Purpose: Standard variables
            let builder = MicrosoftAzureBuilder::from_env().with_container_name(&location.container);
            // Add the account when named - Purpose: Otherwise the variable supplies it
            let builder = match &location.account { Some(account) => builder.with_account(account), None => builder };
            // Build the store - Purpose: Or refuse
            Arc::new(builder.build().map_err(fail)?)
        }
        // Arm for Google - Purpose: Honour the emulator variable of the Google libraries
        _ => {
            // Start from the environment - Purpose: Standard credential files
            let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(&location.container);
            // Read the emulator variable - Purpose: For local look-alikes only
            let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
            // Conditional block: an emulator is named - Purpose: Send no real credential
            if !emulator.trim().is_empty() {
                // Add the plain scheme when missing - Purpose: The variable may hold host and port only
                let base = if emulator.contains("://") { emulator.trim().to_string() } else { format!("http://{}", emulator.trim()) };
                // Make a placeholder credential - Purpose: Not a secret; it stops a search for a real one
                let placeholder = Arc::new(object_store::StaticCredentialProvider::new(object_store::gcp::GcpCredential { bearer: "local-emulator-placeholder".to_string() }));
                // Point at the emulator - Purpose: Unsigned requests
                builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(placeholder);
            }
            // Build the store - Purpose: Or refuse
            Arc::new(builder.build().map_err(fail)?)
        }
    };
    // Return the store - Purpose: Hand it to the adapter
    Ok(store)
}

// Define a function called cloud_storage_fail with a verb, address and error - Purpose: A safe reason without library text
fn cloud_storage_fail(verb: &str, location: &str, error: &object_store::Error) -> ProbeError {
    // Choose the reason - Purpose: Three plain cases
    let reason = match error {
        // Arm for a missing object - Purpose: The common case
        object_store::Error::NotFound { .. } => "the object was not found",
        // Arm for refused access - Purpose: Credentials
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => "access was denied or credentials are missing",
        // Arm for the rest - Purpose: Unreachable or odd
        _ => "the store could not be reached or refused the request",
    };
    // Return the error - Purpose: Exit three
    ProbeError::Unreadable(format!("cannot {verb} {location}: {reason}"))
}

// Define the cloud adapter - Purpose: Serves cloud addresses and local paths
pub struct CloudStorage {
    // Field with the factory - Purpose: Where stores come from
    factory: StoreFactory,
    // Field with the runtime - Purpose: Makes the asynchronous calls synchronous
    runtime: tokio::runtime::Runtime,
    // Field with the cache - Purpose: One store per scheme, account and container
    stores: RefCell<BTreeMap<String, Arc<dyn ObjectStore>>>,
}

// Implement the constructors and helpers - Purpose: Keep the trait short
impl CloudStorage {
    // Define a function called cloud_storage_new with a factory - Purpose: Build the adapter
    pub fn cloud_storage_new(factory: StoreFactory) -> Outcome<CloudStorage> {
        // Build a one thread runtime - Purpose: No worker threads are needed
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| ProbeError::Internal(e.to_string()))?;
        // Return the adapter - Purpose: With an empty cache
        Ok(CloudStorage { factory, runtime, stores: RefCell::new(BTreeMap::new()) })
    }

    // Define a function called cloud_storage_from_environment - Purpose: The adapter used by the program
    pub fn cloud_storage_from_environment() -> Outcome<CloudStorage> {
        // Use the real factory - Purpose: Standard credential search
        CloudStorage::cloud_storage_new(Box::new(cloud_storage_environment_store))
    }

    // Define a function called cloud_storage_open with a parsed address - Purpose: Reuse or open the store
    fn cloud_storage_open(&self, parsed: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Name the cache entry - Purpose: Scheme, account and container
        let key = format!("{}/{}/{}", parsed.scheme, parsed.account.as_deref().unwrap_or(""), parsed.container);
        // Conditional block: already open - Purpose: Reuse it
        if let Some(found) = self.stores.borrow().get(&key) { return Ok(found.clone()); }
        // Open a new store - Purpose: Ask the factory
        let store = (self.factory)(parsed)?;
        // Remember it - Purpose: For later calls
        self.stores.borrow_mut().insert(key, store.clone());
        // Return the store - Purpose: Hand it to the caller
        Ok(store)
    }

    // Define a function called cloud_storage_object with an address - Purpose: Open the store and name the object
    fn cloud_storage_object(&self, location: &str) -> Outcome<(Arc<dyn ObjectStore>, ObjectPath)> {
        // Parse the address - Purpose: Check its parts
        let parsed = cloud_storage_parse(location)?;
        // Define the refusal - Purpose: A container alone names no object
        let bad = || ProbeError::Unreadable(format!("{location} names no object"));
        // Conditional block: no object path - Purpose: Refuse
        if parsed.path.is_empty() { return Err(bad()); }
        // Convert the path - Purpose: The store rejects odd characters
        let path = ObjectPath::parse(&parsed.path).map_err(|_| bad())?;
        // Return both - Purpose: Ready for a request
        Ok((self.cloud_storage_open(&parsed)?, path))
    }
}

// Implement the storage seam - Purpose: Cloud forms here, everything else local
impl StorageAccess for CloudStorage {
    // Define reading - Purpose: Stop as soon as the limit is passed
    fn location_access_read(&self, location: &str, limit: u64) -> Outcome<Vec<u8>> {
        // Conditional block: a local path - Purpose: Unchanged behaviour
        if !location_access_is_cloud(location) { return LocalStorage.location_access_read(location, limit); }
        // Open the object - Purpose: Store and path
        let (store, path) = self.cloud_storage_object(location)?;
        // Run the download - Purpose: Piece by piece so that an oversize object is never held whole
        self.runtime.block_on(async {
            // Start the request - Purpose: Map failures to exit three
            let mut stream = store.get(&path).await.map_err(|e| cloud_storage_fail("read", location, &e))?.into_stream();
            // Start the buffer - Purpose: Filled below
            let mut bytes = Vec::new();
            // Loop block: take each piece - Purpose: Until the end or the limit
            while let Some(piece) = stream.try_next().await.map_err(|e| cloud_storage_fail("read", location, &e))? {
                // Conditional block: too large - Purpose: Refuse at once
                if bytes.len() as u64 + piece.len() as u64 > limit { return Err(location_access_too_large(location, limit)); }
                // Keep the piece - Purpose: In order
                bytes.extend_from_slice(&piece);
            }
            // Return the bytes - Purpose: Hand them to the core
            Ok(bytes)
        })
    }
    // Define listing - Purpose: Every object below a prefix
    fn location_access_list(&self, root: &str) -> Outcome<Vec<ListedFile>> {
        // Conditional block: a local path - Purpose: Unchanged behaviour
        if !location_access_is_cloud(root) { return LocalStorage.location_access_list(root); }
        // Parse the root - Purpose: Container and prefix
        let parsed = cloud_storage_parse(root)?;
        // Build the optional prefix - Purpose: Empty lists the container
        let prefix = if parsed.path.is_empty() { None } else { Some(ObjectPath::parse(&parsed.path).map_err(|_| ProbeError::Unreadable(format!("{root} has a path the store cannot accept")))?) };
        // Open the store - Purpose: For the listing
        let store = self.cloud_storage_open(&parsed)?;
        // Build the start to cut from names - Purpose: Relative names below the root
        let start = if parsed.path.is_empty() { String::new() } else { format!("{}/", parsed.path) };
        // Run the listing - Purpose: Bounded in length
        let found = self.runtime.block_on(async {
            // Start the stream - Purpose: Sorted later by the reader
            let mut stream = store.list(prefix.as_ref());
            // Start the list - Purpose: Filled below
            let mut found = Vec::new();
            // Loop block: take each object - Purpose: Until the end or the bound
            while let Some(meta) = stream.try_next().await.map_err(|e| cloud_storage_fail("list", root, &e))? {
                // Take the full key - Purpose: Below the container
                let key = meta.location.to_string();
                // Take the name below the root - Purpose: The same shape as local names
                let name = key.strip_prefix(&start).unwrap_or(&key).to_string();
                // Conditional block: hidden entries - Purpose: Skipped like local hidden files
                if name.split('/').any(|s| s.starts_with('.')) { continue; }
                // Conditional block: too many objects - Purpose: Refuse
                if found.len() >= LIST_LIMIT { return Err(ProbeError::Unreadable(format!("{root} holds more than {LIST_LIMIT} objects"))); }
                // Record the object - Purpose: Its address drops the last slash of the root
                found.push(ListedFile { location: format!("{}/{name}", root.trim_end_matches('/')), name, size: meta.size, linked: false });
            }
            // Return the list - Purpose: Hand it out of the block
            Ok::<_, ProbeError>(found)
        })?;
        // Conditional block: nothing below the root - Purpose: Like a missing folder
        if found.is_empty() { return Err(ProbeError::Unreadable(format!("cannot list {root}: nothing was found under it"))); }
        // Return the objects - Purpose: Hand them to the reader
        Ok(found)
    }
    // Define writing - Purpose: One whole object
    fn location_access_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: a local path - Purpose: Unchanged behaviour
        if !location_access_is_cloud(location) { return LocalStorage.location_access_write(location, bytes); }
        // Open the object - Purpose: Store and path
        let (store, path) = self.cloud_storage_object(location)?;
        // Upload - Purpose: Map failures to exit three
        self.runtime.block_on(store.put(&path, bytes.to_vec().into())).map(|_| ()).map_err(|e| cloud_storage_fail("write", location, &e))
    }
}
