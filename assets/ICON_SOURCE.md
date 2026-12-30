# Noctacord moon

The current window, tray and setup marks come from the project's night artwork in `assets/night/moon.svg`. The desktop icon has a graphite background and a mint crescent. Its smallest sizes use a wider silhouette. The tray variant is monochrome.

Run `cargo run --example export_icons` to export all PNG and ICO sizes from `logo.svg`, `logo-small.svg` and `logo-mono.svg`. Run `cargo run --example night_assets` to rasterize the tintable in-app mark and the night district scene for the sign-in screen.

## Previous grayscale Discord icon (through 0.1.59)

Clyde silhouette: [Simple Icons — Discord](https://raw.githubusercontent.com/simple-icons/simple-icons/develop/icons/discord.svg), original mark by Discord. The Discord mark is not covered by the Rustcord MIT code license.

Former styling: #292929 circular background, #484848 rim, #c8c8c8 mark, transparent outside. The monochrome tray asset uses the same silhouette. All PNG and ICO sizes are exported from the SVG sources with `cargo run --example export_icons`.
