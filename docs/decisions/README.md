# Decision register

[Project status](../../STATUS.md) · [Architecture](../ARCHITECTURE.md) · [Roadmap](../../ROADMAP.md)

Use this page to find what is settled, what is proposed and what evidence would change the direction. The [product commitments](../PRODUCT.md) govern the experience. Implementation proposals remain replaceable.

## Established direction

| ID | Direction | Consequence |
|---|---|---|
| P1 | Evergreen Desktop is a Wayland-native Linux desktop. | Use existing standards and evaluate real application behavior alongside feature lists. |
| P2 | A classic bottom bar with labeled individual tasks, separate launchers and a tray is the default. | Treat combined pinned buttons as a future option. Keep snapping and keyboard control in the core experience. |
| P3 | Responsiveness and clear, restrained design guide feature choices. | Require evidence for costly work on the input or rendering path. |
| P4 | Build one lasting implementation. | Prefer unmodified upstream dependencies. Spend effort on reusable tests before committing to a foundation. |
| P5 | AI agents will carry out development across sessions. | Keep decisions, current work, validation and handoffs in Git. No private chat history should be necessary. |

These are project directions. The exact shortcuts, theme, test thresholds and engineering proposals are working choices.

## Technical decisions

| Record | State | What will resolve it |
|---|---|---|
| [0001 · Compositor](0001-compositor.md) | Proposed · upstream River preferred | F01 evidence, F02 tradeoffs and F03 selection |
| First toolchain, UI toolkit and development platform | Open | F04 assessment of accessibility, rendering, protocol bindings, startup cost, packaging and maintainability |
| License, provenance, package namespace and desktop identity | Open | F05 maintainer choice and availability checks before distribution |
| Supported devices and measurable release budgets | Open | Initial M1 measurements followed by physical hardware trials |

Rust is a candidate for the manager. No language, widget toolkit, service manager, distribution, release date or public API is locked in by naming examples in these documents.

## Recording a decision

Add a numbered file for a choice that would be expensive to reverse, crosses component boundaries, changes the trust model or changes the default desktop. Use the next free number after checking other work in flight. Link it above. Keep local, easily reversed decisions in code, tests or the progress log.

- **Proposed** means work can collect evidence. It does not imply acceptance.
- **Accepted** means the decision has a dated rationale, scope, consequences and evidence. Distinguish engineering judgment from a documented maintainer choice.
- **Rejected** records why the option did not meet the criteria.
- **Superseded** links to its replacement. Keep the old rationale available.

Choose routine implementation details within the established direction. Surface genuine product, licensing or trust decisions to the maintainer with a short recommendation and the tradeoff. Never infer consent from a lack of response. Update the index, current status and affected guide together when an outcome changes.

### Record template

```markdown
# NNNN · Decision title

State — Proposed
Date — YYYY-MM-DD
Related work — ID and links

## Problem and constraints
## Options considered against the same criteria
## Evidence and remaining unknowns
## Choice and rationale
## Consequences, migration and recovery
## Revisit when
```
