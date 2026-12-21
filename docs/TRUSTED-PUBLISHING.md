# Trusted Publishing (OIDC) — ReManim

Dokumen ini merangkum hasil riset dan persiapan autentikasi **Trusted
Publishing (OIDC)** untuk ketiga registry ReManim. Ketiga registry memakai
mekanisme OIDC yang **berbeda** dan **tidak boleh dianggap sama** —
perbedaannya dijelaskan per registry di bawah.

Prinsip keamanan yang dipakai:

- OIDC menghasilkan kredensial jangka pendek; hindari token jangka panjang.
- Token API hanya dipakai bila registry mewajibkannya untuk bootstrap pertama,
  dan tidak pernah dimasukkan ke repo, chat, atau source files.
- Tidak ada publikasi sungguhan tanpa persetujuan eksplisit owner.

## 1. Ringkasan mekanisme per registry

| | crates.io | npm | JSR |
|---|---|---|---|
| Mekanisme OIDC | **Token exchange**: JWT OIDC GitHub ditukar token sementara 30 menit | **Langsung**: npm CLI otomatis memakai OIDC | **Langsung**: `jsr publish` otomatis memakai OIDC |
| Action/CLI | `rust-lang/crates-io-auth-action@v1` + `cargo publish` | `npm publish` (CLI ≥ 11.5.1) | `npx jsr publish` |
| Izin workflow | `contents: read` + `id-token: write` | `contents: read` + `id-token: write` | `contents: read` + `id-token: write` |
| Config di registry | **Per crate**: Settings → Trusted Publishing | **Per package**: npm package Settings → Trusted Publisher | **Link repo** di package settings jsr.io |
| Environment GitHub | `release` | `release` | Tidak ada konsep environment |
| Provenance | — | Otomatis via OIDC | Otomatis via GitHub Actions OIDC |
| Publish pertama | Token API biasa diperlukan | Package harus ada sebelum Trusted Publisher dapat ditautkan | Package dibuat saat publish pertama |

## 2. Dokumentasi resmi yang dipakai

- crates.io: https://crates.io/docs/trusted-publishing ·
  https://github.com/rust-lang/crates-io-auth-action ·
  RFC 3691 (https://rust-lang.github.io/rfcs/3691-trusted-publishing-cratesio.html)
- npm: https://docs.npmjs.com/trusted-publishers
- JSR: https://jsr.io/docs/publishing · https://jsr.io/docs/trust
- GitHub OIDC: https://docs.github.com/actions/security-for-github-actions/security-hardening-your-deployments/about-security-hardening-with-openid-connect

## 3. Workflow yang disiapkan

Semua workflow berada di `.github/workflows/` dan memakai izin minimum.
Environment `release` dipakai oleh workflow crates.io dan npm; JSR tidak
memakai environment, validator tidak memiliki izin OIDC, dan workflow font
memakai izin release GitHub:

| File | Registry | Trigger | Catatan |
|---|---|---|---|
| `publish-crates.yml` | crates.io | tag `v*`, dispatch (default dry-run) | Token exchange via `crates-io-auth-action@v1`; publish 5 crate berurutan core → math → render → scene → cli |
| `publish-npm.yml` | npm | tag `v*`, dispatch (default dry-run) | Build binding napi linux-x64-gnu + smoke test + `npm publish`; OIDC dipakai untuk publish sungguhan |
| `publish-jsr.yml` | JSR | tag `v*`, dispatch (default dry-run) | `npx jsr publish` tanpa token |
| `validate-packages.yml` | ketiganya | pull request / dispatch | Dry-run semua registry tanpa publish |
| `fonts-release.yml` | — | tag `fonts-v*`, dispatch | Arsip opsional font (GitHub Release), bukan bagian package |

Tag `v*` memicu ketiga workflow publish sekaligus (rilis terkoordinasi
versi yang sama). Jangan membuat tag rilis sebelum metadata package dan
konfigurasi registry selesai.

## 4. Konfigurasi yang harus cocok

Nilai berikut harus persis sama antara workflow dan konfigurasi registry:

- GitHub repository owner: `Hanzet22`
- Repository name: `ReManim`
- Workflow filename: `publish-crates.yml`, `publish-npm.yml`, atau
  `publish-jsr.yml` sesuai registry.
- Environment crates.io dan npm: `release`.

## 5. Langkah manual (oleh owner)

### 5.1 GitHub repository

1. Settings → Environments → pastikan environment `release` tersedia.
2. Periksa protection rules dan deployment branch/tag rules sebelum rilis.
3. Pastikan workflow berada di branch yang akan dipakai oleh Trusted Publisher.

### 5.2 crates.io (per crate — ulangi untuk 5 crate)

1. Publish pertama menggunakan token API crates.io yang disimpan sebagai
   GitHub Actions secret `CARGO_REGISTRY_TOKEN`.
2. Setelah tiap crate terbit, buka crate → Settings → Trusted Publishing →
   Add → GitHub, lalu isi owner `Hanzet22`, repo `ReManim`, workflow
   `publish-crates.yml`, environment `release`.
3. Untuk versi berikutnya, gunakan OIDC dan hapus token bootstrap setelah
   OIDC terbukti berhasil.

### 5.3 npm organization package

1. Package npm ReManim harus memakai scope organisasi **`@hg-base-org`**,
   sehingga nama finalnya **`@hg-base-org/remanim`**. Scope JSR tetap
   `@hanzet22`; jangan mengubah package JSR.
2. Metadata npm di `packages/remanim-npm/package.json` dan README sudah
   diselaraskan ke `@hg-base-org/remanim`.
3. Upaya bootstrap token sebelumnya gagal dengan npm `EOTP`. Jangan
   mengulangi workflow dengan `bootstrap_token=true`.
4. Setelah package organisasi tersedia di npm, buka pengaturan package
   `@hg-base-org/remanim` → Settings → Trusted Publisher → GitHub Actions.
   Isi GitHub owner `Hanzet22`, repository `ReManim`, workflow
   `publish-npm.yml`, dan environment `release`.
5. Jalankan workflow **Publish npm package (@hg-base-org/remanim)** dengan
   `dry_run=false` dan `bootstrap_token=false` agar memakai GitHub OIDC.
6. Trusted Publisher baru harus menyelesaikan publish OIDC pertama dalam
   2 hari. Konfigurasikan ketika workflow siap dijalankan.

### 5.4 JSR

1. Scope JSR tetap `hanzet22`; package tetap `@hanzet22/remanim`.
2. Package ditautkan ke repository `Hanzet22/ReManim` melalui pengaturan
   package di jsr.io.
3. Workflow `publish-jsr.yml` memakai GitHub Actions OIDC; tidak perlu
   `JSR_TOKEN`.

## 6. Validasi & dry-run

- Lokal: `npm publish --dry-run` di `packages/remanim-npm`,
  `cargo publish --dry-run --allow-dirty -p <crate>`, dan
  `npx jsr publish --dry-run`.
- CI: jalankan workflow `validate-packages.yml`. Workflow ini aman,
  tanpa izin OIDC dan tanpa publikasi.
- Workflow publish manual memakai `dry_run: true` sebagai default.
- Jangan membuat tag `v*` sampai owner menyetujui publikasi sungguhan.

## 7. Prasyarat fase packaging

Workflow mengasumsikan struktur final:

```
packages/
  remanim-rust/   # workspace 5 crate (sumber utama)
  remanim-npm/    # binding napi -> npm
  remanim-jsr/    # API TypeScript (+ wasm) -> JSR
assets/fonts/     # tetap di repo, TIDAK masuk package
```

Perubahan packaging yang sebelumnya diwajibkan telah dikerjakan pada fase
packaging. Perubahan scope npm dalam PR ini hanya mengganti identitas package
npm; tidak mengubah kode binding, Rust crates, atau package JSR.

## 8. Font opsional (bukan satu paket)

- Koleksi `assets/fonts/` tetap di repo sebagai aset dan tidak di-bundle
  ke ketiga package.
- Distribusi font terpisah melalui GitHub Release `fonts-v*`.
- Konsumen mengaktifkan font dengan menunjuk path file TTF pada API.

## 9. Masalah yang diketahui

- crates.io memerlukan token API untuk publikasi pertama per crate.
- npm Trusted Publisher hanya dapat dikonfigurasi pada package yang sudah
  tersedia; konfigurasi baru harus menyelesaikan publish OIDC pertama dalam
  2 hari.
- npm Trusted Publishing hanya berjalan pada GitHub-hosted runner.
