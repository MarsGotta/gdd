# Evidence for changing a gate or cap

Start with `gdd sitting`. Choose a period and open the runs that would change the decision. A recurring failure can be the same defect seen more than once. For a gate proposal, confirm what it caught and try a known bad example again.

For any reduction, show the measured cost, what the gate caught, what would still judge the behavior, what could get through and what remains unknown.

- **Narrow the paths.** Read `proposals.narrow` and the gate's folder counts. A folder qualifies when it reached `adjust.silent_runs` (ten when absent) with no product failure or unexplained rejection. Check the paths that selected the gate, including any from the dependency map. Propose the exact `looks_at` change and try a relevant bad example where coverage needs to remain.
- **Retire a silent gate.** Use `proposals.silent_gates` to find gates worth examining. Use the bad example to verify what still catches it. A count of quiet runs starts the inquiry.
- **Investigate a slow gate.** Give the flagged run's time, the gate's recent median and the number of earlier timed runs. The layer flags more than five seconds and more than twice that median, after at least three earlier runs and using up to ten. Look for what changed before proposing a correction. Give the cause when you can establish it, the time the change could save and the coverage it keeps.
- **Change a shared cap.** Give the plan's current value and `proposals.caps` value with `caps`: how many of the latest twenty ships could be measured, how often they reached it, and the median and highest use. Check the step times of stopped changes when they explain where the time went. The sitting suggests an increase from five measurements when at least half reached the cap, and a decrease when the highest use was at most half the cap. The default proposal allows about a quarter above the observed peak. Show what the proposed value would have allowed in the observed work.

In `gdd step blueprint adjust`, use `--action relax` for narrower coverage or `--action retire` for retirement, with the gate's id in `--expected-gate`. Put the period, counts and actual catches in `--catches`, and the measured seconds, tokens or wait in `--cost`. Note gaps in those measurements. For an approval gate, look at what the person corrected and what other review would still apply.

The person decides. Update the gate's configuration and documentation together when they approve the change. Keep the scenario when the behavior it describes still has to hold.
