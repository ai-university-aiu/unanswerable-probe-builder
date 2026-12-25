# Unanswerable Probe Builder

Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)

Builds test questions that your documents provably cannot answer, and checks that a grounded assistant refuses them. No model is called.

## Why

A question such as "What is the capital of Mars?" is refused by almost any assistant. The harder test looks answerable: your own policy sentence with "thirty days" changed to another number.

## What it does

* **build** reads a folder of text, markdown and JSON files and writes two kinds of probe:
  * `near_miss`: a real sentence with one number, month, weekday or name changed to a value found nowhere in the folder, keeping percentages at or below 100 and shares such as 0.8 at or below 1 (a longer name keeps its last word, so "Harbor Street" becomes an invented name plus "Street");
  * `absent_term`: a templated question about a topic whose words appear nowhere in the folder.
* **score** reads your assistant's answers and marks each `refused`, `unclear` or `answered_confidently` by editable phrase rules.
* **report** prints the result.

Each probe records what was looked up and not found. The same folder and seed give the same bytes.

## Use

```
cargo build --release
B=target/release/unanswerable_probe_builder
$B build --corpus docs/ --count 50 --seed 7 --output /tmp/probes.json
# ask your assistant each question; write one line per probe:
#   {"probe_id": "probe_0001", "answer": "..."}
$B score --probes /tmp/probes.json --answers answers.jsonl --phrases refusal.example.json --output /tmp/scored.json
$B report --input /tmp/scored.json --format text
```

Options: `--terms topics.json` adds your own topics; `--fail_on_unclear` makes unclear answers fail the gate.

| Exit code | Meaning |
|---|---|
| 0 | success |
| 1 | failed gate (a confident or missing answer), or no probe could be built |
| 2 | configuration or schema error |
| 3 | unreadable input or location |
| 4 | internal error |

File shapes are in [schemas](schemas/); recorded examples are in [conformance](conformance/).

## Cloud storage (optional)

`cargo build --release --features cloud_storage` adds `gs://`, `s3://` and `abfss://` locations, using each platform's standard credential search. The default build handles local paths only.

| Platform | Tested with | Real cloud |
|---|---|---|
| Local, Linux | real files | not applicable |
| Amazon S3 | moto emulator, read and write | not tested |
| Azure Blob | Azurite emulator, read and write | not tested |
| Google Cloud Storage | fake-gcs-server emulator, read; it refuses the upload | not tested; real writes untested |

`STORAGE_EMULATOR_HOST` is for local test emulators only: it turns real Google credentials off. Emulator tests run with `EMULATOR_TESTS=1 cargo test --all-features`.

## Limits

* Proofs are about words and numbers, not meaning. Synonyms, verb forms and unit changes are not detected.
* Name detection is a simple rule, so some near misses are weak, especially in documents full of program names. Review the probes before relying on them.
* A folder over 64 MiB of readable text is refused.
* Scoring is phrase matching in English and can misread answers. It does not judge quality.
* It does not run your assistant.

## Related work

[promptfoo](https://github.com/promptfoo/promptfoo) has a pattern-based `is-refusal` assertion, and several research projects generate unanswerable questions with a model. This tool covers the narrow part not found elsewhere: model-free questions with a lookup proof. See the [prior-art record](docs/1_Definition_v1.txt).

## Documents

The seven design documents are in [docs](docs/) and the announcing paper is in [paper](paper/).

## License

Apache-2.0.
