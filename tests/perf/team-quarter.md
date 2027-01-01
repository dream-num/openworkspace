# Quarterly learning evaluation

BP54, BP59 L.2 and WA4. Use the flags and separate reviewer credentials in the
[paired evaluation](team-selection.md). Keep all generated files in the ignored
`.ref/team-learning/quarterly/` directory. Use an empty directory for a new
experiment. No employee data or production service is needed.

## Current duties, attention and later work

For BP54, BP59 and WA4, add `EVAL_ADAPTIVE=1` to the quality flags and select
one local reviewer with `EVAL_REVIEWER`. Use a fresh ignored
`.ref/team-learning/funnel/adaptive/` directory and the recovery procedure below.
Collect the first mixed workspace with the preceding implementation and
`EVAL_PHASE=before`. Set the phase to `after` for the current workspace,
the three independent approval cohorts and the ballots. Collect the employee
ballots with `team-quarter-votes.mts`. Repeat with `EVAL_EMPLOYEE=0` for
the relaxed control. Use the same local reviewer for the separate
`team-quarter-votes.mts --retention` task. Run `team-quarter-score.mts` once
for each ballot mode. The relaxed control writes files prefixed `relaxed-`.
The offline workspaces receive no credentials. Keep all generated files out of Git.

The main employee sees the whole choice set with a specific upcoming job,
limited attention, existing shortcuts, temporary coverage and setup costs.
The employee may decline every option. No target acceptance rate is imposed.
A commitment requires an immediate nomination, a persistent preference or
explicit activation. A saved draft still counts against attention and accrues
in the backlog, but earns neither adoption nor reuse. A deliberate refusal
is different from uncertainty. The known incompatibilities include redundant
shortcuts and reports in addition to scope exclusions. These are synthetic
constraints, hidden from the ranker. The initial relaxed ballot and the
employee ballot differ in both the decision contract and the evidence given to
the judge. Compare policies only within the same ballot.

Check how often the employee would take nothing from the displayed set.
Separate the next job named in advance from other skills, including how
often that job did not appear. The concrete need in the ballot makes these
jobs easier to accept. As a sensitivity check, keep all exposures in the
denominator and exclude nominations pending review and approvals needing a
separate activation. Report the remaining commitments and two uses without
any edits. These diagnostics never feed back into ranking.

Every arm leaves empty positions in the original eight slots per employee.
`previous` uses the preceding no-fill policy, `on` uses the new policy and
`priorOff` and `off` omit owner feedback. `immediate` discards only prior
months. This isolates accumulated learning from an immediate response to an
offered method. `singlePass` omits the following daily check. `choices`
omits past execution results. `purposeOnly` changes only weekly eligibility on
the current evidence. Cross `previous` with `fixedAfter` on the old receipts
and `fixedBefore` with `on` on current receipts. Every arm uses identical
reviewer decisions and is replayed twice. Report both count and yield per 100
actual cards. Several cards can share a single notification.

Saving alone earns no use. Under the employee contract, approval trials
require explicit intent before crediting a separate scripted activation.
Report the stricter count with no such activation or draft edits separately. An earlier correction remains a miss
even if Drive later records a repair. At quarter end, after all earlier
measurements are frozen, probe earlier work in the final workspace. Check a
third independent citation, the older preference against the requested layout,
and the same live weekly flow in a later month. For skills, issue one new
task per area, hide previous decisions, allow no match and include unrelated
requests. Require both an independent correct selection and unique automatic
selection with completed operations. A transfer ends the earlier assignment.
The follow-up records untested jobs, unobserved approval retention and the
immature third cohort separately. It is a common technical stress test of
retained methods, not an independent deployment of every possible decision.

## Quality and attention

Add `EVAL_QUALITY=1` to the recovery flags and set `EVAL_REVIEWER` to
the same reviewer name for voting and scoring to restrict the run to that
reviewer. Start in an empty `.ref/team-learning/funnel/quality/` directory.
Use the recovery procedure below for the two mixed workspaces. Freeze the
same votes, delivery receipts within each revision and approval follow-up
for each replay. The baseline restores the earlier component score and
input tie order. Neither ranker receives the private veto or future edits.

- `previous` and `on` fill 400 slots per month. `rankOnly` isolates the
  new ranking without the weekly pause. `choices` removes skill delivery
  feedback. `priorOff` and `off` remove personal history on each revision.
- `selective` applies the notification shortlist and leaves a paused weekly
  slot empty. `selectiveOff` uses the same gate without personal history.
  The extra `noFill` and `noFillOff` sensitivity check also leaves every
  other vacancy open. Only the top four skills can qualify. A memory opt-out
  or irregular hours cannot promote a lower-ranked skill.
  All arms retain access checks and current work evidence. Each arm and
  round carries its own choices and results across months.
- Count one exposed suggestion as one interruption. The page may group
  several in one notification. Report the actual count, effective assets
  per 100 exposures, total effective assets, acceptance per exposure,
  effective reuse per acceptance and wrong-scope offers per exposure.
  Skipped cards have no vote in those denominators. Review the effect of
  weekly replacements separately.
- The workspaces exercise real capabilities for candidate discovery,
  activation and downstream use. The per-reviewer decisions, unedited draft
  inventory and counterfactual rankings are simulations. Edits have a
  deterministic exogenous component. A rise in correction frequency cannot
  be attributed to learning without a matched comparison.

## Recovery under load

Add `EVAL_RECOVERY=1` to the funnel settings below. The working directory is
`.ref/team-learning/funnel/recovery/`. Use the same driver on both revisions
and run `team-quarter-work.mts --apply` once on each. Set `EVAL_PHASE=before`
only on the baseline run. This writes its receipts to `before/`. Collect the
three `--gates=N` cohorts once with the current schedule policy, including
the manual alternative for rotating shifts. Run the two sets of ballots
and the scoring script as below. Both revisions use the same ranker,
schedule rules, approval proof, extended follow-up and fixed ballots.
Discovery, delivered work, actual activation and first runs come from
each revision's own mixed workspace. Compare `previous` with `on`, and
`priorOff` with `off`. Report injected interruptions separately from the
monthly measures. No fault frequency is assumed for normal work.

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

## Independent cohorts

Use `tests/perf/team-isolated.mts` with one argument per process, in order
`A`, `B`, `C`, `D`. Use the same local evaluation connection for each
process via `EVAL_LOCAL_KEY` only, with the employee, adaptive and lifecycle
options of the quarterly trial. This fixture uses the loopback model configured
in `team-workspace.mts`. Run each arm separately, with a new output directory
for a new study. `node --experimental-strip-types tests/perf/team-isolated-score.mts`
checks isolation, completeness and individual outcomes and writes CSV data
under `.ref/team-learning/isolated/`. A restart may reuse completed panel
responses within the same arm for identical input, model, batch and round.
It creates a new workspace and repeats the business operations.

| Arm | Current business source | Initial private assets | New learning |
| --- | --- | --- | --- |
| A | Original messages, knowledge module absent | None | Off |
| B | Indexed passages | None | Off |
| C | Indexed passages | A checklist and two-step manual flow per person, some preferences | Off |
| D | Indexed passages | The same starting conditions, independently created | On |

Each arm gets its own database, Drive, organization, people and model connection.
The scorer rejects repeated database, sample row, checklist or flow identities.
No arm loads another arm's proposals, votes, history or assets. A through C
opt out of capture and have no recommendation inbox. Only D starts the 50
scheduled personal agents. D compares against C for the combined effect of
proactive work and learning. This is not an ablation of ranking alone.

Each 30-day period provides at most 400 opportunities across six repeated
methods, one weekly routine and a possible private preference per employee.
After executing the operations the fixture records grouped trajectories and
simulates corrections. Scheduled reviews generate proposals. There is no
manual scan or backfill. The day-23 sample covers the current workload, with
out-of-panel items counted separately. A proposal is a potential interruption,
not a count of push notifications. The same model judges each inbox five
times against an employee's responsibilities, coverage, near-term needs and
cost of setup. Three identical affirmative votes are required. A known conflict
cannot be enacted. Drafts, skips and split decisions do not count. Wrong offers
are known conflicts, not all refusals. The evaluation knows about shortcuts
and coverage that need not be visible in the observed tool traces.

For the attention cost, count listed recommendation notifications over the
whole period, including reminders after the panel. Also report a count with
asset review notices. A bundle can contain several proposals. A yield per
100 notifications divides the panel's qualifying assets by the number of
inbox records, without attributing the decision to a particular reminder.
For a separate check on preferences, restrict the first round to people
who allow a preference and can choose their own layout.

All arms process the same monthly release decisions five times, in batches of
ten, using current sources and ignoring drafts. The harness supplies the scoped
context from each product and explicitly applies any starting checklist and
preflight flow. Only round one can complete a linked task. The approval app
checks the actual route independently. Five requests each month receive a
scripted refusal. Report closing the task separately from matching an otherwise
unobservable preferred format. The model may correctly choose the default when
there is no preference on record.

D also tests accepted skills through Copilot on two distinct days and next
month with a paraphrase. Record unique automatic selection, successful checks,
their order and a nonempty completed answer. This tests execution, not factual
accuracy of the answer. Former assignments are negative controls. Weekly
delivery requires a completed live run with output. Open receipts are scripted.
Repeated votes never count as separate uses. Two-day yield counts skills
demonstrated twice in the adoption month. The stricter retained yield additionally
requires a successful next-month check, or consecutive months of real weekly
deliveries or consistently applied memory. The final cohort has no follow-up
month. None of these are measured human preferences or productivity estimates.

### Checking business answers

An empty catalogue can support a correct abstention without establishing
a successful business outcome. After D finishes, run
`node --experimental-strip-types tests/perf/team-isolated-evidence.mts`
with the same local connection. This supplementary test reconstructs
the jobs accepted in the first month from fresh observations in a new
database. It reads only employee decisions and case labels from the panel.
The next month contains new open and closed records with random codes.
The agent sees neither the expected code nor the method ID in the request.
Score a grounded answer only when the correct source was read, the open
code was returned and no unrelated or closed code was reported. Separate
that outcome from automatic skill selection, completion of all checks and
the reassignment control. Keep these results separate from the original
quarter. This is one execution probe per accepted job, not another vote.

## Active recommendation comparison

Run each arm in a fresh process with the local connection and the same settings
as the independent cohort test. Use a clean `.ref/team-learning/ac/` directory
for a new series or append the same `--series=<name>` to all commands to keep
earlier results. Keep only the local credential in the test process. Do not
commit the artifacts.

```sh
node --experimental-strip-types tests/perf/team-isolated.mts A active
node --experimental-strip-types tests/perf/team-isolated.mts C active
node --experimental-strip-types tests/perf/team-active-score.mts
```

### Business time and a matched start

Add `--fixed-work` alongside `--temporal` to both arms and the scorer for a completion measure independent of adoption. Run both versions with the same fixture files and separate fresh series. Day 27 gives one task to every employee even if they refused every offer. Each month ten tasks have a direct answer, twenty need linked evidence, ten lack confirmation and ten contain a conflict. Score the thirty positive tasks and twenty safe explanations separately. The scorer checks the fixed assignment and input digests, the required successful operations and the task count. `fixed-work.csv` contains one row per execution. The check compares hidden identifiers and detects an explanation by text. It does not judge every possible wrong answer. Report incorrect disclosures separately.

The day 20 historical probes include confirmations where content is required. Day 21 tests the same methods with missing or contradictory evidence in `stress.json`. Exclude the latter from historical reuse and adoption denominators. These tasks run once per workspace. Repeat only the blind inbox decisions and the release judgments five times. Count each notification inserted for the employee, including other apps and later withdrawals. A replay is a sensitivity check for adoption. It cannot produce another business delivery.

Run `node --experimental-strip-types --test-force-exit tests/perf/team-cycle.mts` separately to test learning within a team. It uses the offline fixture, a fixed clock, real work records and the private learning repository. Three different tasks establish one strategy. A fourth checks selection without naming the additional source. A correction or a failed reader should remove that choice on the next task. A separate case verifies revision binding. Keep these deterministic tests out of the employee ballots and business completion totals.

The dated-records-v2 assignment uses appointment content as the calendar evidence. The message supplies an independent confirmation or dispute. Regenerate both arms for comparisons across this fixture change.

Append `--temporal --series=<fresh-name>` to all three commands above. This
uses the same 50 people, initial checklists, active preflight flows, eligible
private preferences and business records in separate databases. Verify the
seeds from the applied checklist, active flow steps and saved notes.
Check the enabled revision against its own draft. Drive's save timestamps
are local to each database and cannot identify equivalent steps.
Physical identifiers must be disjoint. A windows only the personal proposal
and observation paths at the start of each month. C keeps cumulative history.
Both can use authorized saved assets. The unequal initial endowments
described for the original study below apply only without `--temporal`.

Use 30-day business periods. A deterministic permutation assigns 240 of
the 400 potential slots to continuing jobs, 100 to revised rules or duties
and 60 to new work. Transfers change the scope even for a continuing job.
Evidence must qualify on its own. Each day has a fixed observation checkpoint.
Review and record decisions at 06:00 UTC on day 23. Wall time spent waiting
for the model does not advance business time. Disable the timer's digest
slots in the fixture and request the ordinary digest on day 30 for every
employee. Count every delivered notification, including test controls and
withdrawn items. This is a controlled monthly digest cadence.

Each month 15 separately seeded temporary assignments exercise expiry,
withdrawal and extension. Check historical knowledge at the same business
date as known on day seven and at the checkpoint. Apply the enabled skill
through its ordinary eligibility check on days 8, 12 and 18. Report wrongful
application among expired or withdrawn probes and successful application
among still-current controls. These probes test access to a method. They
do not simulate granting an actual approval privilege.

Repeated errors are previous conflicts for the same employee, department,
occupation, business purpose and reason divided by all displayed cards.
The first month has no prior period. Count only in-scope prior skills that
were selected without an ID and completed with matching evidence, previously
enabled reports with a current marker, and still-applicable prior preferences
on completed handovers. Divide by the corresponding opportunities. Also
report previously successful methods offered again and distinct new results.
Count an undecided proposal displayed again as another exposure, retaining
one proposal identity. A different arm, owner, purpose or a prior decision
invalidates a repeated ID. Separate skill checks by original job type
(attempts, successes). Report an additional sensitivity estimate weighted
by the original 60/25/15 opportunity mix only when all groups have observations.
The aggregate history rate includes automatic reports and preferences.
For the fixed composition rate, give the standardized skill rate six slots,
previously enabled reports one and previously saved preferences one. These
are the original eight opportunities per employee. Do not publish a fixed
rate when a stratum is empty. A knowledge validity check supplies evidence
for eligibility and is scored separately. Keep the raw counts alongside the
estimates. A second sensitivity check weights the six task slots equally
in place of the continuing, revised and new job weights. Neither weighting
fixes both distributions at once. Neither isolates model variation,
queue pressure or selection.
In both groups, the owner can check the provenance of an active skill
before being offered an equivalent one. A cannot use that provenance
query to restore prior votes to its ranking history.

The temporal scorer also writes `content-coverage.csv`. This retrospective
audit requires a content read for a follow-up that asks for message text or
booking details. A directory entry and a matching task code alone cannot
pass it. This is a necessary condition, not proof of every factual claim.
Keep the primary score for comparability. For the separate investigation,
run `team-source-check.mts` in a fresh process per `--origin=1` and
`--origin=2` with the same series and temporal flags. It repeats the selected
failed lookups in a disposable workspace before and after adding the missing
records. Use `--directories` for one previously passing directory case per
paraphrase. These probes never contribute votes or successes to the main run.

The scorer checks each archived synthetic prompt, options, model, batch
and output before replaying decisions. It compares a shared frozen five-vote
vector on matching cards and distinguishes exact batch matches. It never
counts a replayed decision as an actual execution. A separate workspace
rerun with `--replay` fails on a changed ballot in temporal mode. The
following fallback applies only to the older comparison.

For a second run, append `--replay` to each command. The new workspaces
write to `.ref/team-learning/ac-replay/`. The panel reuses a recorded ballot
only for an exact hash match of arm, model, round, batch, reviewer, prompt
and options. Missing or changed batches require the configured model. Never
copy an asset, database, task outcome or a different arm's answers.
The scheduled workers and business checks run again, including fresh model
calls for automatic skill selection and execution.

After an interrupted live arm, preserve its folder as `<arm>-interrupted`
and append `--resume` to the live command for that arm. The workspace
starts empty. Only matching ballots from the same arm can be restored.
The scorer checks their hashes and votes against the original archive.
A read still waiting at the five-minute deadline is cancelled and
scored as a failed attempt. It cannot erase other employees' results.

For an optional diagnostic, run `team-source-check.mts` with the live
series name. It reconstructs first-month methods whose next-month chat
search failed despite correct selection and ordered steps. It checks the
same request before and after adding corroborating chat messages and
calendar events where relevant. A direct request tests the method alone.
These paired cases use a fresh workspace and never enter the cohort scores.

All 50 personal agents receive normal scheduled wakes in each database. The
same enterprise policies, revisions and draft distractors are posted separately.
Verify retrieval by every employee and compare current policy digests. Personal
decisions never publish organization knowledge or leave the arm.

A begins without personal assets and uses a monthly view of personal
proposal and capture history for recommendations. C begins with a checklist
and a preflight flow per employee and a subset of personal format preferences.
The fixture uses the repositories bound to the running agent. The test
server opens a second connection for inspection, which cannot change what
the worker sees. Check both filtered paths on day five and again before
the monthly audit reads any rows. Count each previous proposal once per
person in the audit. A single roster observation preserves the transfer
boundary. C also sees previous decisions and activity. Both retain access
to accepted assets for execution and authorization. Current duties, existing
schedules, followed preferences and consent apply in both arms. The contrast
measures initial assets and cumulative history together. It cannot isolate
the individual contribution of ranking.

Each month offers at most eight slots per employee. Eligible skills, a weekly
report and a possible preference are judged on day 23. Check for an
inbox link before submitting a card to the panel. Skill links open the
current list. Flow and preference links must match the specific reference.
Report any unreachable offers separately. A temporary assignment
can yield many observations but ends earlier than continuing duties. The
employee panel receives competing offers together without an arm, the answer
key, or an indication that any offer must be accepted. The same fictional
employees are evaluated five times with the local model. Do not count repeat
votes as independent people. The controls can have different numbers of
offers. Do not add offers to fill empty slots.

The reuse denominator counts two in-month cases per accepted skill and one
per accepted flow or preference, including failures to activate. Each skill
must be uniquely selected, execute the observed checks in order, read the
correct source and return the new open reference without a decoy. A scheduled
report must contain the current exception marker. A saved preference must
match the format of an approved and completed handover. Measure these as
simulated business outcomes. They cannot establish human satisfaction,
reading time or money saved. An asset qualifies only if every in-month
case passes. Divide the distinct qualifying assets by all notifications created
for the 50 people. Count each successful notification insert once after the
transaction, including unrelated work, reviews, reminders, initial setup,
and items withdrawn before month end. A single notification and its paired
attention item, push or email count once. Retries that insert nothing do not
count. This measures notification volume, not confirmed human attention.
Check all listed IDs against the cumulative delivery history, use the new
deliveries in each month and export counts by application and category in
`notifications.csv`. Runs without a delivery history cannot recreate this
denominator from a snapshot. Report recommendation-only yield separately.
Cross-month retention additionally requires
a successful use in the following month. Reassignments are negative controls.
The last cohort has no subsequent observation period.

Score archived provider responses against the original input positions.
Match a separate fingerprint of the full prompt and options across the
five repeats. Report the subset with identical batch inputs in all arms.
Freeze one five-vote vector per identical employee, month and card and
recompute acceptance offline to estimate sensitivity to model variation.
The other competing offers in a batch may differ. Do not impute a different
execution history or reuse count to the replay. Approval previews come
from the active published template before submission. Retain raw routing
errors even when a preview prevented incorrect handling.
