# ReManim v1.0.0 registry publishing

This release publishes three registry targets from the same repository version:

- crates.io: `remanim-core`, `remanim-math`, `remanim-render`, `remanim-scene`, `remanim-cli`
- npm organization package: `@hg-base-org/remanim`
- JSR: `@hanzet22/remanim`

All package manifests currently declare version `1.0.0`. This document describes the one-time bootstrap and the subsequent tokenless publishing path. It does not publish anything by itself.

## GitHub Environment

The publishing workflows use the GitHub Actions environment named `release`. Configure registry Trusted Publishers to match this environment exactly where the registry supports environment matching.

## First publication: crates.io

crates.io Trusted Publishing only works after a crate has been published once. The first publication therefore uses a crates.io API token.

1. Create a crates.io API token authorized to publish new crates.
2. Add it to GitHub Actions secrets as `CARGO_REGISTRY_TOKEN`. Never commit or paste the token into source files or chat.
3. Run **Publish Rust crates (crates.io)** with `dry_run=false` and `bootstrap_token=true`.
4. After all five crates exist, configure Trusted Publishing separately on each crate:
   - GitHub owner: `Hanzet22`
   - Repository: `ReManim`
   - Workflow filename: `publish-crates.yml`
   - Environment: `release`
5. For subsequent versions, leave `bootstrap_token=false`; the workflow exchanges GitHub OIDC credentials for a short-lived crates.io token. Remove `CARGO_REGISTRY_TOKEN` after the Trusted Publisher configuration is complete and the next OIDC release is ready to be used.

## First publication: npm organization package

The npm package must use the organization scope `@hg-base-org`; the personal scope `@hanzet22` is not the target for this registry.

1. Confirm that the package metadata is `@hg-base-org/remanim` (in `packages/remanim-npm/package.json`).
2. Run **Publish npm package (@hg-base-org/remanim)** with `dry_run=false` and `bootstrap_token=true`. This uses `npm stage publish` with the existing `NPM_TOKEN`; it does not require an OTP prompt.
3. npm creates a public placeholder version `0.0.0-stage` and stages the actual `1.0.0` package. Sign in to npmjs.com, open the organization's **Staged Packages**, inspect the staged package, and approve it with your authenticator 2FA. Approval is a one-time manual action.
4. After `@hg-base-org/remanim` exists, configure **Trusted Publisher** in its npm settings:
   - Provider: GitHub Actions
   - GitHub owner: `Hanzet22`
   - Repository: `ReManim`
   - Workflow filename: `publish-npm.yml`
   - Environment: `release`
5. The next npm version must complete the first successful OIDC publish within 2 days of configuring Trusted Publisher. Since `1.0.0` is used by the staged bootstrap, the next publish should be a version bump (for example `1.0.1`) with `dry_run=false` and `bootstrap_token=false`.

The workflow installs npm CLI 11.15.0 because staged publishing requires npm 11.15.0 or later. Keep the bootstrap secret out of source control; never paste token values into chat.

## JSR

The JSR package remains `@hanzet22/remanim`. It is linked to `Hanzet22/ReManim`. The JSR workflow uses GitHub Actions OIDC with `id-token: write`; no `JSR_TOKEN` secret is required.

Use **Publish JSR package (@hanzet22/remanim)** with `dry_run=true` to validate. A real publish is only performed by a version tag or a manual run with `dry_run=false`.

## Release guardrails

- A manual workflow run defaults to dry-run.
- Do not create/push `v1.0.0` until all registry-side setup and package metadata checks are complete.
- The first crates.io publish is a deliberate bootstrap operation; it is not a dry-run.
- After OIDC publishing is successfully established, remove long-lived bootstrap tokens.
