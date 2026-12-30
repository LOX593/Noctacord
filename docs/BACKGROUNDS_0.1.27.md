# CSS background images — 0.1.27

BetterDiscord CSS import now recognizes `--background-image`, `--background-image-url` and global `background-image`, including `var()` references. Midnight's `--background-image: off` disables its URL. HTTPS image URLs only; no local files, data URLs or external CSS imports.

`--background-size` / `background-size`: cover (default) or contain. `--background-position` / `background-position`: center, left/right/top/bottom or percentages; one or two values. `--background-shading` alpha becomes panel opacity (default 65%). The native editor offers Fill, Fit, Shading and Remove background; Save as keeps edits. Reimport previously converted CSS themes to add the image.

Background is drawn once behind the native panels, cropped with UVs for cover, letterboxed for contain. It scales with the window without image distortion. HTTP and decoding run on the backend, sharing the existing request queue, concurrency limit, disk cache and GPU texture eviction. Static first frame only; maximum texture side 1920, no animation repaint loop.

Background requests use a separate credential-free HTTPS client, disable proxies, resolve and pin public addresses on every redirect, limit redirects and time, and cap responses at 16 MiB. Offline mode only uses the disk cache. Decode limits: 8192 per source side, 128 MiB allocation, one frame. Failure leaves the normal theme colors usable. Images load from the third-party host named by the imported theme.

Verification: native CSS parse/save/reload, disabled and invalid URLs, address restrictions, cover/contain geometry, official ClearVision sapphire download and 1920×1080 decode; native offline fixture screenshots for cover, contain and editor; isolated installer/uninstaller and executable hash comparison. The file chooser was not manually exercised. No changes to the user's profile.

Still partial CSS compatibility: no browser layout/selectors, CSS filter/blur, animated backgrounds, remote @imports or web fonts.
