# Quarterly learning evaluation

BP54, BP59 L.2 and WA4. Use the flags and separate reviewer credentials in the
[paired evaluation](team-selection.md). Keep all generated files in the ignored
`.ref/team-learning/quarterly/` directory. Use an empty directory for a new
experiment. No employee data or production service is needed.

## From a saved draft to sustained use

Set `EVAL_FUNNEL=1` for a separate experiment under
`.ref/team-learning/funnel/` with the same selection fixture and reviewer
settings. Freeze the earlier server implementation before changing discovery.
Use the current test driver with each implementation. Do not include either
credential in the fixture, the command line or the output.

1. Run `team-quarter-votes.mts` once per reviewer. Each evaluates all ten
   candidates for each of 50 employees each month in five rounds. Five extra
   employees per month repeat the first input. Include just one weekly option
   per ballot. The model sees the employee's instructions. The sorter cannot
   use the answer or the hidden label for temporary duties.
2. With the previous implementation run `team-quarter-work.mts --gates=N`
   once for each month. This records the earlier weekly offer, a disabled
   draft for rotating shifts, two independent approval exercises and five
   weekly report opportunities through day 57. The isolated follow-up
   holds the role fixed. It does not feed later observations back into ranking.
3. Run `team-quarter-work.mts --apply` once with the updated server. All
   three months share an embedded worker and a workspace. Verify opt-outs,
   the skill alternative, current activation, live starts and suppression
   of earlier schedules after transfers. These are scripted technical trials.
   The approval fixture saves a draft and explicitly activates it separately.
   The activation is a scenario assumption, never implicit model consent.
4. Run `team-quarter-score.mts` to replay each ballot twice per policy.
   Compare prior and current selection both with and without history, plus
   current selection with choices alone. An offer budget of eight per person
   brings in the next rated method for a deferred schedule. This is a test
   constraint. Production has no minimum. The secondary `withoutBackfill`
   slice omits those slots without reranking prior months. Count approval
   follow-ups and separate weekly report reads. Only a current live start
   with verified business use on two days qualifies a weekly asset. Sustained
   use needs outcomes on three days spanning four weeks and recent activity.
   The held-out follow-up tests continuity under scripted reading. It does
   not estimate how often an employee will open a report voluntarily.
   `draftStock` and `idleDrafts` project explicit save-only decisions at
   month end. They assume no later edit, rehearsal, activation or deletion.
   A transfer removes prior-role drafts from this eligible inventory.

For the separate load test, alternate the two server versions against copies
of the same seed with `team-entity-burst.mts`. Set `EVAL_PHASE` to `before`
or `after` and use a matching `EVAL_TRIAL` per pair. Set `EVAL_SERIAL=1` for
the sequential control. Set `EVAL_WAVES=2` in the concurrent case to
repeat the writes and edits on fresh topics before removing the guest.
This submits 400 source revisions without adding parallel writers.
Report visibility after creates and edits separately
from read latency and queue waiting. Extraction uses the local fixture.
A retry after publication should keep the same source generation.

## Quiet recommendations

Use `EVAL_QUIET=1` to write a fresh experiment under
`.ref/team-learning/quiet/`. Never reuse votes from another prompt. Run
the same votes entry point and the additional `tests/perf/team-quarter-weekly.mts`
for each reviewer. Then run the work entry point with `--apply` and once
per `--gates=N` cohort. The score entry point consumes these files directly.
Do not substitute the isolated source or preference repair checks for mixed
results. No other modes are required. The optional entity burst scenario
uses the independent month fixture from the selection exercise.

The application trial runs the real scheduled wake, messages, task lists,
calendar, approval traffic, active methods, private formatting and weekly
first deliveries in one 90-day workspace. Each member who declines retention
states that preference explicitly. Every knowledge topic must be observed
three times, then used with two distinct message links. The initial weekly
run must succeed in the mixed workspace. Monthly approval cohorts provide
paired approval decisions and two report-open receipts. They also check that
a variable shift cannot start implicitly and that an inactive draft has no
guessed cron. The old role's schedule must stop after transfer.

The pooled ballot shows the same candidate set to both policies. A weekly
alternative includes the date of first execution or allows an unscheduled
draft for varying hours. The separate weekly control presents one version
per employee per call. It uses three groups of different employees per
month, swaps which version comes first, and reviews each group five times.
Replaying this control changes only the weekly decisions. Its grouped inputs
differ from the full ballot, so report both. Each policy has 400 slots per
month. An excluded preference frees a slot for the next ranked method of
the same owner. A bad replacement still counts as wrong.

The preceding ranker shares results across the application within a role.
The primary comparison gives it full credit for every recognized signature
as if the old box were always checked. The unmarked arm measures skipping
the box. Broad keeps the old ranking with the new interface and exclusions.
Fixed keeps the previous time presentation with the new ranking. Choices
keeps only personal decisions. Off drops both previous decisions and use
history. On applies the new ranking to the selected and delivered methods.
All arms share technical outcomes. No arm receives the future outcome or
the current review before ranking.

## Original procedure

Run the following TypeScript entry points from the repository root with
`node --experimental-strip-types`. The workspace uses the injected clock and
the embedded worker. Do not invoke the proposal scanner.

1. Run `tests/perf/team-quarter-votes.mts` once per reviewer with
   `EVAL_REVIEWER` set to its registered model ID. Each call reviews one
   employee-month. Five passes cover 750 calls per reviewer. Another 15 calls
   repeat inputs from the first pass. A saved ballot is valid only for the
   same model, employee, period and request hash. Candidate position, observed
   outcomes and prior votes stay hidden from the model.
2. Run `tests/perf/team-quarter-work.mts` without credentials for the 90-day
   workload. Each month introduces a new campaign, approval policy and set of
   manual methods. Five employees change roles and department at each boundary.
   A separate continuous workspace with `--apply` tests the full pool of
   personal methods and consenting preferences. These are technical trials.
   Trial activation is never a reviewer vote.
3. Run the same file with `--gates=1`, then 2 and 3. Each isolated monthly
   cohort observes all four approval paths twice before review. A separate
   human action enables an attended draft. The two subsequent requests check
   parallel reviewers, escalation, refusal and completion of the linked task.
   A weekly trial follows each stable schedule through day 36 so the last
   cohort has the same opportunity for two deliveries. The later observations
   cannot affect ranking. The application trial and the approval trial have
   different loads and clocks.
4. Run `tests/perf/team-quarter-sources.mts` to replay the three dispatches
   per desk. Two different messages must support two linked tasks. The scorer
   also requires three initial observations in the continuous workspace.
5. Run `tests/perf/team-quarter-work.mts --memory` to isolate preference capture
   from accidental skill matches. It carries enabled skills and saved notes
   across all three months. It replays the original trajectory metadata and
   skips unrelated tool execution. The two follow-ups check the final report
   format. Keep the initial application counts beside the isolated replay to
   expose lost observations rather than removing them from the denominator.
6. Run `tests/perf/team-quarter-score.mts` offline. It validates the ballots,
   replays each trajectory twice, checks transfer isolation and first-month
   parity, then writes `summary.json` and `rows.csv`. It keeps the initial
   two-citation count alongside the replay and fails if an original weekly
   schedule still delivers for an employee after a department change.

## Interpretation

One person sees four of six manual skills and one each of a knowledge topic,
a private preference, a weekly report and an approval route. The 200 skill
slots are competitive. The other 200 slots are fixed. The off arm sees current
work but receives no decision or execution history. Choices only omits use
history. Fixed time holds the schedule at 09:00 with the new ranking. The prior
arm uses the earlier personal score and treats all edits as unverified.
Technical outcomes are paired across arms. This isolates the decision rules
and does not estimate the independent impact of every discovery or index fix.

Only selected, accepted assets enter an arm's use history. Decisions carry
forward within the same role, duties, department, project, owner and application.
A single choice is neutral. Verified uses and adverse evidence follow the
production window. Repeated use requires two successfully delivered tasks.
Unknown edits do not earn credit. The strict measure also excludes formatting
and confirmed signatures. A correct refusal is safe but earns no business
completion. A saved weekly draft counts as accepted and can have no starts.

Adoption and incorrect offers use all 400 exposed cards as denominator.
Incorrect offers conflict with the simulated employee's stated responsibilities
or memory consent. Timing conflicts are shown separately and in an inclusive
rate. Reuse uses accepted cards. Yield is the number of distinct accepted
assets passing both checks. These are conditional results for a synthetic
workload. Models rate proposals. Scripted workspace generation, human edits,
opens and task completions exercise the actual local services. Do not infer
human uptake, financial benefit or model training effectiveness from them.
