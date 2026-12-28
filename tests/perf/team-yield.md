# Effective reuse in one month of secretary work

BP54, BP59 and WA4 cover personal learning, reuse and proactive work. Measure
assets per 400 offers. Count each recipient, category and title once. Five
departments share a simulated month with 50 people, expiring authority,
policy changes, transfers and source edits. Daily secretary wakes discover
suggestions. The test never calls a scan.

## Ordinary paired comparison

Use a clean local fixture directory for each pair of implementations. Keep
the test harness the same on both. Run the baseline against the earlier
server code and the candidate against the new server code. The phase label
only selects files. It does not switch implementations. Keep generated
data under `.ref/team-learning/yield/`. A seed contains a private test
workspace and must never be uploaded or committed.

Run each entry point from the root with
`node --experimental-strip-types tests/perf/team-<name>.mts`.
Set `EVAL_YIELD`, `EVAL_UTILITY`, `EVAL_VALUE`, `EVAL_RELATIONS`,
`EVAL_INTENT`, `EVAL_MULTI`, `EVAL_FRESH`, `EVAL_GUARDED` and
`EVAL_LIFECYCLE` to `1`. Leave iteration options unset for a new pair.

1. For each `EVAL_PHASE` of `before` and `after`, run `decisions`. It freezes
   a sample before any reviewer sees it. The 30 manual approvals receive
   individual judgments. The other categories are grouped per person.
2. For each phase run `votes` once per reviewer. Pass only that provider's
   credential to that process through the local evaluation environment.
   Set `EVAL_REVIEWER` to `gpt-6.3-astra` or `qwen-plus`. No credential is
   needed for the replay or scoring commands. Run `score` after both ballots.
3. For each phase and reviewer run `reuse` and `weekly` on independent copies.
   The former verifies the output or action on days 37 and 51. It observes
   activity again on day 65. The latter advances to each due weekday for
   five weeks with no manual invocation. Never credit a test or a saved draft.
4. Run `continuity` then `yield` after all four pairs finish. The first
   produces `two-cycle-summary.json` for direct use. The second replaces
   all 54 weekly rows in each group with scheduler evidence. Its
   `yield.json` keeps all 400 offers in the denominator. Compare the count
   against accepted offers as a separate rate. Never add the two samples.
5. For independent latency checks run `flow-burst` and `entity-burst` on
   both implementations. Both start from the baseline seed. Use one load
   test at a time, reverse the order for a repeat and check warm reads as
   well as time to visibility.

## Interpretation

The reviewer service supplies the decisions. The follow-up uses scripted
employees and a controlled conversation provider with the real workspace
services. A rejection or an uncertain vote is distinct from an objectively
incompatible recommendation. A correctly rejected expense request exercises
a valid path. It earns no positive approval activity. An incomplete task
fails every dependent preference check. A missing checkpoint invalidates
the comparison.

When isolating a change in notification wording on archived decisions,
`EVAL_WEEKLY_NOTICE=1` selects the new weekly ballots for `votes` and
`weekly` in the after phase. The iteration scorer reads the previously
verified mixed replay under `revised/`. It checks the notification digest,
preserves all non-weekly results and replaces the entire weekly category on
both sides. Keep this analysis separate from a fresh month.
