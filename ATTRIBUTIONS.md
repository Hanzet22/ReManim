# ATTRIBUTIONS

ReManim stands on the shoulders of others. This file credits the projects and
people behind the ideas, designs, and tools that ReManim builds on. The legal
license texts live in [THIRD-PARTY-NOTICE.md](THIRD-PARTY-NOTICE.md), and the
project's own notice is in [NOTICE.md](NOTICE.md).

## Upstream projects

### Manim Community Edition (ManimCE)

- **Repository:** <https://github.com/ManimCommunity/manim>
- **License:** MIT
- **What ReManim ports from it:** the `Mobject` / `VMobject` data model; the
  4-point bezier data format (anchor, handle1, handle2, anchor); bezier
  utilities (`point_at`, `partial`, `split_at`, `subdivide`, pointwise
  interpolation); `align_data` (curve-count equalization plus anchor rotation
  for closed shapes); rate functions (`smooth`, `there_and_back`, `rush_into`,
  `rush_from`, `squish`, `wiggle`, `there_and_back_with_pause`, ...); scene
  constants (`FRAME_WIDTH`, `FRAME_HEIGHT`, direction vectors, default
  buffers); and positioning helpers (`move_to`, `next_to`, `to_edge`,
  `align_to`).

### ManimGL (3Blue1Brown)

- **Repository:** <https://github.com/3b1b/manim>
- **License:** MIT
- **What ReManim ports from it:** the original Manim design by Grant
  Sanderson, one of the two upstreams of this port. The planned GPU-oriented
  renderer phase follows the ManimGL direction.

### 3Blue1Brown / Grant Sanderson

- Creator of Manim. ReManim exists because of the ideas behind
  <https://www.3blue1brown.com> and the Manim ecosystem.

## Rust ecosystem

These open-source crates are compiled into ReManim (license details and
copyright notices in THIRD-PARTY-NOTICE.md):

| Crate | Used for | License | Maintainers |
| --- | --- | --- | --- |
| [glam](https://github.com/bitshifter/glam-rs) | `Vec3` / `Vec4` math types (`Point3D`) | MIT OR Apache-2.0 | bitshifter & contributors |
| [thiserror](https://github.com/dtolnay/thiserror) | error enum derive macros | MIT OR Apache-2.0 | David Tolnay & contributors |
| [tiny-skia](https://github.com/RazrFalcon/tiny-skia) | 2D raster renderer (PNG frame output) | BSD-3-Clause | Yevhenii Reizner & contributors |
| [owned_ttf_parser](https://github.com/alexheretic/owned-ttf-parser) | TTF font parsing to glyph outlines | Apache-2.0 | Alex Butler & contributors |

Note: tiny-skia itself is a port of Google's Skia 2D graphics path
algorithms, which is why its license carries a Google copyright line.

## Runtime dependencies (not bundled)

- **FFmpeg** - invoked as an external subprocess by `remanim-render`
  (`VideoWriter`) and `remanim-cli` to encode MP4 (H.264) video. It is not
  linked, embedded, or distributed by ReManim; users install it themselves.
- **System fonts** - glyph outlines can also be loaded at runtime from TTF
  files found on the system (`fonts/DejaVuSans.ttf`, common system font paths,
  or the `REMANIM_FONT_FILE` environment variable) in addition to the bundled
  font collection below. DejaVu Sans is (c) Bitstream Inc., Tavmjong Bah, and
  the DejaVu contributors (Bitstream Vera license plus public-domain
  additions).

## Bundled font assets (Fontesk OFL collection)

ReManim bundles a curated collection of **630 open-source font families**
(**6,200 font files** across `.ttf`, `.otf`, `.woff2`, and `.woff`, totaling
~904 MB) under [`assets/fonts/`](assets/fonts/), sourced from
[Fontesk](https://fontesk.com/) under the **SIL Open Font License (OFL)**.

- **Designers & copyright holders:** Individual designer credits, copyright
  notices, and source URLs for all 630 families are preserved in
  [`assets/fonts/Metadata/fontesk-ofl-manifest.json`](assets/fonts/Metadata/fontesk-ofl-manifest.json)
  and per-family `.txt` files inside each family directory.
- **License texts:** Verbatim per-family license files live in
  [`assets/fonts/Licenses/OFL/`](assets/fonts/Licenses/OFL/) (624 families
  under OFL 1.1, 5 under OFL 1.0, and 1 OFL family with an unspecified
  version).

## Thanks

- The [Manim Community](https://www.manim.community/) for the documentation,
  examples, and stewardship of ManimCE.
- Everyone who documented Manim's internals well enough for a faithful port.
