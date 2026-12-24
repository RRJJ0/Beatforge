# Beatforge user guide

[繁體中文](guide.zh-TW.md) · [Home](../../README.md)

This page describes the **0.3.0 release candidate**. Check GitHub Releases for
the version currently published.

## Install and prepare

Download the Windows x64 installer from the project's GitHub Releases when a
release is available. Verify its SHA-256 against the accompanying
`SHA256SUMS.txt`. A release marked **Windows Authenticode unsigned** has no
verified Windows Publisher; it may be warned about or blocked under your
system policy. Do not disable Windows protections for this app.

Launch Beatforge and open **Models**. Follow the status and installation or
repair actions for the pinned runtime and the models you want. V32-mini and V32
can be downloaded in the app. For V30 and V31, obtain the pinned files from
their upstream pages and import them on **Models**. Import checks file hashes
and copies the files into managed storage; you can remove the original download
afterward. The V30/V31 weight terms remain unclear; review upstream information
and the [third-party notices](../../THIRD_PARTY_NOTICES.md). Initial setup
needs a network connection and can take time. The runtime, models,
settings, jobs, and output are stored under the managed app-data directory,
separately from the installed program. Already verified components can be used
offline. See [requirements](requirements.md) if GPU setup is unavailable.

In **Settings**, review the processing device, precision, osu! executable,
automatic import, and language. If osu! is not detected,
select its executable manually. Settings also contains update checks, storage
cleanup, and diagnostic export.

The lower part of **Settings** contains storage cleanup, diagnostic export,
update preferences, and backup/reset controls.

## Create a beatmap draft

1. On **Generate**, choose MP3, WAV, OGG, M4A, or FLAC audio. Enter a title and
   artist. These fields are written to the `.osu` metadata.
2. Optionally choose an existing `.osu` from **the same song** as reference
   context. It is not a general style or pattern reference for a different
   song. Only V32 currently accepts reference timing. You may also add a
   background image or video; the video **start time**
   moves its start on the beatmap timeline, not the media's internal trim point.
3. Choose an installed model and optionally a compatible LoRA. V30 supports
   2025/Kroytz; V32 supports Voxell/Kroytz. This release has no LoRA for V31 or
   V32-mini. Install, verify, repair, or remove each LoRA on **Models**. Add one
   or more difficulties. Advanced controls include seed, descriptors, AR, CS,
   and predicted hitsounds; unsupported controls are disabled for the selected
   model. V30/V31 do not condition on the target star rating. For the other
   models, the target rating is still a request, not a guarantee.
4. Select **Generate**. Jobs run one at a time. The **Jobs** page shows progress
   and validation. You can review earlier jobs in **History**.

### Beatmap fields and descriptors

Shared fields include **Creator, Unicode title/artist, song source, and public tags**, plus per-difficulty **HP, OD, base slider multiplier, and slider tick rate** under advanced controls. Check which difficulty is selected before editing its values, then review the summary before submission.

When optional fields are blank, Creator becomes `Beatforge AI`, Unicode title/artist follow the regular title/artist, and Source is empty. Public Tags still include the `Beatforge AI mapperatorinator` disclosure. Without a reference beatmap, HP/OD/slider multiplier/slider tick rate default to `5`/`8`/`1.4`/`1`. With a same-song reference, omitted difficulty values inherit its settings; this was verified with a real generation and osu! playtest. These are base beatmap values and generation settings, not a guarantee of star rating or mapping quality.

Retry after interruption uses the stored original request and model/LoRA selection. Each generated difficulty is checked against its effective metadata and numeric settings before completion; a mismatch prevents a completed result. See the [0.3.0 candidate notes](../release/v0.3.0-release-notes.md) and [known issues](../release/v0.3.0-known-issues.md) for scope and remaining checks.

Positive and negative descriptors guide generation style. Enter one tag per item;
the fields link to the [official osu! beatmap tags list](https://osu.ppy.sh/wiki/en/Beatmap/Beatmap_tags)
and show examples. V30 does not support descriptors. Entering negative
descriptors enables stronger model guidance (`cfg_scale=1.5`); leaving them
empty retains the default `1.0`. Descriptors do not guarantee a particular
rhythm, object density, or mapping quality.

**Jobs** shows the queue and each difficulty's validation status. **History**
lets you search and reopen previous jobs or create a separate comparison job
from the same input. The comparison shows time, peak GPU memory, object count,
and time distribution side by side; inspect the actual maps in osu! Editor.
Long gaps and simultaneous-object clusters produce warnings only; they do not
change the map.

## Review and import

Open the job's preview and validation details. A completed result has passed
Beatforge's structural and safety checks, **not** osu!'s ranking or gameplay
review. Use the import action to hand a copy of the `.osz` to osu!; Beatforge
keeps its managed output in each job's `jobs` directory. There is no separate
output-folder setting. osu! may consume the handoff copy during import.

Some failed jobs offer **Import failed output anyway** or **Import full set
including failed difficulties**. Use these only to inspect and repair the map
in osu!; read the validation errors first. A failed map is not approved for
play or upload. In osu!'s editor, check song sync, timing, hit objects,
hitsounds, difficulty, metadata, and optional media.

## Problems and privacy

- If first setup fails, check free disk space, network access, and the exact
  model/runtime error on **Models**, then use its retry or repair action.
- If CUDA is unavailable or memory is low, close other GPU-heavy apps and
  check the [GPU support summary](requirements.md). CPU mode can be much slower.
- If import fails, verify the osu! executable in **Settings** and use the
  output-folder action to inspect the artifact. Do not delete managed files
  directly while a job is active.
- For a bug report, use **Settings → Diagnostic export**. Review the preview
  and ZIP before sharing. It omits media and beatmap contents by default, but
  you should still check for personal information.

Before publishing an AI-assisted map, read the [sharing guidance](sharing.md).
