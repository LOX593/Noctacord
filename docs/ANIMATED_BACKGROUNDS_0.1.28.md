# Animated CSS backgrounds — 0.1.28

CSS background image URLs now play GIF, APNG and animated WebP. Existing imported themes work without reimport: animation defaults to enabled for native theme files that lack the new `background.animate` field. Static PNG/JPEG/WebP remain static. The Windows UI animation-effects switch does not disable an explicitly enabled image wallpaper. No new dependency or browser engine.

The theme editor has **Animate background / Анимировать фон**; Save as persists the choice. The background pauses on lost window focus and when Reduced motion is enabled in Rustcord. Fullscreen calls, login and lock screens do not draw/pull the background. When not drawn, the shared image cache drops streamed entries after three seconds on its next UI pass. A paused background retains its current frame; resuming restarts the frame clock without fast-forwarding queued frames.

Reuse the existing streamed GIF/APNG compositors and texture scheduler, extend that stream to WebP's composited frames. One GPU texture, one pending frame and one producer frame in progress, never a list of all animation frames. Backpressure blocks decoding when the UI stops pulling. Dropping the receiver releases the producer. Native source delays and looping are retained; the existing image scheduler normalizes <=10 ms delays to 100 ms. Pausing does not schedule animation repaints.

Still HTTPS only, credential-free downloads, 16 MiB compressed limit and public pinned DNS per redirect. Background dimensions: at most 8192 per side and 64 MiB for a source RGBA canvas. Each displayed frame fits within 1920 pixels per side. Small static images are no longer unnecessarily enlarged into a 1920-pixel texture. These are allocation bounds for individual buffers, not a promise about total process RAM. Animated images use more CPU/GPU than still ones.

Verification: three-format background decode tests check colors, timings, looping and strict resizing through the actual CSS background decode entry point; static/malformed/oversize cases; old configuration defaults and pause persistence. Existing shared UI scheduler tests check due times, pause/resume, bounded queue and hidden-stream cleanup. Full app and installer tests; native fixture rendering and isolated installer/uninstaller smoke. No real user profile changes.

Not video wallpapers: MP4/WebM, arbitrary CSS animation/filter/layout, local image URLs and external @imports remain unsupported.

`tests/fixtures/media/theme-background.webp` is an original synthetic three-frame 8×4 RGB fixture (Pillow lossless encoder, 80 ms per frame).
