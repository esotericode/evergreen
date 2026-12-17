# Progress and evidence log

[Current handoff](../../STATUS.md) · [Roadmap](../../ROADMAP.md) · [Agent instructions](../../AGENTS.md)

Append dated entries in chronological order. Keep the current handoff in STATUS. Use this file for the reason and evidence behind changes. Link longer findings. Preserve other entries when work overlaps. Correct mistakes with a dated note. If the log grows large, move completed milestones into linked archives and retain the most recent handoff here.

## Entry template

```markdown
### YYYY-MM-DD · Work ID · Short outcome

- State — In progress, blocked, partial or complete. State what changed and where.
- Evidence — Safe command or manual steps, environment, result and link to tests or report.
- Remaining — Failed or unrun checks, exact blocker and relevant assumption or decision.
- Resume — Next action, path and expected result. Identify uncommitted work or a separate branch if relevant.
```

Use a second entry for additional work on the same ID. Evidence should let another agent distinguish a completed task from a promising experiment.

## M0 · Foundation selection

### 2026-12-17 · R00 · River baseline

- State — Complete as a preliminary evaluation. The [report](../research/river-0.5.2.md) and [registry comparison](../research/wayland-interfaces.csv) preserve the findings from an earlier isolated investigation.
- Evidence — Tested River 0.5.2 on two virtual outputs with an independent manager. Window identifiers survived manager replacement. The synthetic activation request left the target inactive. Direct capture worked. Compared five advertised interface lists covering 96 names.
- Remaining — No full desktop, physical hardware, application-pair or portal validation. No measurement of Evergreen performance. The prior test executables and private environment are outside the repository.
- Resume — Reuse these findings in [F01](../decisions/0001-compositor.md). Close the evidence gaps before deciding which tradeoffs to accept.

### 2026-12-17 · D01 · Establish project guidance

- State — Complete for the initial documentation. Added project direction, proposed interactions and architecture, roadmap, quality and trust guidance, decision register, agent instructions, pull request checklist and live handoff.
- Evidence — Checked relative links, Markdown structure, roadmap and case references, and registry totals. Confirmed the two River-specific questions remain open in [0001](../decisions/0001-compositor.md). This was a documentation change.
- Remaining — No software build or runtime tests apply. Toolchain, licensing, supported platforms and benchmark budgets remain unsettled.
- Resume — Start F01 from [STATUS](../../STATUS.md). Add the dated evidence report and update the live queue.

### 2026-12-17 · F03 · Confirm River, Rust and stable upgrades

- State — Foundation decision complete. The maintainer selected upstream River, Rust across Evergreen, the latest stable Rust toolchain and a preference for current dependencies. [0001](../decisions/0001-compositor.md) and [0002](../decisions/0002-rust-and-updates.md) supersede the earlier uncertainty. Updated the register, roadmap, architecture, product guide, agent instructions, README and handoff.
- Evidence — Documentation review against the maintainer decision, Markdown and link checks, and a check for stale candidate language in active guidance. The earlier River report is preserved at its original versions.
- Remaining — Application trust and licensing are open. F03 records a decision. It does not certify application support or a working build. No implementation or new runtime tests were undertaken.
- Resume — [STATUS](../../STATUS.md) lists the remaining questions. Record the answers as they arrive, then resume F01 compatibility work when directed.

### 2026-12-17 · D02 · Set the shell stack and first application priorities

- State — Planning decisions complete. [0003](../decisions/0003-shell-platform.md) records upstream Iced, independent widgets, TOML, one Cargo workspace, Arch first, optional systemd integration, the initial trust policy and GPL-3.0-or-later for software. Updated the agent guide, handoff, roadmap and design documents. Existing applications come first. The terminal is a possibility, not a release dependency.
- Evidence — Checked Markdown, relative links, decision consistency and [A1 and A2](../COMPATIBILITY.md) references across the roadmap and quality guide. Preserved the versioned River report and original registry comparison.
- Remaining — No runtime or browser tests were run in this documentation change. License text and metadata are due with the first software sources. Adapter and accessibility validation remain F04 work.
- Resume — [F01](../../STATUS.md) tests Firefox and Google Chrome independently and records focus, native access and mediation behavior.
