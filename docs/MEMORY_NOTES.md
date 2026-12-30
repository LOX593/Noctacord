# Memory changes in 0.1.16

The client already bounds message/channel history, image textures, media players and video frame slots. This release reduces retained memory and image-loading peaks without lowering the transmitted screen-share quality.

- Image texture budget: 12 → 8 MiB. Textures drawn in the last two seconds remain protected to avoid reload loops when visible content exceeds the budget.
- Unused still images: evicted after 15 seconds instead of 60. Streamed animations: evicted after three seconds, releasing their compressed file, full-resolution canvas, queued frames and decoder thread. Unused loading/failed entries also expire. Deadlines evict at equality to avoid zero-delay repaint loops.
- Image fetch/decode concurrency: six → two. Local profile overrides now use the same semaphore. This bounds simultaneous decode peaks, not the number of animations currently visible.
- Streamed animation lookahead: two → one frame. Playback duration and frames remain intact.
- Local screen preview: RGBA conversion and texture resolution follow the physical size of the tile, rounded up to 64 pixels to avoid allocation churn. Expanded views request larger previews. H.264 encoding, transmitted resolution, FPS, and remote decoding retain their existing settings. A 1080p preview buffer is 7.91 MiB; a 720p preview buffer is 3.52 MiB, before driver copies. No hard 720p cap is imposed.
- Parsed markdown cache: 4,000 → 512 documents and at most 512 KiB of source text represented in the cache. AST memory is approximate and may exceed source size; an oversized document is rendered without being cached.
- Message vectors release excessive reserved capacity after trimming history. Image cache metadata shrinks after eviction; logout drops its allocation. Large image evictions schedule the existing heap-resource cleanup after three seconds rather than trimming the working set artificially.

## Verification

Unit tests cover decoder-channel release, expiry exactly on its deadline, failed/loading entry expiry, released history capacity, markdown cache bounds, and resizing the local preview while decoding the actual encoded output as 1920×1080.

Process measurements use the release executable, a fresh copy of `tests/fixtures/home`, offline mode and a 1280×800 window. The optional `RUSTCORD_MEMTEST=textures:12` workload creates 12 MiB of unused image textures to measure reclamation after browsing. It is an artificial cache workload, not a live Discord call or a promise for every account. Both private committed memory and working set are sampled; no `EmptyWorkingSet` or periodic forced working-set trimming is used.

Measured on this Windows/NVIDIA machine, 2026-11-30:

| Scenario at 20 seconds | 0.1.15 private / working set, MiB | 0.1.16 private / working set, MiB |
|---|---:|---:|
| Offline fixture | 87.11 / 92.64 | 94.93 / 103.31 |
| Fixture + 12 MiB unused test textures | 107.38 / 102.48 | 112.29 / 106.43 |

These single-run samples do **not** demonstrate lower overall idle process memory. OpenGL/driver retention and allocation variability prevent equating freed cache entries with an immediate fall in process counters. The retained texture budget is smaller, but this is not a measured 33% reduction in total RAM.

### Image decode peak

`cache::images::tests::image_decode_memory_peak` runs the real `Inner::load` path against six generated local 4096×4096 PNGs, downscaled to 1024×1024 and discarded when complete. Each concurrency setting runs in a new process with its own temporary `RUSTCORD_HOME`; a sampler checks private committed memory every 20 ms. No existing profile, network, GPU context or Discord account is used. Test profile: unoptimized application code, optimized dependencies, debug symbols disabled.

| Concurrent decodes | Peak private MiB | Whole workload, seconds |
|---|---:|---:|
| 6 (previous behavior) | 799.08 | 2.51 |
| 2 (new behavior) | 268.55 | 6.42 |

Peak reduction in this large-image stress test: **66.4%**. The tradeoff is slower completion of a batch of large images. This percentage applies to this benchmark, not to total memory of an ordinary chat or live call. Raw results: `dist/qa-memory-0.1.16-decode.json`.

942 regular application/installer tests passed; seven hardware/manual benchmarks are ignored by default, including this benchmark (run separately for both settings). The installer was installed under the isolated `RustcordSetupTest` identity, its installed binary matched the portable binary by SHA-256, its version was 0.1.16, and test uninstall succeeded. Live Discord calls and a large real account were not measured.
