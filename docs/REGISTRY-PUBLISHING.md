# ReManim v1.0.0 registry publishing

This release publishes three registry targets from the same repository version:

- crates.io: `remanim-core`, `remanim-math`, `remanim-render`, `remanim-scene`, `remanim-cli`
- npm: `@hanzet22/remanim`
- JSR: `@hanzet22/remanim`

All package manifests currently declare version `1.0.0`. This document describes the one-time bootstrap and the subsequent tokenless publishing path. It does not publish anything by itself.

## GitHub Environment

The publishing workflows use the GitHub Actions environment named `release`. Configure registry Trusted Publishers to match this environment exactly where the registry supports environment matching.

## First publication: crates.io

crates.io Trusted Publishing only works after a crate has been published once. The first publication therefore uses a crates.io API token.

1. Create a crates.io API token that can create/publish the five new crate names.
2. Add it to GitHub Actions secrets as `CARGO_REGISTRY_TOKEN`. Never commit or paste the token into source files or chat.
3. Run **Publish Rust crates (crates.io)** with `dry_run=false` and `bootstrap_token=true`.
4. After all five crates exist, configure Trusted Publishing separately on each crate:
   - GitHub owner: `Hanzet22`
   - Repository: `ReManim`
   - Workflow filename: `publish-crates.yml`
   - Environment: `release`
5. Run a non-bootstrap OIDC dry-run/verification as appropriate, then remove `CARGO_REGISTRY_TOKEN` from GitHub Secrets.

## First publication: npm

npm requires the package to exist before its Trusted Publisher can be configured.

1. The initial publish uses the existing GitHub Actions secret `NPM_TOKEN`.
2. Run **Publish npm package (@hanzet22/remanim)** with `dry_run=false` and `bootstrap_token=true`.
3. After `@hanzet22/remanim` exists, configure npm Trusted Publishing:
   - Provider: GitHub Actions
   - Organization or user: `Hanzet22`
   - Repository: `ReManim`
   - Workflow filename: `publish-npm.yml`
   - Environment: `release`
   - Allow direct `npm publish`
4. Confirm a successful OIDC publish, then remove `NPM_TOKEN` from GitHub Secrets.

For subsequent releases, leave `bootstrap_token=false`; tag-triggered runs use OIDC.

## JSR

The JSR package is linked to `Hanzet22/ReManim`. The JSR workflow uses GitHub Actions OIDC with `id-token: write`; no `JSR_TOKEN` secret is required.

Use **Publish JSR package (@hanzet22/remanim)** with `dry_run=true` to validate. A real publish is only performed by a version tag or a manual run with `dry_run=false`.

## Release guardrails

- A manual workflow run defaults to dry-run.
- Do not create/push `v1.0.0` until all registry-side setup and package metadata checks are complete.
- The first crates.io and npm publishes are deliberate bootstrap operations; they are not dry-runs.
- After bootstrap, remove long-lived registry tokens and use OIDC for subsequent publishing.
