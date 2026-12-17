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
