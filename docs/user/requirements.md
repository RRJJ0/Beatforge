# System requirements and GPU support

[繁體中文](requirements.zh-TW.md) · [Home](../../README.md)

The model compatibility table below applies to the **0.3.0 release candidate**.
Check GitHub Releases for the version currently published.

Beatforge currently targets **Windows 10/11 x64** and generates
**osu!standard** with a choice of pinned Mapperatorinator V30, V31, V32-mini,
or V32. V32 is the default. V30/V31 use manual import; V32-mini/V32 can be
downloaded in the app. Windows 7,
Windows ARM64, and 32-bit Windows are not supported. Windows 11 has physical
test records; Windows 10 is a target but has not yet had a dedicated physical
acceptance run.

Initial setup needs internet access, enough free disk space for the managed
Python runtime and model, and possibly WebView2 bootstrap installation. The
installer does not contain model or LoRA weights. Already verified local
runtime, models, and LoRAs can be reused offline.

| Base model | LoRA options | Acquisition | Generation control limits |
| --- | --- | --- | --- |
| V30 | 2025, Kroytz | Download pinned files yourself, then import | No target-star, descriptor, or hitsounded conditioning; no reference timing. |
| V31 | None | Download pinned files yourself, then import | No target-star conditioning or reference timing. |
| V32-mini | None | In-app download | No reference timing. |
| V32 | Voxell, Kroytz | In-app download | Same-song reference timing available. |

The V30/V31 weight terms remain unclear; manual import does not establish a
license grant. See the pinned [model catalog](../development/v0.3.0-model-catalog.md)
and [LoRA catalog](../development/v0.3.0-lora-catalog.md) for sources.

| CUDA tier | NVIDIA driver | GPU capability / memory | What to expect |
| --- | --- | --- | --- |
| Recommended | 560.76+ | Compute capability 8.0+, at least 8 GiB VRAM | Primary BF16 target; RTX 4070 physically tested. |
| Minimum | 560.76+ | Compute capability 7.5+, at least 2 GiB VRAM | Can run; older GPUs may use slower FP32. MX450 2 GiB physically tested. |
| Unsupported for CUDA | Older driver, capability below 7.5, or VRAM below 2 GiB | — | CUDA setup and jobs are blocked; CPU mode remains available for slow testing. |

Beatforge temporarily blocks CUDA work if **less than 1536 MiB VRAM is free**;
close other GPU-heavy applications and try again. Meeting the tier thresholds
does not guarantee every song or multi-difficulty job will fit in memory.
NVIDIA 3–7 GiB GPUs, Blackwell, hybrid/multi-GPU arrangements and Windows 10
have not been separately physically accepted. AMD/Intel GPUs are not CUDA
targets. CPU mode is not a performance target.

The **Models** page shows the detected GPU, driver, VRAM, tier, BF16 status,
and setup readiness. The full [hardware evidence and limitations](../testing/stage-9-gpu-support-matrix.md)
are in developer documentation.
