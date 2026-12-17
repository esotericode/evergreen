# Current status and handoff

**2026-12-17 · M0 · Foundation selection**

**Next ready item — F01.** No implementation is underway. No build, installer or Evergreen performance result exists.

## What to know in one minute

- The [desktop direction](docs/PRODUCT.md) is established. A single bottom bar shows individually labeled tasks. Keep launchers separate. Favor responsiveness, accessible controls and predictable snapping.
- Unmodified River is the leading candidate. [Decision 0001](docs/decisions/0001-compositor.md) remains proposed. The project has yet to accept limitations on application activation or the reach of ordinary native clients.
- The [0.5.2 baseline](docs/research/river-0.5.2.md) verified manager replacement, synthetic application activation behavior, capture and panel reservations in isolated virtual sessions. No Evergreen shell was used. The [log](docs/tracking/LOG.md) records the scope and limitations.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Ready | Add the missing real application and trust evidence for the candidate release. |
| F02 | Waiting on F01 | Classify acceptable limitations, blockers and unresolved product choices. |
| F03 | Waiting on F02 | Select one permanent foundation and document the upgrade path. |
| F04 | Waiting on F03 | Select the first toolchain, UI toolkit and isolated development environment. |
| F05 | Open alongside M0 | Check identity and provenance. License choice remains with the maintainer. |

## Start the next session

1. Read [AGENTS.md](AGENTS.md), inspect `git status --short --branch` and `git log -5 --oneline`, then open [F01 in the compositor proposal](docs/decisions/0001-compositor.md). Mark the active item in progress when you begin.
2. Compare the current upstream release with the recorded [activation handler](https://github.com/riverwm/river/blob/v0.5.2/river/Server.zig#L514-L525) and [security filter](https://github.com/riverwm/river/blob/v0.5.2/river/Server.zig#L303-L410). Reuse unchanged findings. Prioritize one real browser handoff and the native, sandboxed and portal comparison in a private test session.
3. Create `docs/research/YYYY-MM-DD-river-follow-up.md` using the actual date. Include versions, reproducible steps, expected and observed behavior, missing coverage and impact. If a test cannot run, record the exact prerequisite. Do not use a personal desktop as a substitute.

**Completion check** — A reader can tell which app actually receives focus, who can capture or send input in each tested path and what still needs a decision. Distinguish observed, inferred and blocked results. Update this file and [append evidence](docs/tracking/LOG.md) before handoff.

[Milestone outcomes](ROADMAP.md) · [Open decisions](docs/decisions/README.md)
