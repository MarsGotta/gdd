# Metrics

`gdd metrics` derives every figure from four sources and nothing else: the logs (`gdd/log/<id>.jsonl`), the tool's journals (`gdd/log/<id>.engine.jsonl`), the blueprint and git. Run it again on the same folder and it gives the same tables, so a benchmark can recompute them from a run's project folder alone.

```sh
gdd metrics --all --format json             # one object: {"schema": "gdd-metrics/3", "tables": {...}}
gdd metrics --all --format jsonl            # one row per line, each with "schema" and "table"
gdd metrics --all --format csv --out dir    # one file per table: changes.csv, steps.csv, ...
gdd metrics --all --summary                 # what a person reads
gdd metrics empty-cart --format json        # one change
```

It needs neither git nor the blueprint to run: without git the columns that come from git are null, and without a blueprint there are no caps and no tiers. `--all` reads every log and every journal of `gdd/log/`, so the `engine` table holds every call of the layer, even one whose change never wrote a line: a program finds them all with `gdd metrics --all --format jsonl` and the rows whose `table` is `engine`, without knowing any id. There is no single journal for the whole project on purpose: every change's bookkeeping commit would carry a different tail of it, and two changes shipped by pull request would conflict on it.

Schema `gdd-metrics/3` names the gate results table `gates`. It uses `gate` and `expected_gate` for gate identifiers and `sent_back_gates_*` for failures counted against the cap. A column that can't be known is `null` (empty in CSV). Lists are JSON lists, joined with `;` in CSV. Times are UTC. Minutes have one decimal unless they are whole by their source.

## changes: one row per log, the blueprint's left out

Every cap a row gives, the `_allowed` columns, and the tiers of its gates come from the blueprint the change obeyed, the one every other command reads for it, and once it shipped from the one the main branch held where it went in: the commit its `ship` step names, its `in` or else its `head` (the main branch's today where it names none). Never from the copy: an edit nobody committed rewrites no history. Without git, or where git holds no blueprint, from the copy.

| Field | Unit | Where it comes from |
|---|---|---|
| change | id | the log's name |
| kind | `change` or `setup` | `standing-checks*` and `gates-*` logs are `setup` |
| color_planned | color | the first `brief` step |
| color | color | the last `brief` step |
| color_touched | color | the last `review` step's `color.color`, on what was touched |
| rose | bool | color_touched above color_planned |
| zones, uncovered | lists | the last `brief` step's `color` |
| scenarios | count | distinct ids in the brief's `scenarios` list, zero for an empty list. Without a list, count the distinct ids tagged `@brief:<id>` and `@id:<scenario>` in its feature files. Reads the recorded seal when available, otherwise the working copy |
| files_changed, lines_added, lines_deleted | count | `git diff --numstat <start> <head>`, head being the last gates' `head` or the change's branch; null without git |
| events, steps | count | readable lines, and those that are steps |
| minutes_work | minutes | as the counter counts them, from the first event to the last, without the waits for a person |
| minutes_waiting | minutes | each `ask` to the event after it |
| minutes_parked | minutes | always null: no event says a change was set aside |
| minutes_to_ship | minutes | the first event to the `ship`, waits included |
| minutes_after_gates_passed | minutes | from the first `gates` step that failed nothing since the last `brief` step to the `ship`, or to the last event, without the waits for a person, as minutes_work counts them; null before such a step, and when the last brief stopped. `gdd next <id>` says the same up to now while the change hasn't shipped |
| builds, checks_launches | count | `build` and `checks` steps |
| rounds_used, rounds_allowed, rounds_raised | count, count, bool | builds after the first, excluding a verified merge of corrected checks (`seal_only: true`), or checks launches after the first in a setup log. A merge that changes the product costs a round. At the limit its report is refused until the person grants another attempt. `verify` flags earlier logs that went over. Older builds count as before. The limit is `rounds_per_change` and a waiver can raise it |
| sent_back_gates_*, sent_back_review_* | count | gates that failed, reviews that said `fix`, against `fix_rounds_per_gate` |
| minutes_used, minutes_allowed, minutes_raised | minutes | against `minutes_per_change` |
| runs_before_review_* | count | gates runs that ran a gate whose `runs` is `before review` |
| tokens_used, tokens_allowed, tokens_raised | tokens | every `tokens` of the log, against `tokens_per_change` when it has one. A report that gave none adds nothing, so it is what was reported and never the whole spend: `gdd limits <id>` says how many reports gave none, and the summary counts the steps missing them |
| seconds_each_round_most, seconds_before_review_most, and their _allowed | seconds | the slowest run of each tier of gates, against its tier |
| waivers, lowerings, asks, asks_answered | count | events of the log: `lowerings` counts its `lower` events, each a person lowering its color |
| gates_runs, gates_first_try | count, bool | the first `gates` step passed |
| reviews, review_first_try | count, bool or null | `review` steps a reviewer did, and whether the first of them said `pass`; null when no reviewer reviewed it |
| reviews_by_layer | count | `review` steps the layer did itself (`"by":"layer"`), where the blueprint's color says `reviewer: when-needed` and nothing was left for a reviewer to judge. They are counted apart: not in `reviews`, not in the first-try rate, and in the role totals under `gdd`, never under `gdd-review` |
| reviews_to_checks | count or null | reviews that sent the change back to whoever wrote its checks because a finding named a sealed check (`fix_role` `checks` or `checks-then-build`), leaving out those whose color rose, which go back to Brief. Null for a setup log |
| gates_to_checks | count or null | gates runs that sent the change back to whoever wrote its checks, because a gate with `fails_to: checks` failed, such as one of planted faults. Null for a setup log |
| fixes | id or null | the shipped change its brief fixes, `--fixes` on `gdd brief` |
| parts | `asked`, `one_thing`, `part_of` or null | how its first `brief` step took the request (decision 178): the person's answer to a question of parts in its log, `--one-thing` or `--part-of`; null where it says nothing, as a green change, a fix or a log written before may |
| left | list | the gates a person left for afterwards with a `waiver` and that the last run before ship left out |
| owes | list | once it shipped, those of them no `gates` step with `owed` ran yet; empty before the ship |
| fix_adjusted | bool or null | whether an `adjust` step of the blueprint's log named the change it fixes since this one was briefed; null when it fixes none |
| brief_corrections | count or null | questions asking the person to approve the brief that came back with a correction: they answered something other than the yes (`answer`), or a new version of the brief came before it, while it was the last question asked. Null when nobody was asked to approve a brief |
| ended | `shipped`, `stopped` or `open` | a `ship` step; or a next step stopped for a reason other than waiting for the person |
| close | `waiting`, `quiet`, `closed`, `unreleased` or null | once it shipped: it waits for a person's verdict; it promised nothing and its days in the blueprint's `closing.days` haven't gone by; a `yes` or a `no` closed it, or it closed by itself; or, where the blueprint's `closing.from` is `release`, no `release` step of the blueprint's log holds it yet, so it isn't in use. With `release` the days count from the first release, of those up to the last one, whose head holds what it shipped, which git says. A release that already held the revert of what it shipped doesn't count unless it holds the revert of that revert too, and a change the last release of no place holds, where a release's `where` names a place, was rolled back: both read `unreleased`. Without git, from the first release written after its `ship`. Null before the ship |
| undone | commit, `false` or null | the commit of the main branch that reverted what it shipped, by the line `git revert` writes for the commit its gates passed on, the `head` or the `in` of its `ship` step, or the merge that brought one of them in; `false` when git was read and holds none; null before it ships and when git couldn't be read |
| verdict | `yes`, `not-yet`, `no` or null | the last `close` event |
| withdrawn_before_use | boolean | true when the closing `no` recorded that no release had yet put the change in use. The summary counts it under `withdrawn before use` and omits it from the count of negative verdicts on use. A later release leaves the classification intact. A historical `no` without that field still counts as a negative verdict. |
| days_to_verdict | days or null | from when it came into use, its `ship` step or the release that first held it where the blueprint's `closing.from` is `release`, to the `yes` or `no` that closed it; null when it was closed before any release held it |
| stop_reason | code | `cap-spent`, `review-stop`, `seal-broken`, `cannot` |
| next | step | the next step the tool derives |
| tokens | tokens | the sum of the steps' `report.tokens` |
| role_seconds | seconds | the sum of the steps' `report.seconds` |
| assistant_tokens | tokens | attributed assistant input plus output |
| assistant_input_tokens, assistant_output_tokens, assistant_cache_read_tokens, assistant_cache_write_tokens | tokens | attributed shares of the hook's reported counters |
| assistant_seconds | seconds | attributed share of the hook's reported time |
| suspect_times | count | role steps written in the same second as the step before |
| verify_errors, verify_warnings | count | `gdd verify` of the log, without git, with the journal telling the layer's own lines apart |
| invocations, refusals | count | journal lines of the change, and those that refused |
| launches, launches_not_started, launches_timed_out | count | journal lines of `gdd launch --run` |

## steps: one row per step event

change, line, ts; step; role (the report's skill) and skill_version; level; model; round; result (the report's result, the verdict of a review, pass or fail for gates); caught; seconds, tokens and tokens_read, as the report gives them; seconds_since_previous, from the event before with a time, which is how long that step took if it was written when it closed; suspect_time, true when a step that takes time (checks, build, gates, review, reading) has the same second as the step before it, the sign of a log written afterwards, unless the journal shows that each of the two was written by its own call of the layer; by_layer, true when the journal shows a call of the layer wrote that line; by, `layer` for a step the layer did itself with nobody launched (a merge of corrected tests, a review nothing was left for), else null. The blueprint's `research` step is a row with no role: whether Prepare looked anything up, and what, is in its `sources` or its `none` in `gdd/log/blueprint.jsonl`.

Only older logs flag a fix for missing citations: the layer now refuses such a fix (`unbacked-fix`) and writes no step. For a flagged fix, `uncited` counts distinct finding numbers without a citation, including in logs that repeat a number. Zero means the flagged fix gave no numbered finding at all. Other steps leave this column null. The summary counts flagged reviews and adds their uncited findings.

To compare what the builder declared with what the brief left open, use the step's `change` and `line` to read `decisions` in the build log. An empty list records an explicit report of no choices. A missing field is unknown. To recover the choices shown at shipping, use the most recent build with a `decisions` array and no `seal_only: true`.

## gates

Each row represents one gate that ran or was skipped. It identifies the change, run number, log line, head, start, gate and tier (`each round` or `before review`). A run of what a change owed, made once it shipped, is a run like the rest here, and counts against no cap in `changes`. A run gives the command, exit code, measured seconds and result (`pass` or `fail`). An omission has `result: "skipped"` and its logged reason in `why`. Its command, exit and seconds are null. A path filter can exclude a gate, or a failure can stop a later tier. Old logs can only show the omissions they recorded.

`failure_cause` compares a failure with the next pass of that gate in the same change. It gives `gate` for changes confined to the gate's paths, `product` for changes elsewhere, `environment` for the same head or an empty diff, and `open` when no pass follows. A head Git cannot compare leaves the cause null, as do passes, skips and gates that only report. See the [README](README.md#how-a-changes-state-is-derived) for the paths counted as the gate's.

`slow` marks a run that took more than five seconds and more than twice that gate's median across its last ten timed runs in the project. The layer needs at least three earlier runs with timings and leaves out probes. `recent_median_seconds` holds the median used for the flag. The summary lists flagged runs with their change id and log line. The sitting counts them per gate. `selected_by` gives the selecting paths the step recorded when available.

## What the sitting uses

For each configured shared limit, the sitting takes the latest 20 shipped changes. `caps` gives the sample size, how many it could measure, how many reached the current value, and the median and highest use. A change contributes no measurement for that limit if its color overrides it, its token reading is incomplete or its line count is unavailable. With at least five measurements, the sitting proposes raising a cap if at least half the measured changes reached it. It proposes lowering one if the highest use was at most half the cap. The proposal rounds 125% of the highest use up to a whole unit, with a minimum of one and at least one above the current cap for an increase.

The sitting counts one run per gate and top folder of its `selected_by` paths. Root files count under `.`. For older runs it reads the touched paths from the step, then Git, then the brief's paths. Product failures use `failure_cause`. A touch gate can qualify for `proposals.narrow` for a folder after `adjust.silent_runs` runs (ten when absent), with no product failure or unresolved rejection there. Adjust takes these figures to the person.

## claims

Each row represents one gate the builder reported. `change`, `line` and `round` identify the build. `gate` is its blueprint id. `failures` counts failed runs of that gate in that round, including a final failure. The last run supplies `command`, `exit` and `tail`. A claim with `failures: 0` says the builder saw no failure. An unreadable or missing count is null, even if the final run passed. A build with no claims contributes no rows to this table.

## adjustments: one row per recorded Adjust step

`line` identifies the blueprint log entry. `change` names the originating change when there is one. For each `crack`, `expected_gate` identifies what should have caught it and `caught_by` identifies the gate, person or place that found it. A new entry with missing attribution shows `unknown` for that field. Each row gives the `proposal`, its optional `action` and the recorded `result` (for example, proposed or approved). For `relax` and `retire`, `expected_gate` names the gate under consideration. `catches` and `cost` give the evidence for the period examined. Older entries leave missing fields null. A proposal and its later approval can describe the same defect.

## asks: one row per question to the person

change, line, ts; kind (its `of`); what; answered (an event followed it); answered_by (the kind of that event); got_what_it_asked (an `answer`, the approval of its kind, or a waiver); minutes_until_answered; minutes_open, until now, for a question still open.

## findings: one row per finding of a review or a reading, and per item left for later

change, line; source (`review`, or `reading` in an older log); round; finding (its id); kind (`finding`, `reading` or `later`); what; where; went: for a review's finding, how a later `closed` ended it (`fixed`, `false`, `intended`, `minor`) or `open`; the id must exist in the previous review and can be closed only once in that report. The reviewer supplies `closed` in its report block or the orchestrator supplies the list with `--closed`. For a reading’s numbered addition, the destination from `--went` (`brief`, `person`, `log`, `dropped`, default `log`; a drop keeps the line that answers it in the log's `refuted_by`); for `LATER:`, `log` in a brief reading and `backlog` in a review.

An older log's reading step keeps unnumbered clarifications under `missing`. Only numbered additions and `LATER:` observations get finding rows.

## engine: one row per invocation of the tool, from the journals

change; ts; command; args (as journaled, free text as `<text>`); exit; ms; wrote_line (the log line the call wrote, if any); refused (a short code: `needs-approval`, `cap-spent`, `not-merged`, `out-of-order`, `not-leavable`, `no-report`, `no-verdict`, `not-started`, `timeout`, `unbacked-fix`, `unbacked-pass`, `unbacked-drop`, `no-part`, `unbacked-contest`, `contest-upheld`, `bad-blueprint`, `hash-mismatch`, `seal-mismatch`, `wrong-commit`...); and for `launch --run`: role, model, adapter, started, seconds_to_first_output, seconds, timed_out, tokens, and input_tokens, output_tokens, cache_read_tokens, cache_write_tokens for the launch.

A launch records tokens only when its environment reports them, read by an adapter chosen by the launched program (`--adapter` overrides it). A step's `tokens` is fresh input plus cache writes plus output; cache reads are kept apart in the journal, because a long session repeats them on every turn. The steps table also gives `tokens_read`, the round’s input including cache reads and writes. Codex already includes cached input in its input total. Claude reports fresh input, cache reads and cache writes separately. A Codex build or checks step keeps the thread id and cumulative readings. The first reading in a new thread counts in full. Later rounds subtract the previous reading for that role in the same thread. The steps and engine tables give the resulting round counts. An intervening step with no thread record or a counter that went backwards leaves the affected count null. Older steps can lack these measurements.

## Assistant usage

A hook supplies a UTC window and the numbers it measured with `gdd usage`. Metrics looks for each change with at least one journal call timestamped in that window, including both endpoints at the journal's one-second resolution. Each qualifying change gets an equal share. Selecting a single id for export leaves the denominator alone. A window with no matching activity adds nothing. Fields the hook omitted remain unknown until a reading supplies them.

The summary adds the assistant's shares for the changes you selected. It gives input, output and cache counters separately so provider-specific cache accounting stays visible. `assistant_tokens` sums input and output as supplied. Assistant usage spends no cap.

## Whole-environment cost and active attention

Pass `--observations <file>` to join a session export and a person's timed work to the same changes in any output format. For example:

```json
{
  "changes": {
    "one-change": {"environment_tokens": 120, "active_minutes": 2.5, "source": "session export and timer"}
  },
  "setup": {"environment_tokens": 200, "active_minutes": 12, "over_changes": 4, "source": "Prepare session"}
}
```

`environment_tokens` is the whole environment's total for that change, including the orchestrator and the roles. Keep one token definition across the comparison. `active_minutes` counts the person's time working on the change. Record a source for each reading or pair. Omit a missing reading. The corresponding column is null and the summary says unknown. The role-token and question-wait columns retain their own units and scope.

Setup uses the same units. Agree a positive whole denominator before comparing changes. Each listed change receives the setup cost divided by that denominator, even when only one id is selected for export. The example adds 50 tokens and 3 active minutes to the direct cost of each listed change. The change row keeps both shares, the denominator and the sources in separate columns. The optional input is read for this report. A project with no pre-GDD sample records the comparator as unavailable until it has a comparable change run outside GDD.

## The summary

`gdd metrics --all --summary` answers the following from the selected logs and journals.

- **What did each gate catch?** The summary counts failures and runs in `gates`, with failures broken down by `failure_cause`. A failure with no comparable heads goes under `unknown`. Another column sums the failed runs builders reported in their claims. Each claim counts once, even when the gates ran more than once. Missing claim counts and whole build steps without claims are shown separately. A failed run can be a repeat of the same defect. Adjust entries are grouped by the gate that should have caught each defect and who or what found it. The count includes every recorded proposal or approval in that group.
- **What did it cost?** For each gate, the summary gives total and median measured gate seconds, counts untimed runs and groups skips by reason. Skips contribute neither runs nor time. For each role it sums reported seconds and tokens independently and counts the steps missing each. A step the layer did itself (`by` `layer`) goes under `gdd`, spends no tokens and misses none. A partial sum covers only measured steps. If none were measured, the summary prints `unknown`. The five slowest timed gates, wall time by step and work minutes by color are also shown, and a line with the median and the most of the minutes after the gates first all passed.
- **How much did it ask?** Each kind of question has a count, its median and longest wait, and how many are still open. For each color, how many of the changes asked to approve their brief came back with a correction: where a color's approvals keep correcting nothing, Adjust may propose taking them out, and the person decides. For changes a reviewer reviewed, the first-try rate counts those whose first verdict was `pass`. A review the layer did itself, where the color says `reviewer: when-needed` and nothing was left for a reviewer to judge, is no reviewer's: it stays out of that rate, and the line `reviews the layer did itself, with no reviewer launched: N` says how many there were, when there were any. Gates have their own first-try rate.
- **What did an emergency leave?** The changes whose gates left a gate for afterwards, and those that shipped and still owe it.
- **Did what shipped stay?** For each color, how many of its shipped changes the main branch reverted later. Where it happens, a gate let something through. A count of zero says little: an undoing written by hand, or a fix with another change on top, leaves no line. When git can't be read it says so and counts nothing.
- **How much work did the layer do?** Each change has its count of journaled calls, including calls before its first log event. Project and setup calls contribute to the overall total. The summary also lists refusals, launches that never started or timed out, change outcomes, suspect times and verification results.

## What it can answer, and what it can't

- **Layer calls per change.** Read `changes.invocations` for the change id. It counts one journal entry for an explicit `next`, one for a launch that both runs and reports, and two for a manual `launch` followed by `report`. Printing the next command after a write adds zero. To see where the calls went, group that change's `engine` rows by `command`. Calls without a change id belong to the project journal. Waits in the calling tool can only be counted in its trace.
- **Cost and turns.** The role totals use the steps’ reports. The journal records calls, refusals and the model’s usage breakdown. The assistant’s hook supplies its own token and time readings. Use `--observations` to join a whole-environment total or the person's active time by change id.
- **No run stuck or voided by bookkeeping.** Roles that never started or timed out, and every refusal with its reason, are in `engine`; changes stopped and why in `changes`.
- **Every log passing verify.** `verify_errors` and `verify_warnings` per change; `gdd verify --all` gives the same with git as well.
- **Time and scenarios.** Minutes of work per change and per step, waits for the person apart, the minutes after the gates first all passed, and the scenarios of each brief.

Not measured: how long a change sat set aside (`minutes_parked`), a build round that left the product as it was without being only the merge of a corrected seal (a build step records no commit, the gates record a head only where they ran, and the metrics run without git), the time a role took when its step wasn't written as it closed (only `seconds_since_previous`, flagged by `suspect_time`), the seconds of a gate nothing timed, the lines of a change without git, and anything that happened outside the log, such as a role launched by hand and never reported.
