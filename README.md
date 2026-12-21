# ReManim

ReManim is a Rust-first vector animation engine inspired by Manim Community Edition and ManimGL.

## v1.0.0 packaging target

This branch prepares the first multi-registry package version. It does not create a release tag or publish to any registry.

## Rust workspace

- remanim-core — vector geometry, mobjects, Bézier utilities, rate functions
- remanim-math — LaTeX-subset, MathML, and text layout
- remanim-render — raster renderer and FFmpeg-backed video writer
- remanim-scene — scene graph and animation timeline
- remanim-cli — remanim command-line application

```sh
cargo test --workspace
cargo run -p remanim-cli -- version
```

## JavaScript packages

| Registry | Package | Initial API |
|---|---|---|
| npm | @hg-base-org/remanim | Native N-API binding; Linux x64 GNU only |
| JSR | @hanzet22/remanim | Portable TypeScript geometry helpers |

Both JS packages expose version, lineLength, and circleCurveCount. They do not yet expose the complete Rust scene, math, or renderer APIs. JSR is TypeScript, not wasm-bindgen.

## Trusted publishing prerequisites

- crates.io Trusted Publishing: repository Hanzet22/ReManim, workflow publish-crates.yml.
- npm Trusted Publishing: organization-scoped package @hg-base-org/remanim, repository Hanzet22/ReManim, workflow publish-npm.yml.
- JSR: link @hanzet22/remanim to this GitHub repository.

A v* tag triggers real publishing workflows. Create v1.0.0 only after this PR is merged, all dry-runs pass, the package namespace/scope is controlled, and registry trust settings are verified.

## License

AGPL-3.0-only. See LICENSE.
