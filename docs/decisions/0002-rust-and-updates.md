# 0002 · Rust and upstream releases

**Accepted** · 2026-12-17 · Maintainer decision · [Decision register](README.md)

## Decision

Write Evergreen’s window manager, shell, settings, services and project-owned software in Rust. Use **the latest stable Rust** and track each new stable release. This is an ongoing policy. A version recorded for one test or package does not freeze the project at that version.

Rust applies to Evergreen's own implementation. Existing system libraries, native toolkits through Rust bindings and external services can be used. Upstream [River](0001-compositor.md) remains an external component. Evaluate toolkit overhead, accessibility, packaging and maintenance on their merits. No toolkit is selected by this record.

Prefer current stable releases of River, crates, toolkits, bindings and system integrations. Review meaningful changes, including new major versions, and adopt them as soon as compatibility and tests allow. There is no requirement to run nightly snapshots or fetch unreviewed changes on every build.

## How to apply it

1. **Toolchain.** Use the [Rust stable channel](https://rust-lang.github.io/rustup/concepts/channels.html) for development and CI. Refresh it in managed build environments. With rustup, use `rustup update stable` there and verify `rustc +stable -Vv` and `cargo +stable -V`. Record exact versions in build evidence. Treat a new stable compiler failure as work to resolve promptly.
2. **Reproducibility.** Once the Cargo workspace exists, commit [Cargo.lock](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html). Use locked builds and tests for normal verification. Record the Rust release, target, distribution, River and system package versions separately. A lockfile alone cannot recreate the system environment.
3. **Updates.** Check for stable releases regularly and before a release. Use [Cargo’s update tooling](https://doc.rust-lang.org/cargo/commands/cargo-update.html) deliberately. Review manifests for releases beyond existing constraints. For breaking changes, review migration notes and update the affected code. Keep updates small enough to isolate regressions.
4. **Validation.** Run the relevant build, tests and isolated session checks. For changes affecting rendering or input, compare the applicable [quality cases](../QUALITY.md) and latency measurements. Record versions, evidence and any change in required system dependencies.
5. **Exceptions.** If an upstream release regresses a required workflow, keep the last verified combination available. Log the component, affected versions, failure, temporary choice and retry trigger in [STATUS](../../STATUS.md) and [the log](../tracking/LOG.md). Keep testing the new stable release. A temporary exception cannot silently become a permanent pin.

## Consequences

One implementation language keeps maintenance consistent across agents. Tracking stable releases requires ongoing tests and occasional migrations. A chosen distribution may package a dependency later than upstream. Document that gap and the supported installation path. Avoid unrelated host upgrades as a side effect of building Evergreen.

Changing the implementation language or Rust release policy requires an explicit maintainer decision. Routine version updates are engineering work. Record them with evidence without reopening this decision.
