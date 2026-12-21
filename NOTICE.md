# NOTICE

This file contains the legally required notice for **ReManim** and identifies
the software on which ReManim is based. Detailed third-party license texts are
in [THIRD-PARTY-NOTICE.md](THIRD-PARTY-NOTICE.md); credits are in
[ATTRIBUTIONS.md](ATTRIBUTIONS.md).

## Project

- **Name:** ReManim
- **Description:** A Rust port combining Manim (Community Edition) and ManimGL
  into a single animation library, with planned NPM (napi-rs) and JSR
  (wasm-bindgen) distributions.
- **Homepage / Source:** <https://github.com/Hanzet22/ReManim>
- **Copyright:** (c) 2026 HyperGaruda (Hanzet22) and ReManim contributors
- **Contact:** farhanzet4@gmail.com

## License

ReManim is licensed under the **GNU Affero General Public License, Version 3
only** (SPDX identifier: `AGPL-3.0-only`), as published by the Free Software
Foundation. The complete license text is contained in the
[LICENSE](LICENSE) file of this repository.

This program is distributed in the hope that it will be useful, but WITHOUT
ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS
FOR A PARTICULAR PURPOSE. See the GNU Affero General Public License for more
details.

If you distribute ReManim, or run a modified version of it as a service over
a computer network, you must comply with the AGPL-3.0, including its
requirement (section 13) to offer the Corresponding Source to the users
interacting with that network service.

## Basis of the port (upstream projects)

ReManim is a port (translation into Rust) of the design, API concepts, and
algorithms of the following MIT-licensed projects:

| Project | Copyright notice (per its LICENSE file) | License |
| --- | --- | --- |
| [Manim Community Edition](https://github.com/ManimCommunity/manim) | Copyright (c) 2018 3Blue1Brown LLC | MIT |
| [ManimGL](https://github.com/3b1b/manim) | Copyright (c) 2020-2026 3Blue1Brown LLC | MIT |

The MIT copyright and permission notices of these upstream projects are
reproduced verbatim in [THIRD-PARTY-NOTICE.md](THIRD-PARTY-NOTICE.md), as
required by the MIT License. The upstream projects remain available under
their own MIT licenses; ReManim's Rust implementation is licensed under the
AGPL-3.0.

## Bundled font assets

This repository also bundles **630 third-party font families** (**6,200 font
files** across `.ttf`, `.otf`, `.woff2`, and `.woff`) under
[`assets/fonts/`](assets/fonts/), sourced from Fontesk under the **SIL Open
Font License (OFL)** (624 OFL 1.1, 5 OFL 1.0, 1 unspecified OFL).

These font assets remain licensed under their respective **SIL Open Font
Licenses** (not AGPL-3.0-only). Under the SIL OFL, they may be used,
studied, modified, bundled, embedded, and redistributed with software, but
**may not be sold by themselves**, and any derivative fonts must respect
the original authors' Reserved Font Names (RFN). Per-family copyright lines
and license texts are stored in
[`assets/fonts/Licenses/OFL/`](assets/fonts/Licenses/OFL/) and
[`assets/fonts/Metadata/fontesk-ofl-manifest.json`](assets/fonts/Metadata/fontesk-ofl-manifest.json).

## Third-party components

Rust crates compiled into ReManim, bundled font assets (`assets/fonts/`), and
external runtime dependencies invoked by it (FFmpeg, system fonts) are
listed with licenses and copyright notices in
[THIRD-PARTY-NOTICE.md](THIRD-PARTY-NOTICE.md).
