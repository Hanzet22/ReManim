# THIRD-PARTY-NOTICE

This file contains the licenses and copyright notices of third-party software
derived from, bundled with, or invoked by **ReManim**
(<https://github.com/Hanzet22/ReManim>). ReManim itself is licensed under the
GNU Affero General Public License v3 (see [LICENSE](LICENSE) and
[NOTICE.md](NOTICE.md)).

Categories used below:

- **[A] Derived upstream projects** — projects whose design, API, and
  algorithms ReManim ports into Rust.
- **[B] Bundled Rust dependencies** — crates compiled into ReManim and
  distributed together with it.
- **[C] Runtime dependencies** — external programs or data used at runtime
  but **not** distributed with ReManim.
- **[D] Bundled font assets** — open-source font families distributed in
  `assets/fonts/` under the SIL Open Font License.

Last updated: 2026-12-20.

---

## [A] Derived upstream projects (MIT)

ReManim is a port of these projects' design, API concepts, and algorithms.
Both are released under the MIT License; per the MIT License, the copyright
and permission notices are reproduced below.

| Project | Repository | Copyright notice (verbatim from its LICENSE) |
| --- | --- | --- |
| Manim Community Edition | <https://github.com/ManimCommunity/manim> | `Copyright (c) 2018 3Blue1Brown LLC` |
| ManimGL | <https://github.com/3b1b/manim> | `Copyright (c) 2020-2026 3Blue1Brown LLC` |

The MIT license text below applies to both projects; the copyright lines of
each project are retained verbatim from their LICENSE files.

```text
MIT License

Copyright (c) 2018 3Blue1Brown LLC
Copyright (c) 2020-2026 3Blue1Brown LLC

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## [B] Bundled Rust dependencies

These crates are compiled into ReManim and distributed with it. The exact
version set (including transitive dependencies) is pinned by `Cargo.lock` at
release time; transitive dependencies retain their own licenses as declared
in their crates.io metadata. For an authoritative machine-readable list, run
`cargo license` (or inspect `Cargo.lock`) in a checkout of this repository.

### glam 0.29

- **Used for:** 3D/4D vector math (`Vec3` is re-exported as `Point3D`; `Vec4`
  for color interpolation).
- **License:** MIT OR Apache-2.0
- **Repository:** <https://github.com/bitshifter/glam-rs>
- **Copyright:** the glam authors (see LICENSE-MIT / LICENSE-APACHE in the
  crate distribution).
- **License election:** ReManim uses glam under the **MIT** option; the MIT
  text is reproduced in Appendix 1 (without an upstream copyright line in
  glam's LICENSE-MIT file; copyright rests with the glam authors). The
  Apache-2.0 option is available at
  <https://www.apache.org/licenses/LICENSE-2.0.txt>.

### thiserror 2

- **Used for:** ergonomic error enum derive macros (`remanim-math` errors).
- **License:** MIT OR Apache-2.0
- **Repository:** <https://github.com/dtolnay/thiserror>
- **Copyright:** David Tolnay (see LICENSE-MIT / LICENSE-APACHE in the crate
  distribution).
- **License election:** MIT (see Appendix 1); Apache-2.0 alternative at
  <https://www.apache.org/licenses/LICENSE-2.0.txt>.

### tiny-skia 0.11

- **Used for:** 2D raster rendering (PNG frame output in `remanim-render`).
- **License:** BSD-3-Clause
- **Repository:** <https://github.com/RazrFalcon/tiny-skia>
- **Copyright (verbatim from its LICENSE):**
  - `Copyright (c) 2011 Google Inc. All rights reserved.`
  - `Copyright (c) 2020 Yevhenii Reizner All rights reserved.`
- **Note:** tiny-skia is a port of Google's Skia path rendering algorithms.
- **Full license text:** Appendix 2.

### owned_ttf_parser 0.25 (`default-features = false, features = ["std"]`)

- **Used for:** TrueType font parsing (glyph outlines and metrics) for the
  math text pipeline in `remanim-math`.
- **License:** Apache-2.0
- **Repository:** <https://github.com/alexheretic/owned-ttf-parser>
- **Copyright:** Alex Butler and contributors.
- **License text:** see Appendix 3. The complete Apache-2.0 text ships inside
  the crate itself (crates.io tarball, and
  <https://github.com/alexheretic/owned-ttf-parser/blob/main/LICENSE>). When
  redistributing ReManim binaries, include a copy of that text for
  owned_ttf_parser (and any other Apache-2.0 components).

---

## [C] Runtime dependencies (NOT bundled, NOT distributed with ReManim)

### FFmpeg

- **Used for:** encoding rendered PNG frames into MP4 (H.264 via `libx264`,
  `-pix_fmt yuv420p -movflags +faststart`) as an external subprocess in
  `remanim-render` (`VideoWriter`) and `remanim-cli`.
- **License:** FFmpeg is LGPL-2.1-or-later in most distributions; builds
  compiled with `--enable-gpl` (required for `libx264`) include GPL
  components (`libx264` itself is GPL-2.0-or-later).
- **Distribution note:** ReManim invokes FFmpeg as a **separate process** and
  does not link, embed, or distribute it. Users install FFmpeg independently
  and are responsible for complying with the license of the binary they
  install (see <https://www.ffmpeg.org/legal.html>).

### System fonts (e.g., DejaVu Sans)

- **Used for:** glyph outlines for the math/text pipeline, loaded at runtime
  from the filesystem (candidate paths include `fonts/DejaVuSans.ttf`,
  `/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf`, Windows font folders, or
  the `REMANIM_FONT_FILE` environment variable), in addition to the bundled
  OFL font collection documented in **[D] Bundled font assets** below.
- **License (DejaVu Sans):** the DejaVu fonts are (c) Bitstream Inc. (the
  Bitstream Vera fonts), (c) Tavmjong Bah (Arev additions), and the DejaVu
  contributors; they are distributed under the Bitstream Vera license
  (permissive, with naming restrictions for derivative fonts), with later
  additions released into the public domain. License text:
  <https://github.com/dejavu-fonts/dejavu-fonts/blob/master/LICENSE>.
- **Note:** any other font substituted at runtime remains under its own
  license.

---

## [D] Bundled font assets (Fontesk OFL collection)

- **Location in repository:** `assets/fonts/`
- **Contents:** **630 font families** comprising **6,200 binary font files**
  (`2,640` `.ttf`, `2,045` `.otf`, `1,171` `.woff2`, `344` `.woff`; ~904.03 MB
  total), stored directly as regular Git blobs.
- **Source:** [Fontesk](https://fontesk.com/) OFL collection.
- **Licenses:**
  - **624 families:** SIL Open Font License 1.1 (`OFL-1.1`)
  - **5 families:** SIL Open Font License 1.0 (`OFL-1.0`)
  - **1 family:** SIL Open Font License (version unspecified in upstream file)
- **Per-family copyright notices, Reserved Font Names (RFN), and license files:**
  - Verbatim per-family license files: `assets/fonts/Licenses/OFL/` and
    per-family `.txt` files inside `assets/fonts/<Family>/`.
  - Machine-readable manifest (designer, copyright notices, RFNs, Fontesk
    URLs, and SHA-256 hashes): `assets/fonts/Metadata/fontesk-ofl-manifest.json`
    and `assets/fonts/Metadata/checksums.sha256`.
- **Full SIL OFL 1.1 license text:** Appendix 4.

---

## Appendix 1 — MIT License

Applies to: Manim Community Edition, ManimGL (see [A] for their copyright
lines), and — under the elected MIT option — glam and thiserror.

```text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Appendix 2 — BSD-3-Clause License (tiny-skia)

Verbatim from <https://github.com/RazrFalcon/tiny-skia/blob/master/LICENSE>:

```text
Copyright (c) 2011 Google Inc. All rights reserved.
Copyright (c) 2020 Yevhenii Reizner All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

  * Redistributions of source code must retain the above copyright
    notice, this list of conditions and the following disclaimer.

  * Redistributions in binary form must reproduce the above copyright
    notice, this list of conditions and the following disclaimer in
    the documentation and/or other materials provided with the
    distribution.

  * Neither the name of the copyright holder nor the names of its
    contributors may be used to endorse or promote products derived
    from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## Appendix 3 — Apache-2.0 notice (owned_ttf_parser)

owned_ttf_parser is licensed under the Apache License, Version 2.0. The
complete license text ships inside the crate distribution
(<https://github.com/alexheretic/owned-ttf-parser/blob/main/LICENSE>) and is
published at <https://www.apache.org/licenses/LICENSE-2.0.txt>.

Standard Apache-2.0 notice for this component:

```text
Licensed under the Apache License, Version 2.0 (the "License"); you may not
use this file except in compliance with the License. You may obtain a copy
of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied. See the
License for the specific language governing permissions and limitations
under the License.
```

## Appendix 4 — SIL Open Font License 1.1

Applies to the bundled font families in `assets/fonts/` licensed under SIL
OFL 1.1 (see `[D]` and `assets/fonts/Licenses/OFL/` for per-family copyright
lines and Reserved Font Names).

```text
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) or the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

---

## Disclaimer

This notice file is provided for informational purposes and reflects the
license metadata of the components at the time of writing. In case of any
conflict, the license text distributed with each component prevails.
