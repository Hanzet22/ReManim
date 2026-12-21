# Trusted Publishing (OIDC) — ReManim

Dokumen ini merangkum hasil riset dan persiapan autentikasi **Trusted
Publishing (OIDC)** untuk ketiga registry ReManim. Ketiga registry memakai
mekanisme OIDC yang **berbeda** dan **tidak boleh dianggap sama** —
perbedaannya dijelaskan per registry di bawah.

Prinsip keamanan yang dipakai:

- Tidak ada token jangka panjang; OIDC menghasilkan kredensial jangka pendek.
- Token API (bila benar-benar diperlukan, mis. publish pertama crates.io)
  hanya dipakai di mesin lokal, **tidak pernah** masuk repo, chat, atau secrets.
- Tidak ada publikasi sungguhan tanpa persetujuan eksplisit owner.

## 1. Ringkasan mekanisme per registry

| | crates.io | npm | JSR |
|---|---|---|---|
| Mekanisme OIDC | **Token exchange**: JWT OIDC GitHub ditukar token sementara 30 menit | **Langsung**: npm CLI otomatis memakai OIDC | **Langsung**: `jsr publish` otomatis memakai OIDC |
| Action/CLI | `rust-lang/crates-io-auth-action@v1` + `cargo publish` | `npm stage publish` / `npm publish` (CLI ≥ 11.15.0) | `npx jsr publish` |
| Izin workflow | `contents: read` + `id-token: write` | `contents: read` + `id-token: write` | `contents: read` + `id-token: write` |
| Config di registry | **Per crate**: Settings → Trusted Publishing (owner, repo, workflow filename, environment ops.) | **Per package**: npmjs.com → Settings → Trusted publishing (user, repo, workflow filename, environment ops., allowed actions) | **Link repo** di package settings jsr.io (tanpa field workflow/environment) |
| Environment GitHub | Opsional (`release`) | Opsional (`release`) | Tidak ada konsep environment |
| Provenance | — | Otomatis (public repo/package) | Otomatis (hanya via GitHub Actions OIDC) |
| Publish pertama | **Wajib token API biasa** (crate harus sudah ada) | `npm stage publish` membuat placeholder `0.0.0-stage`; versi staged disetujui manual dengan 2FA | Package dibuat saat publish pertama (auth browser) |

## 2. Dokumentasi resmi yang dipakai

- crates.io: https://crates.io/docs/trusted-publishing ·
  https://github.com/rust-lang/crates-io-auth-action ·
  RFC 3691 (https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html)
- npm: https://docs.npmjs.com/trusted-publishers
- JSR: https://jsr.io/docs/publishing · https://jsr.io/docs/trust
- GitHub OIDC: https://docs.github.com/actions/security-for-github-actions/security-hardening-your-deployments/about-security-hardening-with-openid-connect

## 3. Workflow yang disiapkan

Semua workflow berada di `.github/workflows/` pada branch
`chore/trusted-publishing` dan memakai izin minimum. Environment `release`
hanya dipakai oleh workflow crates.io dan npm; JSR tidak memakai environment,
validator tidak memiliki izin OIDC, dan workflow font memakai izin release GitHub:

| File | Registry | Trigger | Catatan |
|---|---|---|---|
| `publish-crates.yml` | crates.io | tag `v*`, dispatch (default dry-run) | Token exchange via `crates-io-auth-action@v1`; auth step dilewati saat dry-run; publish 5 crate berurutan core → math → render → scene → cli |
| `publish-npm.yml` | npm | tag `v*`, dispatch (default dry-run) | Preflight package; build binding napi linux-x64-gnu + smoke test + `npm publish` tanpa token; OIDC hanya dipakai oleh publish sungguhan |
| `publish-jsr.yml` | JSR | tag `v*`, dispatch (default dry-run) | Preflight `jsr.json`; `npx jsr publish` tanpa token; OIDC hanya dipakai oleh publish sungguhan |
| `validate-packages.yml` | ketiganya | dispatch saja | Dry-run semua registry TANPA id-token / TANPA publish |
| `fonts-release.yml` | — | tag `fonts-v*`, dispatch | Arsip opsional font (GitHub Release), **bukan** bagian package |

Tag `v*` memicu ketiga workflow publish sekaligus (rilis terkoordinasi versi
yang sama). Bila ingin publish per registry, nonaktifkan workflow lain atau
ubah trigger tag masing-masing (mis. `crates-v*`).

## 4. Konfigurasi yang harus cocok (kunci sukses OIDC)

Nilai berikut harus **persis** sama antara workflow dan konfigurasi registry:

- Repository owner: `Hanzet22`
- Repository name: `ReManim`
- Workflow filename: `publish-crates.yml` / `publish-npm.yml` / `publish-jsr.yml`
  (hanya nama file, tanpa path, dengan ekstensi `.yml`)
- Environment (crates.io & npm): `release` — workflow memakai
  `environment: release`, maka registry juga harus mencantumkan `release`
  pada field environment-nya.

## 5. Langkah manual (sekali, oleh owner)

### 5.1 GitHub repository
1. Settings → Environments → **New environment** → `release`.
2. Tambahkan protection rules: *Required reviewers* = owner Anda;
   *Deployment branches and tags* = hanya `v*`.
3. Pastikan branch `chore/trusted-publishing` (atau branch rilis setelah
   merge) berada di repo — workflow hanya jalan setelah file-nya ada di
   branch/tag yang di-push.

### 5.2 crates.io (per crate — ulangi untuk 5 crate)
1. **Publish pertama masih butuh token API biasa** (syarat resmi: crate harus
   sudah terbit). Buat token di crates.io → Account Settings → API Tokens,
   lalu di mesin lokal: `cargo login <token>` (token tersimpan di
   `~/.cargo/credentials` — jangan dimasukkan ke repo), kemudian
   `cargo publish -p remanim-core` dst. sesuai urutan. **Token hanya lewat
   mesin lokal.**
2. Setelah tiap crate terbit: buka crate → **Settings → Trusted Publishing →
   Add → GitHub** → isi: owner `Hanzet22`, repo `ReManim`, workflow
   `publish-crates.yml`, environment `release`.
3. Opsional (disarankan): hapus/rotasi token API setelah trusted publishing
   terbukti jalan.

### 5.3 npm organization package
1. Package npm ReManim harus memakai scope organisasi **`@hg-base-org`**,
   sehingga nama finalnya **`@hg-base-org/remanim`**. Scope JSR tetap
   `@hanzet22`; jangan mengubah package JSR.
2. Metadata npm di `packages/remanim-npm/package.json` dan README
   diselaraskan ke `@hg-base-org/remanim`.
3. Workflow memakai npm CLI `11.15.0` atau lebih baru, lalu menjalankan
   `npm stage publish` dengan `NPM_TOKEN` ketika `bootstrap_token=true`.
   Jalur staged tidak memerlukan OTP pada saat staging; jangan ulangi
   `npm publish` token biasa yang sebelumnya gagal dengan `EOTP`.
4. Staging pertama membuat placeholder publik `0.0.0-stage` dan menahan
   versi aktual `1.0.0` di Staged Packages. Owner harus meninjau lalu
   menyetujui versi staged dengan authenticator 2FA di npmjs.com.
5. Setelah `@hg-base-org/remanim` tersedia, buka Settings → Trusted Publisher
   → GitHub Actions. Isi owner `Hanzet22`, repository `ReManim`, workflow
   `publish-npm.yml`, dan environment `release`.
6. Publish OIDC sukses pertama harus selesai dalam 2 hari. Karena versi
   `1.0.0` sudah dipakai untuk bootstrap staged, versi OIDC berikutnya harus
   dinaikkan (misalnya `1.0.1`) dan dijalankan dengan `dry_run=false`,
   `bootstrap_token=false`.

### 5.4 JSR
1. Buat scope di https://jsr.io/new (mis. `hanzet22`).
2. **Publish pertama** dari mesin lokal: `npx jsr publish` di
   `packages/remanim-jsr` — auth via browser (package tercipta otomatis).
3. Buka package di jsr.io → **Settings** → masukkan `Hanzet22/ReManim`
   → **Link**. Setelah itu `publish-jsr.yml` bisa publish tanpa token.

## 6. Validasi & dry-run

- Lokal: `npm publish --dry-run` (packages/remanim-npm),
  `cargo publish --dry-run --allow-dirty -p <crate>`,
  `npx jsr publish --dry-run`.
- CI: jalankan workflow `validate-packages.yml` (Actions → Validate packages
  → Run workflow) — aman, tanpa id-token, tanpa publish. Workflow memvalidasi
  YAML, melakukan dry-run Rust, dan melewati npm/JSR bila direktori package
  belum tersedia.
- Dry-run publish workflow manual: Actions → *Publish …* → Run workflow
  (default `dry_run: true`).
- **Tidak ada tag `v*` / `fonts-v*` yang dibuat sampai owner menyetujui
  publikasi sungguhan.**

## 7. Prasyarat fase packaging (penting)

Workflow mengasumsikan struktur final:

```
packages/
  remanim-rust/   # workspace 5 crate (sumber utama)
  remanim-npm/    # binding napi -> npm
  remanim-jsr/    # API TypeScript (+ wasm) -> JSR
assets/fonts/     # tetap di repo, TIDAK masuk package
```

Perubahan yang wajib dilakukan pada fase packaging (belum dilakukan —
di luar cakupan persiapan Trusted Publishing):

1. Path dependency antar crate diberi `version = "0.1.0"` (mis.
   `remanim-core = { path = "../remanim-core", version = "0.1.0" }`),
   selain itu `cargo publish` GAGAL di crates.io.
2. Tambahkan `@napi-rs/cli` ke `devDependencies` packages/remanim-npm.
3. `package.json` npm: pertahankan field `repository` (syarat provenance)
   dan whitelist `files` tanpa `assets/`.
4. `jsr.json`: `publish.include`/`exclude` mengecualikan `assets/`.
5. Aset font **tidak** di-embed; konsumen memuat via path
   (`TtfGlyphFont::from_file`), distribusi font opsional via
   `fonts-release.yml`.

## 8. Font opsional (bukan satu paket)

- Koleksi `assets/fonts/` (Fontesk, SIL OFL) tetap di repo sebagai aset,
  tidak di-bundle ke ketiga package.
- Distribusi: GitHub Release `fonts-v*` berisi `remanim-fonts-<versi>.zip`
  (termasuk folder `Licenses/` + `Metadata/` di dalamnya).
- Batasan ukuran asset GitHub Release: 2 GiB per file — koleksi saat ini
  ±1.5 GB masih aman; bila bertumbuh, pecah per abjad/keluarga.
- Konsumen mengaktifkan font dengan menunjuk path file TTF pada API
  (`TtfGlyphFont::from_file` di Rust; API setara di binding JS pada fase
  packaging).

## 9. Hasil dry-run awal (2026-12-21, sandbox lokal)

- **Workflow YAML**: 5 file lolos validasi sintaks (PyYAML).
- **npm** (`npm publish --dry-run`): SUKSES — tarball `reanim...` =
  `remanim-0.1.0.tgz`, 639.9 kB, 6 file (index.js, index.d.ts, package.json,
  README, LICENSE, `reanim.linux-x64-gnu.node`). **Tidak ada file dari
  `assets/`** — font tidak terbawa (sesuai kebijakan opsional).
- **crates.io** (`cargo publish --dry-run --allow-dirty -p …`):
  - `remanim-core`: SUKSES (sampai tahap upload, dibatalkan oleh dry-run).
  - `remanim-math`, `remanim-render`, `remanim-scene`, `remanim-cli`: GAGAL —
    `all dependencies must have a version requirement specified when
    publishing` → perbaikan wajib fase packaging #1 di seksi 7.
  - Warning minor di `remanim-core`: cargo menyarankan menghapus dependency
    `thiserror` yang tampaknya tidak terpakai — diperiksa saat fase packaging.
- **JSR**: dry-run tertunda sampai `packages/remanim-jsr/` dibuat pada fase
  packaging (workflow `validate-packages.yml` otomatis menjalankannya).

## 10. Masalah yang diketahui / kendala

- `cargo publish` pertama per crate tetap butuh token API biasa (batasan
  resmi crates.io — trusted publishing hanya untuk versi berikutnya).
- Konfigurasi npm trusted publisher tidak bisa diedit setelah dibuat
  (harus hapus + buat ulang) dan kadaluarsa dalam 2 hari tanpa publish sukses.
- npm trusted publishing hanya untuk GitHub-hosted runner.
- Workflow publish mengasumsikan struktur `packages/…` yang baru ada setelah
  fase packaging selesai; sebelum itu, jalankan `validate-packages.yml` untuk
  memantau kesiapan.
