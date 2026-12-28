# Downstream use in an equipment rental business

BP54, BP59 and WA4. Use the [paired monthly workload](team-yield.md)
with `EVAL_IMPACT=1` and its standard flags. Store all generated files
under `.ref/team-learning/impact/`. Do not publish workspace snapshots,
raw prompts, session data or credentials. Use the same harness on both
implementations. The phase name selects the output folder only.

Run `decisions`, then `votes` and `reuse` for each reviewer on each build.
Use a fresh reviewer ballot for every build and no second-pass substitutions.
Use `continuity` for the original technical checks and `impact` for the
downstream score. It writes `decisions.csv` and `summary.json`. Run
`edit-review` to replay delivery evidence against the current decision
rule. A human edit disqualifies a clean send. An edit without negative
feedback cannot by itself suspend automatic use. The optional
`EVAL_WEEKLY_NOTICE=1` control rerenders only the 54 weekly notices for
`votes` and saves results separately. Its choices do not replace the
original ballots. To recheck an execution change, copy the frozen after
inputs and ballots into `revised/month-after/` in the same artifact
directory and run `reuse` with `EVAL_REVISED=1` against the original seed.
Run
`entity-burst` and `flow-burst` separately against copies of the same
baseline seed for both builds.

Rentals, Maintenance, Inspection, Transport and Warranty share equipment,
repair authorizations, return schedules and service credits. The simulated
roles range from dispatchers and technicians to supervisors and managers.
Only the reviewer decisions use external models. Controlled providers
supply repeatable extraction and task outputs. People, shift constraints,
editing and follow-up actions are scripted. The test exercises the API,
real queues and storage. It cannot estimate customer behavior.

## Counting rules

- Freeze 400 unique recommendations before seeing ballots. Group by owner
  and category. Review all 30 approval routes individually. Report accepted
  and enabled choices together for adoption. A refused or undecided choice
  contributes zero assets. Preserve incompatible recommendations even when
  declined. Report conflicts between a vote and shift hours separately.
- Test again on days 37 and 51. Count one asset at most, even for two
  deliveries or repeated opens. Require current scope, both successful
  checkpoints, applied preferences and timely live flow runs. Do not count
  drafts or rehearsals. Check ongoing activity separately on day 65.
- Knowledge must show the newly indexed message within 30 seconds and
  link it to a task in both cycles. A preference must affect the answer
  in both cycles. Check explicit overrides independently.
- A selected skill must execute the expected checks and deliver two
  messages. At least one must go out unchanged. Also report the stricter
  count requiring both to go out unchanged. Compare the edit fraction
  against at least three earlier matching tasks. Missing evidence stays
  unknown. Compare observed rates without claiming causation.
- A weekly flow needs a live result opened in each cycle. A shift with
  an unopened result and duplicate opens are controls. In the browser an
  output must be visible in the foreground for 1.5 seconds. The replay
  sends the same private signal after inspecting the result. Neither
  establishes comprehension.
- For approvals run two branches on each date, including parallel approval
  and rejection. Each cycle needs a completed requester task linked to an
  approved request. A decision alone, a closed approval reminder and a
  pending parts order do not establish action. This evidence cannot
  establish that a repair actually took place.
- Compare the independent events with the product counters by owner,
  asset and revision. Preserve differences. Use effective assets divided
  by all accepted choices for reuse success, including failed saves in
  the denominator. Report the same counts by category for diagnosis.
