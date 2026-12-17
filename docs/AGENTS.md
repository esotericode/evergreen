# Maintaining the Evergreen documentation

Apply the [root agent guide](../AGENTS.md) as well. Keep short entry points and link to details. Use plain English, concrete user actions and evidence that a new reader can find.

## One home for each fact

| Question | Update this file |
|---|---|
| What is Evergreen and how do I get oriented? | [README](../README.md) |
| Where are we and what is next? | [STATUS](../STATUS.md), edited in place |
| What happened and how was it checked? | [Progress log](tracking/LOG.md), one new entry per meaningful work session |
| What outcome closes the milestone? | [Roadmap](../ROADMAP.md) |
| How should the desktop behave? | [Product](PRODUCT.md) and [interactions](INTERACTIONS.md) |
| What should it look like? | [Grove and wallpaper references](design/README.md) and [decision 0004](decisions/0004-grove.md) |
| Which technical choice is settled, and why? | [Decision register](decisions/README.md) and numbered records |
| Which components, trust boundaries and tests are affected? | [Architecture](ARCHITECTURE.md), [security](SECURITY.md) and [quality](QUALITY.md) |
| What did a particular version actually do? | A dated or versioned report under `docs/research/` with its method and limitations |

Prefer a link to a duplicated status or decision. Keep historical evidence tied to its original versions. Correct material errors transparently. Append a follow-up when new evidence changes a conclusion. Use repository-relative links, dates in YYYY-MM-DD form, stable task IDs and primary sources for external behavior. Do not rely on local paths or a prior chat.

## Documentation checks

Review the diff, including new files. Check all changed internal links, case-sensitive paths, tables, code fences, task references and decision states. Confirm that the README leads to a useful first task in two clicks or fewer. Check external references that support claims you changed. A successful HTTP response alone cannot establish a claim.

From the repository root, run `git diff --check` and `git diff --cached --check`. Both inspect tracked changes. Review untracked files separately. This additional lightweight Python 3 check covers the simple relative Markdown links used here, including in new files.

```sh
python3 - <<'PY'
from pathlib import Path
import re
root = Path.cwd().resolve()
errors = []
for base in (root, root / "docs", root / ".github"):
    pages = base.glob("*.md") if base == root else base.rglob("*.md")
    for page in sorted(pages):
        body = re.sub(r"^`{3}.*?^`{3}[ ]*$", "", page.read_text(encoding="utf-8"), flags=re.M | re.S)
        for target in re.findall(r"\]\(([^)\s]+)\)", body):
            if target.startswith(("https://", "http://", "mailto:", "#")):
                continue
            path = (page.parent / target.split("#")[0]).resolve()
            if root not in path.parents or not path.is_file():
                errors.append(f"{page.relative_to(root)} -> {target}")
if errors:
    raise SystemExit("\n".join(errors))
print("Relative file links passed")
PY
```

Check anchors, reference-style links and rendered layout separately when used. Read the handoff as a newcomer. Can you name the next action, where to work, how to validate it and what remains uncertain? If any answer is missing, fix the handoff.
