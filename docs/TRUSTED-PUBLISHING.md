# ReManim Trusted Publishing & Release Guide

Dokumen ini menjelaskan alur publikasi ReManim melalui GitHub Actions dan OpenID Connect (OIDC). Workflow release menggunakan identitas GitHub Actions, bukan menyimpan token registry jangka panjang di GitHub Secrets.

## Release workflows

| Workflow | Registry / output | Trigger |
|---|---|---|
| `.github/workflows/publish-crates.yml` | Lima crate Rust ke crates.io | Push tag `v*` atau manual |
| `.github/workflows/publish-npm.yml` | Native binding dan package `remanim` ke npm | Push tag `v*` atau manual |
| `.github/workflows/publish-jsr.yml` | Package TypeScript ke JSR | Push tag `v*` atau manual |
| `.github/workflows/validate-packages.yml` | Validasi dan dry-run; tidak melakukan publish | Manual saja |
| `.github/workflows/fonts-release.yml` | ZIP font opsional sebagai GitHub Release asset | Push tag `fonts-v*` atau manual |

## 1. Configure GitHub environment

Buat environment bernama **`release`** di repository settings. Ketiga workflow registry memakai environment ini.

Disarankan untuk mengaktifkan protection rules yang sesuai, misalnya required reviewers dan pembatasan deployment branch/tag. Pastikan tag rilis yang diizinkan memang berasal dari proses rilis resmi.

Workflow registry meminta permission minimum berikut pada job publikasi:

- `contents: read`
- `id-token: write` — diperlukan untuk memperoleh OIDC identity token.

Jangan menambahkan long-lived registry token sebagai secret untuk menggantikan OIDC.

## 2. Configure crates.io Trusted Publishing

Konfigurasikan Trusted Publishing untuk **masing-masing crate** di crates.io:

- Repository owner: `Hanzet22`
- Repository: `ReManim`
- Workflow filename: `publish-crates.yml`
- GitHub environment: `release`

Workflow menggunakan `rust-lang/crates-io-auth-action@v1` untuk menukar GitHub OIDC token menjadi token crates.io sementara. Urutan publikasi:

1. `remanim-core`
2. `remanim-math`
3. `remanim-render`
4. `remanim-scene`
5. `remanim-cli`

**Penting:** dependency internal yang memakai path dependency harus menyertakan versi registry yang cocok, contohnya `{ path = "../remanim-core", version = "0.1.0" }`. Versi tersebut harus sesuai dengan versi crate yang benar-benar akan dirilis.

Referensi: [crates.io Trusted Publishing](https://crates.io/docs/trusted-publishing), [crates-io-auth-action](https://github.com/rust-lang/crates-io-auth-action).

## 3. Configure npm Trusted Publishing

Di pengaturan package npm `remanim`, tambahkan GitHub Actions Trusted Publisher:

- Organization/user: `Hanzet22`
- Repository: `ReManim`
- Workflow filename: `publish-npm.yml`
- Environment: `release`

Workflow menggunakan Node.js 24 (npm CLI modern dengan dukungan Trusted Publishing), tanpa `NPM_TOKEN`. Runner GitHub-hosted diperlukan. Provenance dihasilkan melalui trusted publishing sesuai dukungan npm.

Catatan packaging: workflow memasang `@napi-rs/cli@2` sementara dengan `npm install --no-save`. Dependency ini sebaiknya dipindahkan ke deklarasi development dependency package ketika packaging final distabilkan.

Referensi: [npm Trusted Publishers](https://docs.npmjs.com/trusted-publishers).

## 4. Configure JSR Trusted Publishing

Di [JSR package settings](https://jsr.io/), tautkan package yang akan diterbitkan ke repository:

- Repository: `Hanzet22/ReManim`
- Workflow: `publish-jsr.yml`
- Package: `@hanzet22/remanim` (pastikan scope/package sudah dibuat dan `jsr.json` mendefinisikan metadata, versi, dan exports yang benar).

JSR menggunakan OIDC dari GitHub Actions; tidak diperlukan `JSR_TOKEN`. Pastikan konfigurasi include/exclude pada `jsr.json` tidak memasukkan aset font yang dirilis terpisah.

Referensi: [JSR publishing](https://jsr.io/docs/publishing), [JSR trust](https://jsr.io/docs/trust).

## 5. Pre-release validation

Jalankan workflow **Validate packages (dry-run, never publish)** secara manual dari tab Actions. Workflow ini tidak meminta `id-token: write` dan tidak memiliki langkah publish sungguhan.

Validasi mencakup sintaks workflow, `cargo publish --dry-run`, build/smoke-test npm bila package tersedia, dan JSR dry-run bila konfigurasi package tersedia.

Workflow ini adalah pemeriksaan pra-rilis; ia tidak membuat versi registry dan tidak menggantikan konfigurasi Trusted Publisher di masing-masing registry.

## 6. Publish registry packages

Ketiga workflow registry mendukung dua cara:

- **Manual dispatch:** input `dry_run` default `true`. Pertahankan nilai ini untuk simulasi. Publikasi sungguhan hanya jika secara eksplisit diubah menjadi `false`.
- **Tag push `v*`:** menjalankan jalur publikasi sungguhan. Tag tersebut bukan dry-run trigger.

Sebelum membuat tag publikasi, pastikan versi package/manifests konsisten, package dan dependency sudah siap dipublikasikan, konfigurasi Trusted Publisher sudah tersimpan pada registry, serta environment `release` tersedia. Publikasi registry tidak selalu dapat dibatalkan atau ditimpa dengan mudah; jangan membuat tag hanya untuk menguji workflow.

Urutan workflow crates.io sudah ditetapkan berdasarkan dependency internal. npm dan JSR dipublikasikan oleh workflow masing-masing dari tag yang sama.

## 7. Optional fonts GitHub Release

Font tidak dimasukkan ke package crates.io, npm, atau JSR. Distribusinya terpisah sebagai ZIP dari `assets/fonts`, termasuk folder lisensi dan metadata.

- Tag: `fonts-vX.Y.Z` (contoh: `fonts-v0.1.0`).
- Manual dispatch: isi input `version` dengan nama tag/versi release yang dikehendaki.
- Workflow membuat atau memperbarui GitHub Release dan mengunggah `remanim-fonts-<version>.zip`.

Periksa ukuran arsip terhadap batas ukuran asset GitHub Release (2 GiB per file). Jika koleksi bertambah besar, pecah arsip menjadi beberapa asset.

Font merupakan asset opsional. Pengguna memuat font dari path file, misalnya melalui `TtfGlyphFont::from_file` pada sisi Rust atau API path font binding JS.

## Release checklist

- [ ] GitHub environment `release` dibuat dan protection rules ditinjau.
- [ ] Trusted Publisher untuk kelima crate dikonfigurasi di crates.io.
- [ ] Trusted Publisher npm untuk `remanim` dikonfigurasi.
- [ ] Repository `Hanzet22/ReManim` ditautkan ke package JSR.
- [ ] Versi dan metadata package konsisten; path dependencies Rust memiliki versi registry.
- [ ] Isi package npm/JSR mengecualikan aset font.
- [ ] Workflow validasi pra-rilis selesai dan hasilnya ditinjau.
- [ ] Tag `v*` hanya dibuat ketika siap melakukan publikasi registry sungguhan.
- [ ] Tag `fonts-v*` dibuat terpisah bila font pack akan dirilis.

## Security notes

- Jangan commit token registry atau kredensial jangka panjang ke repository.
- Pertahankan permission OIDC hanya pada job yang benar-benar melakukan publikasi.
- Batasi siapa yang dapat membuat tag rilis dan mengubah workflow release.
- Tinjau perubahan workflow sebelum merge karena push tag dapat menerbitkan package secara langsung.
