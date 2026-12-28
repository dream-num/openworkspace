# Paired recommendation evaluation

BP54, BP59 and WA4. Start from the [equipment rental workload](team-impact.md).
The unit is one distinct proposal for one employee. The business metric is the
number with evidence of repeated use per 400 offers. The reviewers simulate
employees. Their decisions are not an estimate of adoption by actual customers.

## Protocol

Keep all generated data under `.ref/team-learning/selection/`. Set
`EVAL_SELECTION`, `EVAL_IMPACT`, `EVAL_YIELD`, `EVAL_UTILITY`, `EVAL_VALUE`,
`EVAL_RELATIONS`, `EVAL_INTENT`, `EVAL_FRESH`, `EVAL_MULTI`, `EVAL_GUARDED` and
`EVAL_LIFECYCLE` to `1`. Run each TypeScript entry below with
`node --experimental-strip-types tests/perf/team-<name>.mts`.
Use the same harness on the two application builds. The phase variable
selects directories, so switching application code remains necessary.

1. Use `decisions` once with `EVAL_PHASE=after` or restore a sealed
   `month-after` from the same workload. Keep the seed, work, available
   and decisions files together. Fifty people work for 30 simulated days.
   The regular worker discovers the offers. Nobody calls the scanner.
   Freeze identities, work history, preview inputs and reference selection.
   An optional second run with `EVAL_PHASE=before` checks reproducibility.
   Never substitute its ballots or seed for one arm.
2. Run `votes` separately with `EVAL_PHASE=after` for each reviewer using
   its existing connection. Supply only that credential through the environment.
   Each model judges the full pool five times, with identical personas,
   choices, item IDs, order and batch boundaries. Every tenth batch has
   one additional exact repeat. Neither scores nor downstream outcomes
   appear in these requests. The harness checks the returned model and
   allowed choices. `EVAL_RESUME=1` reuses complete matching batches only.
3. Run `reuse` with `EVAL_REVIEWER=fixed` on each build using
   `EVAL_PHASE=before` and `EVAL_PHASE=after` respectively. Both copy the
   same isolated database. No external model key is needed. The test
   measures potential outcomes for all eligible offers, with explicit
   fixture authorization for every activation. It uses identical scripted
   model replies, real workspace capabilities and real service checks.
   The new build freezes the selection from each owner's initial authorized
   preview before the follow-up trials. Preserve employee and category
   counts from the original 400. Apply a fixed digest tie break within
   each group, retaining the baseline preference for dual-source cases.
4. Run `feedback` on a separate copy with the new build. It exercises
   positive and negative owner feedback, spoof refusal, cross-user
   isolation, unchanged deliveries on two days and opt-out. Those decisions
   never enter the reference month.
5. Run `selection` to verify the corpus and batch hashes and write
   `summary.json`, `paired.csv` and `ballots.csv`. Only the summary and the
   sanitized rows are for distribution. Round six covers the repeat
   control only. Keep credentials, raw prompts,
   workspace databases and chat logs private.

## Interpretation

Acceptance includes saving and enabling. A saved weekly draft earns no
live credit. A manual approval can run after a separate human activation.
Check days 37 and 51, then observe later demand on day 65. Follow the
business rules in [downstream use](team-impact.md). The strict count also
requires both skill deliveries unchanged. Reuse success divides effective
assets by accepted proposals. Explicit incompatibilities divide by all
offers. Reviewer refusals, missed deadlines and absence of observed
benefit are reported separately. Zero incompatible offers in an already
filtered pool does not establish recall on unseen negatives.

Every round supplies a single immutable ballot to both selections and both
sets of receipts. Change the selection alone on each runtime to isolate
ranking. Change the runtime alone on each selection to expose execution
differences. The first round is also a fixed-output example. The spread
across five ballots and the separate repeated batches estimate reviewer
variation. The replay shares candidate outcomes across ballots, so the
rounds do not represent independent months, live service load trials or
model calls for each different selection. The metric cannot predict
competition between two methods introduced in a different order or the
effect of moving a card to the top of a person's screen.
