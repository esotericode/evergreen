# Temporary layer scale fix · B18

The [workspace](../Cargo.toml) substitutes a local copy of **exwlshellev 0.21.4**, the Wayland event loop used by iced_exwlshell. Iced, iced_exwlshell and River are unmodified. See the [first-frame measurements](../docs/research/2026-12-20-menu-scale.md).

- Source is the [crates.io archive](https://crates.io/api/v1/crates/exwlshellev/0.21.4/download), SHA-256 `0f546ff4f979f0e6ada7c629e650bafa450f17f2ea77a4c7d2b4f0987451ef13`. The [MIT notice](exwlshellev/LICENSE) comes from [upstream v0.21.4](https://github.com/waycrate/exwlshelleventloop/blob/v0.21.4/LICENSE).
- The copy contains the library sources and Cargo's normalized manifest, omitting the readme, example and example dependency. Compare the extracted archive's `src` directory with [these sources](exwlshellev/src) to audit the change. The only source edit is in [push_shell](exwlshellev/src/lib.rs). The import is a separate commit.
- When updating the adapter, first try the upstream version without the override. Run the [live regression](../crates/evergreen-panel/tests/support/scale.rs) and repeat the laptop checks. If those pass, remove the local copy, Cargo override and workspace exclusion, CI copy step and vendored path attribute. Regenerate the relevant lock entry. Keep the regression test.
