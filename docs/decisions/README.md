# Decision register

[Project status](../../STATUS.md) · [Architecture](../ARCHITECTURE.md) · [Roadmap](../../ROADMAP.md)

Use this page to find what is settled, what is proposed and what evidence would change the direction. The [product commitments](../PRODUCT.md) govern the experience. Implementation proposals remain replaceable.

## Established direction

| ID | Direction | Consequence |
|---|---|---|
| P1 | Evergreen Desktop is a Wayland-native Linux desktop. | Use existing standards and evaluate real application behavior alongside feature lists. |
| P2 | A classic bottom bar with labeled individual tasks, separate launchers and a tray is the default. | Treat combined pinned buttons as a future option. Keep snapping and keyboard control in the core experience. |
| P3 | Responsiveness and clear, restrained design guide feature choices. | Require evidence for costly work on the input or rendering path. |
| P4 | Build one lasting implementation. | Prefer unmodified upstream dependencies. Invest in reusable compatibility tests as upstream versions change. |
| P5 | AI agents will carry out development across sessions. | Keep decisions, current work, validation and handoffs in Git. No private chat history should be necessary. |
| P6 | [Grove](../design/README.md) defines the default shell. | Keep neutral dark surfaces, Daybreak on first login and search restricted to menu entries. |

**Maintainer priority · 2026-12-17.** Dedicated accessibility work comes last, after M0–M5 and all other committed desktop work. [Q7](../QUALITY.md) is deferred. Keyboard navigation and visible focus remain core requirements.

Support [Firefox and Google Chrome](../COMPATIBILITY.md) as first-class everyday applications. Integrate existing tools before developing an application suite.

The precise shortcuts, widget dimensions, test thresholds and engineering proposals are working choices.

## Decision records and verification

| Record | State | Scope or next action |
|---|---|---|
| [0001 · Compositor](0001-compositor.md) | Accepted · maintainer | Upstream River with an independent Evergreen window manager. Never raise a guessed activation target. Use the taskbar and Super+T for explicit selection. |
| [0002 · Language and release policy](0002-rust-and-updates.md) | Accepted · maintainer | Rust throughout Evergreen. Track latest stable Rust and prefer current stable dependencies with verified upgrades. |
| [0003 · Shell, platform and application scope](0003-shell-platform.md) | Accepted · maintainer | Upstream Iced, one Cargo workspace, live graphical settings backed by TOML, Arch Linux first, optional systemd integration, River’s native trust model with sandbox and portal support, GPL-3.0-or-later for software and a core desktop first. |
| [0004 · Grove, Daybreak and menu-only search](0004-grove.md) | Accepted · maintainer | Use Grove’s two-column launcher and untinted dark shell. Daybreak is the default wallpaper. Search only menu entries. |
| [0005 · Manager, panel and title bars](0005-window-manager-and-shell.md) | Proposed · engineering | F04 tests the panel. M1 tests the process boundary, private state channel and title bars. M3 exercises window interactions. |
| [0006 · New window focus](0006-new-window-focus.md) | Accepted · maintainer | Raise and focus new independent windows. Keep explicit selection for existing windows. |
| [0007 · Start and Settings](0007-settings-and-start.md) | Accepted · maintainer | Start launches the separate Settings app. Wallpaper selection and custom pictures belong in Customization. |
| [0008 · Favorites in Start](0008-start-favorites.md) | Accepted · maintainer | Favorites beside the full list of applications, on one page. Changes the column contents in 0004. |
| [0009 · Everyday account](0009-own-account.md) | Accepted · maintainer | Evergreen runs in any ordinary account that was prepared for it, next to the dedicated trial account. |
| [0010 · Password prompts](0010-password-prompts.md) | Accepted | Evergreen brings its own polkit agent. Each question gets a prompt process of its own, and no password passes through the taskbar. |
| [0011 · Clipboard](0011-clipboard.md) | Accepted · maintainer | Keep the last copy in memory after its application closed. No history. |
| Application behavior and permissions | Limits recorded, application checks partial | [F01 observations](../research/2026-12-18-permissions.md) and [F02 limits](../LIMITS.md) separate live results from proposed fallbacks and later tests. |
| Development setup and packaging | Engineering work | [Private sessions](../DEVELOPMENT.md) and a [dedicated Arch trial](../research/2026-12-21-trial-entry.md) are available. [Documentation is CC BY 4.0](../../LICENSE.md). F05 tracks software notices, dependency and artwork review, and package identifiers. |
| Supported devices and measurable release budgets | Open · engineering | Use the [M1 baseline](../research/2026-12-19-measurements.md) and [physical test plan](../QUALITY.md). Keep [remaining display checks](../tracking/SECOND-DISPLAY.md) open. |

A version update or a failed compatibility case does not change the accepted decisions. Only the maintainer can authorize superseding them. Keep implementation proposals and open product questions separate from these commitments.

## Recording a decision

Add a numbered file for a choice that would be expensive to reverse, crosses component boundaries, changes the trust model or changes the default desktop. Use the next free number after checking other work in flight. Link it above. Keep local, easily reversed decisions in code, tests or the progress log.

- **Proposed** means work can collect evidence. It does not imply acceptance.
- **Accepted** means the decision has a dated rationale, scope, consequences and evidence. Distinguish engineering judgment from a documented maintainer choice.
- **Rejected** records why the option did not meet the criteria.
- **Superseded** links to its replacement. Keep the old rationale available.

Choose routine implementation details within the established direction. Surface genuine product, licensing or trust decisions to the maintainer with a short recommendation and the tradeoff. Never infer consent from a lack of response. Update the index, current status and affected guide together when an outcome changes.

### Record template

Use the headings as a guide. A dated maintainer choice is evidence of direction. Cite runtime evidence separately for claims about what works. When alternatives were considered, record the tradeoff. For settled maintainer choices the change rule above applies.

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
