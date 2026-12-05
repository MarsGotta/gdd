# Evidence for relaxing or retiring a gate

Start with `gdd sitting`. Choose a period and open the runs that would change the decision. A recurring failure can be the same defect seen more than once. Confirm what the gate actually caught and retest a known bad example.

Give the person a proposal with the measured cost, the evidence of what it caught and what would still judge the behavior. Include what could get through and what is unknown. A period of quiet runs does not by itself establish that a gate is redundant.

In `gdd step blueprint adjust`, use `--action relax` or `--action retire` with the gate's id in `--expected-gate`. Put the period, counts and actual catches in `--catches`, and the measured seconds, tokens or wait in `--cost`. Note gaps in those measurements. For an approval gate, look at what the person corrected and what other review would still apply.

The person decides. Update the gate's configuration and documentation together when they approve the change. Keep the scenario when the behavior it describes still has to hold.
