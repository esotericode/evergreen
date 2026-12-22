## Outcome

What changes for the user or next contributor? Link the work ID and relevant roadmap outcome.

For any user-facing UI change, summarize the design check you made before implementation. What was the user trying to do, where would they look first, and what happens on completion or cancellation? Which existing workflow did you check for regressions? Check the placement guidance in `docs/INTERACTIONS.md` and the review in `docs/QUALITY.md`.

## Evidence

List checks actually run, environment, observed results and any skipped checks. For interaction changes include the relevant quality cases in `docs/QUALITY.md`, keyboard behavior and performance impact. Use synthetic data in captures.

## Risks and recovery

Explain any compatibility, trust, dependency or migration impact. How can a regression be detected and reversed?

## Handoff

- [ ] Updated the live handoff and added an evidence entry for material work.
- [ ] Reconciled affected decisions, interaction rules and test guidance.
- [ ] Reviewed the diff for accidental files, sensitive data and unsupported claims.
- [ ] Recorded remaining work and the next concrete action, or explained why there is none.
