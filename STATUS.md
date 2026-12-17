# Current status and handoff

**2026-12-17 · M0 · River integration planning**

**Decision review.** The maintainer has paused implementation to settle remaining policy questions. No Evergreen build, installer or performance result exists.

## Settled

- [Upstream River](docs/decisions/0001-compositor.md) is the permanent compositor. The independent Evergreen manager, shell and services will use [the latest stable Rust](docs/decisions/0002-rust-and-updates.md). Follow stable dependencies and verify upgrades. Keep these decisions closed.
- The [desktop direction](docs/PRODUCT.md) calls for a single bottom bar with individually labeled tasks, separate quick launch, a tray and predictable snapping. Preserve responsiveness and keyboard access.
- The [River baseline](docs/research/river-0.5.2.md) reports isolated tests with a disposable manager. The limitations concern our support promises on River.

## Maintainer decisions

1. **Application trust.** May ordinary unsandboxed applications have direct screen capture and virtual input access, or must all ordinary applications go through enforced permission checks? See [tradeoffs](docs/SECURITY.md). Choosing River alone does not settle this.
2. **Licensing.** Which license should apply to Evergreen? Leave it open until the maintainer chooses. It can be settled separately from the permission decision.

Agents can recommend a toolkit, reference distribution, compatibility fallbacks and measured performance budgets. Record any maintainer constraints first.

## Active queue

| ID | State | Next outcome |
|---|---|---|
| F01 | Next technical task after review | Verify real application activation and access controls on current stable River. |
| F02 | Policy open | Record the intended trust boundary and compare it with F01 results. Document application fallbacks. |
| F03 | Decided | Maintain upstream River and Rust. See the [decision register](docs/decisions/README.md). |
| F04 | Planned | Recommend a UI toolkit usable from Rust and a reference platform. Document isolated development and test setup. |
| F05 | License open | Record the maintainer choice when available and verify naming and provenance before distribution. |

## Resume here

Record new decisions in the register and update this page. Keep unanswered questions open. When technical work resumes, read [F01](docs/decisions/0001-compositor.md), check the current stable release against the [historical baseline](docs/research/river-0.5.2.md) and reuse unchanged evidence. Use a private session with synthetic content.

Write a dated report under `docs/research/`. Include the observed focus target for a real browser handoff and the capture and input permissions for native, sandboxed and portal paths. Mark any unavailable tests with exact prerequisites. A missing capability calls for a documented limitation or fallback on River.

[Agent instructions](AGENTS.md) · [Milestones](ROADMAP.md) · [Progress log](docs/tracking/LOG.md)
