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

## Third-party components

Rust crates compiled into ReManim, and external runtime dependencies invoked
by it (FFmpeg, system fonts), are listed with licenses and copyright notices
in [THIRD-PARTY-NOTICE.md](THIRD-PARTY-NOTICE.md).
