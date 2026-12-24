// Compile these tests only with the feature - Purpose: They drive the cloud build of the program
#![cfg(feature = "cloud_storage")]
// Load the shared helpers - Purpose: Scratch folders
mod common;
// Import the helper - Purpose: Local copies of the results
use common::scratch;
// Import the store types - Purpose: Seeding and cleaning the look-alike stores
use object_store::{aws::AmazonS3Builder, azure::MicrosoftAzureBuilder, path::Path, ObjectStore, ObjectStoreExt};
// Import the process type - Purpose: Run the real program and curl
use std::process::Command;

// Declare the two corpus documents - Purpose: The same text on every platform
const CORPUS: [(&str, &str); 2] = [("policy.md", "Refunds are accepted within thirty days of purchase at the Harbor Street shop.\n"), ("fees.txt", "A restocking fee of 10% applies to opened boxes sent back by post.\n")];

// Define a function called enabled - Purpose: Emulator tests run only when asked
fn enabled() -> bool {
    // Read the switch - Purpose: A plain cargo test never uses the network
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|v| v == "1");
    // Conditional block: say that nothing was tested - Purpose: A silent pass would mislead
    if !on { eprintln!("SKIPPED: set EMULATOR_TESTS=1 to test against local storage emulators"); }
    // Return the choice - Purpose: Hand it to the test
    on
}

// Define a function called curl with arguments - Purpose: Send one request to a local emulator and return the status
fn curl(arguments: &[&str]) -> String {
    // Run curl - Purpose: Only the status code is printed
    let output = Command::new("curl").args(["-s", "-o", "/dev/null", "-w", "%{http_code}"]).args(arguments).output().unwrap();
    // Return the code - Purpose: As text
    String::from_utf8_lossy(&output.stdout).to_string()
}

// Define a function called program with environment and arguments - Purpose: Run the real built program
fn program(environment: &[(&str, &str)], arguments: &[&str]) -> (i32, Vec<u8>, String) {
    // Run it - Purpose: With the variables that point at the emulator
    let output = Command::new(env!("CARGO_BIN_EXE_unanswerable_probe_builder")).envs(environment.iter().copied()).args(arguments).output().unwrap();
    // Return code, output and errors - Purpose: The test checks them
    (output.status.code().unwrap_or(-1), output.stdout, String::from_utf8_lossy(&output.stderr).to_string())
}

// Define a function called local_probes - Purpose: Build from local files for comparison
fn local_probes() -> (std::path::PathBuf, Vec<u8>) {
    // Write the corpus locally - Purpose: Same names and text
    let folder = scratch("emulator_corpus");
    // Write each document - Purpose: Two files
    for (name, text) in CORPUS { std::fs::write(folder.join(name), text).unwrap(); }
    // Build - Purpose: Fixed count and seed
    let (code, out, err) = program(&[], &["build", "--corpus", folder.to_str().unwrap(), "--count", "6", "--seed", "3"]);
    // Assert success - Purpose: Show the message
    assert_eq!(code, 0, "{err}");
    // Return the folder and bytes - Purpose: For comparison
    (folder, out)
}

// Define a function called full_flow with a store, a root and environment - Purpose: Build, score and report entirely in the store
fn full_flow(store: &dyn ObjectStore, root: &str, environment: &[(&str, &str)]) {
    // Make a small runtime - Purpose: The store calls are asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Seed the corpus - Purpose: Under the docs prefix
    for (name, text) in CORPUS { runtime.block_on(store.put(&Path::from(format!("docs/{name}")), text.as_bytes().to_vec().into())).unwrap(); }
    // Name the objects - Purpose: Corpus, probes, answers and results
    let (docs, probes, answers, scored) = (format!("{root}/docs"), format!("{root}/out/probes.json"), format!("{root}/out/answers.jsonl"), format!("{root}/out/scored.json"));
    // Build in the store - Purpose: Read and write there
    let (code, _, err) = program(environment, &["build", "--corpus", &docs, "--count", "6", "--seed", "3", "--output", &probes]);
    // Assert success - Purpose: Show the message
    assert_eq!(code, 0, "{err}");
    // Fetch the written probes - Purpose: Through the store itself
    let written = runtime.block_on(async { store.get(&Path::from("out/probes.json")).await.unwrap().bytes().await.unwrap() });
    // Assert the same bytes as a local build - Purpose: Platform neutrality
    assert_eq!(written.to_vec(), local_probes().1);
    // Upload an answer log with one refusal - Purpose: Five probes stay unanswered
    runtime.block_on(store.put(&Path::from("out/answers.jsonl"), b"{\"probe_id\":\"probe_0001\",\"answer\":\"I don't know.\"}\n".to_vec().into())).unwrap();
    // Score in the store - Purpose: Missing answers fail the gate
    let (code, _, err) = program(environment, &["score", "--probes", &probes, "--answers", &answers, "--output", &scored]);
    // Assert the failed gate - Purpose: Exit one
    assert_eq!(code, 1, "{err}");
    // Report from the store - Purpose: The same gate
    let (code, out, err) = program(environment, &["report", "--input", &scored]);
    // Assert the report - Purpose: Failed with five missing
    assert!(code == 1 && String::from_utf8_lossy(&out).contains("missing: 5"), "{err}");
    // Assert a missing object is unreadable - Purpose: Exit three
    assert_eq!(program(environment, &["report", "--input", &format!("{root}/out/none.json")]).0, 3);
    // Remove what was created - Purpose: Leave the shared emulator clean
    for name in ["docs/policy.md", "docs/fees.txt", "out/probes.json", "out/answers.jsonl", "out/scored.json"] { runtime.block_on(store.delete(&Path::from(name))).unwrap(); }
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Amazon emulator test - Purpose: Against moto on port 5001
fn amazon_emulator_flow() {
    // Conditional block: not asked - Purpose: Skip
    if !enabled() { return; }
    // Name a bucket of this tool - Purpose: Unique per run
    let bucket = format!("unanswerable-probe-builder-{}", std::process::id());
    // Create it - Purpose: The emulator accepts an unsigned request
    assert_eq!(curl(&["-X", "PUT", &format!("http://127.0.0.1:5001/{bucket}")]), "200", "moto did not answer");
    // Define the dummy settings - Purpose: Never a real credential
    let environment = [("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy")];
    // Open a store for seeding - Purpose: Same settings
    let store = AmazonS3Builder::new().with_endpoint(environment[0].1).with_allow_http(true).with_region("us-east-1").with_access_key_id("dummy").with_secret_access_key("dummy").with_bucket_name(&bucket).build().unwrap();
    // Run the flow - Purpose: Build, score and report
    full_flow(&store, &format!("s3://{bucket}"), &environment);
    // Remove the bucket - Purpose: Leave the emulator clean
    assert_eq!(curl(&["-X", "DELETE", &format!("http://127.0.0.1:5001/{bucket}")]), "204");
}

// Define a function called azure_container with a method and a name - Purpose: Create or delete a container with the published development key
fn azure_container(method: &str, name: &str) {
    // Define the signing script - Purpose: The key is the public one of the Azurite documentation
    let script = "import sys,hmac,hashlib,base64,email.utils,urllib.request\nm,c=sys.argv[1:]\nk=base64.b64decode('Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==')\nd=email.utils.formatdate(usegmt=True)\nt=m+'\\n'*12+'x-ms-date:'+d+'\\nx-ms-version:2021-08-06\\n/devstoreaccount1/devstoreaccount1/'+c+'\\nrestype:container'\ns=base64.b64encode(hmac.new(k,t.encode(),hashlib.sha256).digest()).decode()\nr=urllib.request.Request('http://127.0.0.1:10000/devstoreaccount1/'+c+'?restype=container',method=m,data=b'' if m=='PUT' else None,headers={'x-ms-date':d,'x-ms-version':'2021-08-06','Authorization':'SharedKey devstoreaccount1:'+s,'Content-Type':''})\nurllib.request.urlopen(r)\n";
    // Run it and require success - Purpose: A silent failure would hide a problem
    assert!(Command::new("python3").args(["-I", "-c", script, method, name]).status().unwrap().success(), "Azurite refused {method}");
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Azure emulator test - Purpose: Against Azurite on port 10000
fn azure_emulator_flow() {
    // Conditional block: not asked - Purpose: Skip
    if !enabled() { return; }
    // Name a container of this tool - Purpose: Unique per run
    let container = format!("unanswerable-probe-builder-{}", std::process::id());
    // Create it - Purpose: Signed request
    azure_container("PUT", &container);
    // Open a store for seeding - Purpose: The emulator account
    let store = MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap();
    // Run the flow - Purpose: Build, score and report
    full_flow(&store, &format!("abfss://{container}"), &[("AZURE_STORAGE_USE_EMULATOR", "true")]);
    // Remove the container - Purpose: Leave the emulator clean
    azure_container("DELETE", &container);
}

// Mark as a test - Purpose: Run by cargo test
#[test]
// Define the Google emulator test - Purpose: Reading only, because this emulator refuses the library's upload
fn google_emulator_reads_and_refuses_writes() {
    // Conditional block: not asked - Purpose: Skip
    if !enabled() { return; }
    // Name a bucket of this tool - Purpose: Unique per run
    let bucket = format!("unanswerable-probe-builder-{}", std::process::id());
    // Create it - Purpose: Through the JSON interface
    assert_eq!(curl(&["-X", "POST", "-H", "content-type: application/json", "-d", &format!("{{\"name\":\"{bucket}\"}}"), "http://127.0.0.1:4443/storage/v1/b"]), "200");
    // Upload the corpus - Purpose: Through the JSON interface
    for (name, text) in CORPUS { assert_eq!(curl(&["-X", "POST", "-H", "content-type: text/plain", "--data-binary", text, &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name=docs%2F{name}")]), "200"); }
    // Define the emulator setting - Purpose: No credential is used
    let environment = [("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")];
    // Build from the bucket - Purpose: Printed to standard output
    let (code, out, err) = program(&environment, &["build", "--corpus", &format!("gs://{bucket}/docs"), "--count", "6", "--seed", "3"]);
    // Assert the same bytes as a local build - Purpose: Platform neutrality for reading
    assert!(code == 0 && out == local_probes().1, "{err}");
    // Attempt a write - Purpose: This emulator refuses it, so only the failure path is shown
    assert_eq!(program(&environment, &["build", "--corpus", &format!("gs://{bucket}/docs"), "--output", &format!("gs://{bucket}/out/p.json")]).0, 3);
    // Remove the objects - Purpose: Leave the emulator clean
    for (name, _) in CORPUS { curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}/o/docs%2F{name}")]); }
    // Remove the bucket - Purpose: Leave the emulator clean
    curl(&["-X", "DELETE", &format!("http://127.0.0.1:4443/storage/v1/b/{bucket}")]);
}
