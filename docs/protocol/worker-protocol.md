# Beatforge Worker Protocol v2

Beatforge desktop core and generation workers communicate over JSON Lines. Each message is one UTF-8 JSON object followed by `\n`. Worker stdout is reserved for protocol messages; diagnostics belong on stderr.

## Transport rules

- Current `protocol_version` is `2`; the bundled production worker version is `17`. Older workers are rejected explicitly.
- Maximum message size is 64 KiB.
- Unknown versions, malformed JSON, and events for the wrong job terminate the worker.
- The desktop core starts one worker at a time and writes exactly one `start_job` command to stdin.
- Progress events reset the worker inactivity timeout.
- Cancellation is requested with a versioned `cancel_job` frame. Rust waits briefly for a graceful exit, then terminates and reaps the process tree.

## Start job

```json
{"protocolVersion":2,"type":"start_job","jobId":"BF-123","audioPath":"D:\\Music\\song.mp3","outputPath":"C:\\...\\jobs\\BF-123","title":"Song","artist":"Artist","model":"Mapperatorinator Standard","difficulty":5.2,"scenario":"success"}
```

`scenario` is part of the phase 3 mock worker only. Supported values are `success`, `failure`, `oom`, `hang`, `crash`, and `malformed`.

Production commands use snake-case protocol fields and contain only adapter-approved absolute paths, the pinned source/model identities, detected GPU metadata, whitelisted difficulty `configs`, and optional background/video paths staged below the managed job directory. A video start time is an integer from 0 to 3,600,000 ms. Vue cannot supply a checkpoint or output path.

An optional LoRA adds `lora_id`, `lora_version`, `lora_source`, and the verified managed `lora_path` to the production command. The command also carries `models_root` so the worker can check exact model and adapter locations. Rust checks the base-model allowlist, pinned version/source, exact managed path, and every file hash when creating, retrying, regenerating, comparing, and dispatching a job. The worker checks the same official file sizes and hashes before inference and rejects incompatible adapter metadata. Missing LoRA fields are `null` for base-only jobs. Each job accepts at most one LoRA.

Each production difficulty config includes `request_schema_version`, shared `creator`, `title_unicode`, `artist_unicode`, `source`, and public `tags`, plus optional per-difficulty `hp_drain_rate`, `overall_difficulty`, `slider_multiplier`, and `slider_tick_rate`. The current UI sends request schema `2`; requests saved before 0.2.0 deserialize as schema `1`. A missing numeric value inherits the reference beatmap when present, otherwise the pinned V32 default. Schema `2` uses an empty `Source` when omitted; schema `1` keeps the original reference-source behavior. Unknown config fields and invalid values are rejected before inference.

`configs` contains one entry per requested difficulty (up to eight); `config` repeats the first entry for the single-difficulty path. Rust persists the original request before launching the worker. A retry reads that stored request, then validates and adapts it again under the pinned source/model identities. The worker applies shared metadata and per-difficulty values before upstream `compile_args`, so the settings can affect both generation and the exported `.osu`. Without a reference, omitted HP/OD/slider multiplier/slider tick rate use V32 defaults `5`/`8`/`1.4`/`1`.

## Progress

```json
{"type":"progress","protocol_version":2,"job_id":"BF-123","stage":"generating","percent":62,"message":"Generating hit objects"}
```

## Completed

```json
{"type":"completed","protocol_version":2,"job_id":"BF-123","output_path":"C:\\...\\result.osz","warnings":[],"provenance":{"schema_version":2,"job_id":"BF-123","reproduction_key":"sha256...","source":{"mapperatorinator_commit":"0e2b...","worker_version":"17","protocol_version":2},"model":{"package":"mapperatorinator-v32-standard","version":"32..."},"lora":null,"runtime":{"pytorch_version":"2.10.0+cu128","cuda_runtime":"13.0","device":"cuda","precision":"bf16"},"parameters":{"seed":12345,"repair_generated_output":true},"settings":{"slider_multiplier":{"requested":1.6,"applied":1.6,"origin":"explicit"}},"input":{"audio":{"sha256":"..."}},"output":{"sha256":"..."},"timing":{"elapsed_seconds":123.4},"known_limitations":["osu!standard only"],"output_sanitization":{"enabled":true,"defaulted_non_positive_slider_lengths":0,"defaulted_non_positive_slider_svs":0,"dropped_out_of_order_groups":0}}}
```

`provenance` is required for the production worker and omitted by the mock worker. Rust stores it in the job's existing `result_json` column before changing the job to `completed`. A missing or unpersistable production record is a terminal protocol failure.

Provenance schema `2` adds `settings` with requested (including `null`), applied, and origin (`explicit`, `reference`, `upstream_default`, or `fallback`) for each public metadata and difficulty field. Multi-difficulty jobs retain this per-difficulty provenance inside `difficulties`; schema `1` historical records remain readable.

For LoRA jobs, `provenance.lora` records package ID, version, and official source; base-only jobs record `null`. The reproduction key and in-process model cache distinguish base-only and LoRA runs. A comparison with the same base model may select a different LoRA or none.

Before sending `completed`, the production worker opens the final `.osz` and compares each `.osu` to its own effective metadata and numeric settings. It checks the no-reference V32 numeric defaults as well. A missing difficulty, invalid scalar, or mismatch fails the job. The Rust validator then checks archive paths, referenced assets, beatmap structure, and gameplay semantics before publishing a validated artifact. For multi-difficulty jobs, generation or validation may exclude a failed member; the corresponding `difficulties` entry records its status and warnings identify exclusions. A validated result does not assert mapping quality.

## Failed

```json
{"type":"failed","protocol_version":2,"job_id":"BF-123","code":"CUDA_OUT_OF_MEMORY","message":"GPU memory is insufficient for this job","recoverable":true}
```

## Process lifecycle

1. Vue calls the typed `create_job` Tauri command.
2. Rust validates and stores the request in SQLite with `queued` status.
3. The process manager starts the next subprocess and records its PID.
4. stdout events update SQLite and are forwarded to Vue as `job-event` events.
5. stderr is appended to `logs/job-<id>.log`.
6. Completion, failure, cancellation, timeout, protocol errors, and unexpected exits become terminal job states.
7. Jobs left active during application shutdown are marked `interrupted` and can be retried.

