# Windows release-candidate runbook

[繁體中文](release-candidate-runbook.zh-TW.md) · [Developer index](../development/README.md)

Do not tag or publish a final version until the prepublication checks below
have recorded passes and the release owner approves. A local unsigned/dirty
smoke artifact is never a publishable candidate. The configured production
`/releases/latest/` endpoint can only be tested for 0.3.0 after a public,
non-prerelease Release exists; treat that as a postpublication check and
withdraw `latest.json` if it fails.

## Build and provenance

1. Review release notes, known issues, third-party notices, FFmpeg licensing
   and the pinned model's redistribution/training provenance.
2. Commit all intended source and use a clean checkout of the exact revision.
3. Configure the long-lived updater private key corresponding to the embedded
   public key. Keep it outside the repository and artifact directory. For a
   signed Windows build, also configure a trusted code-signing certificate and
   timestamp URL; these are optional for the disclosed unsigned-public path.
4. Run `./scripts/Build-ReleaseCandidate.ps1 -AllowUnsignedPublicRelease` for
   the free unsigned-public path, or omit the switch for a CA-signed build.
   `-AllowUnsignedLocalSmoke` is never publishable. Retain test output, Git
   commit and complete artifact directory. Verify updater cryptographic
   signature, `SHA256SUMS.txt`, `build-provenance.json`, and the recorded
   `releaseMode`. For signed builds also verify both Authenticode signatures,
   Publisher and timestamp. Do not modify files after checksums are generated.
5. For an unsigned-public release, prominently state that Windows Authenticode
   signing is absent and a Windows trust warning may occur; do not claim a
   verified Publisher or instruct users to disable protection. Upload the
   installer and its `.sig` under the URL named by `latest.json`. Publish
   `latest.json` only after the installer is reachable and verified. The
   currently configured `/releases/latest/` endpoint requires a published,
   non-prerelease GitHub Release, not a draft or prerelease.

## Windows acceptance record

Record OS build, account/VM, GPU/driver, source commit, artifact checksum,
date, tester, actual results and evidence locations. Run the lifecycle script
in a disposable account/VM, never an account containing real Beatforge data.

On 2026-10-17, the user reported that all local acceptance checks below passed.
This is a user report, not independently collected evidence: the Windows build,
test-account details, exact artifact/checksum for those checks, and screenshots
or logs were not supplied. The production GitHub update endpoint cannot be
marked as tested before publication.

| Check | Result / evidence |
| --- | --- |
| Install; record actual Publisher/SmartScreen behavior for signed or unsigned mode | User-reported pass on 2026-10-17; exact prompt/evidence not attached. |
| First launch and runtime/model setup | User-reported pass on 2026-10-17; evidence not attached. |
| Generate at least one test beatmap | User-reported pass on 2026-10-17; evidence not attached. |
| Validation result and warnings are understandable | User-reported pass on 2026-10-17; evidence not attached. |
| Preview and osu! import; inspect editor audio/timing | User-reported pass on 2026-10-17; evidence not attached. |
| Export diagnostics and inspect for song/private data | User-reported pass on 2026-10-17; evidence not attached. |
| Reinstall preserves settings, models, jobs and outputs | User-reported pass on 2026-10-17; evidence not attached. |
| Uninstall preserves user data and removes program | User-reported pass on 2026-10-17; evidence not attached. |
| Older version to newer updater-signed artifact from real HTTPS endpoint | User reported pass on 2026-10-17: `0.0.9` → `0.1.0` via isolated `https://localhost:48765/latest.json`. Local bundle: `artifacts/update-acceptance/localhost-20261016` (ignored); target installer SHA-256 `561f406708bc1ce383dc353f3c9d54d6e4f5769bb11eb48bb7b5b0b6959cfd7d`. Windows build, test-account details, and screenshots/logs not yet attached. Production GitHub endpoint remains untested until publication. |
| Interrupted update/download and offline recovery | User-reported pass on 2026-10-17; evidence not attached. |
| Downgrade/future-schema rejection without data writes | User-reported pass on 2026-10-17; evidence not attached. |

For updater acceptance, use two distinct SemVer builds and the actual embedded
public key; changing `latest.json` alone is not an update test. Keep the older
installer, both manifests and an export/backup of app data for recovery.

For 0.2.0, the isolated update check used `artifacts/update-acceptance/Beatforge-0.1.0-to-0.2.0-20261105-032102.zip`. On 2026-11-05, the user reported that the normal update, interrupted download, and offline recovery/retry all passed in an everyday Windows account. The user chose to waive a disposable-account/VM rerun as a 0.2.0 requirement. This did not cover clean-environment installation, and screenshots or logs have not been supplied; the production GitHub updater endpoint still needs separate verification. The disposable-environment restriction for the lifecycle script above remains in force.

For 0.3.0, the unsigned local acceptance installer was built from clean commit `8e0144c0355200c1db1bf85c85fe3e1d626d0313` with SHA-256 `35342ea3ab361aa1171462d2b12d762e1a1ed7ea79c1a96f17db974ffc022e31`. The user reported no functional problems on another device and, after further testing, explicitly accepted the 0.3-09 integration and hardware scope. Individual clean-profile, repair, console, and model/LoRA evidence was not supplied. The production updater endpoint and public release decision remain under 0.3-10.

Use the [isolated HTTPS updater acceptance procedure](update-acceptance.md) to
prepare and verify the two-version test without changing the production endpoint.

### 0.3-10 release preparation record (2026-12-24 UTC)

| Item | Current record | Before publication |
| --- | --- | --- |
| Bilingual guidance, model/LoRA matrix, third-party notices, known issues, release notes | Updated for 0.3.0; model-card labels and unclear V30/V31 terms are documented. | Rerun documentation, license, and full release gates from the final commit. |
| Cross-device feature acceptance | The user accepted 0.3-09; the installer above is a local acceptance artifact, not a public build. | Repeat relevant hardware checks if the final commit changes executable behavior. |
| Clean Windows installer lifecycle | The second device was tested, but a new account/VM and install, reinstall, uninstall record were not confirmed. | In a **disposable account/VM without existing Beatforge installation or data**, run `./scripts/Test-WindowsInstallerLifecycle.ps1 -ArtifactDirectory <candidate-artifact-directory> -DisposableEnvironment -AllowUnsigned` (last switch only for an unsigned candidate). Save JSON, Windows build, account/VM, tester, and screenshots/logs. |
| Production updater endpoint | On 2026-12-24 UTC, the configured `https://github.com/RRJJ0/Beatforge/releases/latest/download/latest.json` returned `version: 0.2.0` with a `v0.2.0` installer URL. This only confirms the old endpoint can be read. | Once the 0.3.0 files and signatures are in place, update from an older build through the **production endpoint** and record versions, signature check, data preservation, and evidence. |
| V30/V31 weight terms | Upstream model cards do not provide clear weight terms. The app accepts only user-obtained manual import and does not download, mirror, or bundle these weights. LoRA MIT labels do not cover base weights. | Record the release owner's decision to publish import under this boundary or adjust the public scope. Manual import does not establish permission. |
| Public candidate and publication | Only the unsigned `8e0144c` local acceptance build exists. | Build from a clean final commit with a securely retained updater key matching the embedded public key; verify checksums, signatures, licenses, and FFmpeg, then decide under this runbook. |

The lifecycle script installs, launches, reinstalls, and uninstalls the app and leaves test data for inspection. Do not run it in an everyday account. The production endpoint still serves 0.2.0 before 0.3.0 publication, so 0.3.0 updating cannot be marked passed yet.

## Rollback and repair

If a candidate fails, stop publishing its manifest and preserve the complete
artifact and evidence. Restore the last known-good installer only when its
version is not older than the local data schema; the app intentionally blocks
unsafe downgrades. Never delete `%APPDATA%\com.beatforge.desktop` to make an
old build start. Instead, back up that directory and use a fixed forward
version or a reviewed data migration. Runtime/model failures can be retried
from Models; a verified cache may be reused offline. For installer repair,
rerun the same verified version and confirm history/output preservation.

Record final release approval separately; the build script cannot attest to
GUI behavior, osu! editor quality or public update availability.
