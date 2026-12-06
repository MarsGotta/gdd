# Tests for software

Put each test where it can run quickly. When it fails, its output should point you to the rule that broke.

## Three levels

- **Unit.** A rule that one place of the code decides: a calculation, a validation, a state that changes. It runs in milliseconds, through the public function that decides it, with the real collaborators that live in the same process where that is feasible, and a double only for what lies outside it, such as the network, the clock or the disk.
- **Integration.** What only exists once two parts meet: something stored and read back, an endpoint and what it keeps, a component and the data it shows, the contract with another system. It takes seconds, with the project's real pieces and a local stand-in for what lies outside.
- **End to end.** The built product, used the way a person or another system uses it. It is the slowest and fails for the most reasons, so it checks that the parts are wired together, never each rule.

## Where each scenario's test goes

Put each scenario's test at the lowest level that can observe its outcome. Use a touch gate that runs those tests, or add it with the change.

1. When one place of the code decides the outcome, it is a unit test, even when the scenario is told from what a person sees: the rule is what it checks, and the screen only shows it.
2. When the outcome only exists once two parts meet, it is an integration test. So is a scenario that creates, uses up or ends something, or changes a value in another zone: its test reads the result where the scenario says.
3. When only the built product seems to show it, look for the part below that decides what it shows, and test that. If there is none, say so under `MISSING:`: a test of the whole product doesn't fit in a round.

## The end-to-end test of a change

When a change needs a browser gate, drive the built product through the parts it touched. It follows the scenario that crosses most of those parts, cites it as `gdd:<id>`, and checks the wiring with one value the part below gives, enough to reject a screen that shows a constant. The other checks for that rule stay in the tests below. A second one comes only when adjusting brings it, with what slipped through.

## The shape of the whole

Many tests at the bottom, fewer in the middle and a few at the top. Where the interface is built of components, a component rendered with its data holds most of what a screen shows, and the middle grows. The project's own mix wins when its team has one, and adjusting corrects it with what slipped through, never with a count of tests.

Keep end-to-end tests few. They take longer to run and a failure can come from several places. A unit test gives more direct evidence when a single function decides the outcome.

## First times that usually need a gate

Look for coverage when a change first stores data, migrates it, moves money, keeps personal data, adds sign-in or permissions, calls an outside service or runs on a schedule. [Brief's gate route](../gdd-brief/references/new-risk.md) says when a gap calls for a gate before ship.

## Planted faults when tests change

Mutation testing changes production code a little at a time and measures which faults the tests catch. Set `mutates: touched-tests` so the layer passes the changed test paths as separate arguments. The reviewer gets the output, including any mutants that survived. Give the same gate `on: [touch, schedule]` and a `run_whole` command to run the full suite at night.

```yaml
- id: mutation-changed-tests
  type: machine
  mutates: touched-tests
  looks_at: [':(glob)tests/**/*.test.js']
  on: [touch, schedule]
  command: sh tools/mutate-tests.sh <touched>
  run_whole: npx stryker run
```

With StrykerJS, have the wrapper take the test paths, leave out deleted files, and join the remaining paths into the comma-separated argument to `--testFiles`. For example, `npx stryker run --testFiles 'tests/cart.test.js,tests/coupons.test.js'` runs just those tests against mutants. If the list is empty, explain why and exit before starting Stryker. Keep production mutation targets in the project's `mutate` configuration. Use the configuration's `testFiles` array directly if you need to pass patterns containing commas. End the report with each survivor's file, line and mutation. [StrykerJS configuration](https://stryker-mutator.io/docs/stryker-js/configuration/#testfiles)

## What the project already runs by what a change touches

If the project already uses an affected-target runner, give its gate the relevant pathspecs in `looks_at` and let the runner follow dependencies from `<since>`. For example, `vitest run --changed <since>` finds tests affected since the change's start. `vitest related --run <touched>` starts from the source files the gate looks at. Set `run_whole: vitest run` so a whole pass can run the suite. [Vitest CLI](https://vitest.dev/guide/cli.html)

A lint gate can run `eslint -- <touched>` with a `looks_at` for the file types it handles. Give it a wrapper that skips deleted paths if the linter expects files on disk. Use `<touched>` for type checks too if your tool can take a list of files and keep the project's configuration. Run the project-wide type check when the result depends on the whole project. [ESLint CLI](https://eslint.org/docs/latest/use/command-line-interface)

## Run the gates in CI

Start with one job that judges the change. Give it the change head, main and seal refs, the change log, and the `gdd` binary. The excerpt assumes your workflow supplies those and `CHANGE_ID`.

```yaml
jobs:
  judge:
    runs-on: ubuntu-latest
    steps:
      # Checkout and setup
      - run: gdd gates "$CHANGE_ID"
```

If you want per-gate feedback, give each probe its own job in a matrix. Set up the same inputs in all jobs. The matrix runs probes in parallel and gives you their results as they finish. Gates that need files from another gate get them in the judging job, where the gates share a checkout. The final job judges the change and records the result, even if a probe failed. It runs the applicable gates again in order, and it alone runs the hidden examples. [GitHub Actions expressions](https://docs.github.com/en/actions/reference/workflows-and-actions/expressions#example-returning-a-json-object)

```yaml
jobs:
  list:
    runs-on: ubuntu-latest
    outputs:
      gates: ${{ steps.plan.outputs.gates }}
    steps:
      # Checkout and setup
      - id: plan
        run: |
          gates=$(gdd gates "$CHANGE_ID" --list)
          printf 'gates=%s\n' "$gates" >> "$GITHUB_OUTPUT"
  probe:
    runs-on: ubuntu-latest
    needs: list
    if: needs.list.outputs.gates != '[]'
    strategy:
      fail-fast: false
      matrix:
        gate: ${{ fromJSON(needs.list.outputs.gates) }}
    steps:
      # Checkout and setup
      - env:
          GATE_ID: ${{ matrix.gate.id }}
        run: gdd gates "$CHANGE_ID" --only "$GATE_ID"
  judge:
    runs-on: ubuntu-latest
    needs: [list, probe]
    if: ${{ !cancelled() && needs.list.result == 'success' }}
    steps:
      # Checkout and setup
      - run: gdd gates "$CHANGE_ID"
```

Use a separate workflow for a nightly run on `main`. It runs gates with `schedule` in `on` and uses their `run_whole` command when set. [Scheduled workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule)

```yaml
on:
  schedule:
    - cron: '17 3 * * *'
jobs:
  scheduled-gates:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          ref: main
          fetch-depth: 0
      # Install gdd
      - run: gdd gates --schedule
      - uses: actions/upload-artifact@v4
        if: ${{ !cancelled() }}
        with:
          name: scheduled-gates-${{ github.run_attempt }}
          path: |
            gdd/backlog.md
            gdd/log/blueprint.jsonl
            gdd/log/blueprint.engine.jsonl
```

When your deployment reports success to GitHub, run the `after-ship` gates. This example checks that the deployed commit is still the head of `main` before running them. [Deployment status events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#deployment_status)

```yaml
on: deployment_status
jobs:
  deployed-gates:
    if: github.event.deployment_status.state == 'success'
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          ref: main
          fetch-depth: 0
      # Install gdd
      - env:
          DEPLOYED_SHA: ${{ github.event.deployment.sha }}
        run: |
          test "$(git rev-parse HEAD)" = "$DEPLOYED_SHA"
          gdd gates --after-ship
      - uses: actions/upload-artifact@v4
        if: ${{ !cancelled() }}
        with:
          name: deployed-gates-${{ github.run_attempt }}
          path: |
            gdd/backlog.md
            gdd/log/blueprint.jsonl
            gdd/log/blueprint.engine.jsonl
```

Download the named artifact from the workflow run, including failed runs. It holds the backlog, plan log and journal together. Bring the new items and their records back through the project’s bookkeeping workflow. Keep one item per failing gate and commit, and keep each journal receipt paired with its log entry. The failure item gives the commit and trigger, and names the shipped changes when the layer can identify them after deployment. Use that record to decide whether to brief a fix or adjust a gate. Have a person review these workflow files the day you write them.

## Failures the change inherited

A gate that distinguishes a failure the change brought from one it inherited usually runs the whole suite twice, on the base and on the change, and doubles the time on each run: in one project, two passes of fifteen minutes on every round. Run the change first. Run the base only when something fails outside the debt already written down, and only the test files that failed. A green round then costs one pass, and there is nothing cached to trust. A cache of the base's results is acceptable only where the blueprint's `guarantee` is `rule`, keyed by the full base commit and a hash of the runner's files, and never in a folder the builder can write: above `rule` it would sit within the builder's reach.

## A run with no tests is no pass

Some runners exit 0 when they found no test to run, and the gate would take that for a pass. Give the `tests` gate a `fails_on` with what its runner prints then, such as `Ran 0 tests` for Python's unittest, and see it fail once with the tests moved away.

## Signs a test sits at the wrong level

- An end-to-end test that checks a number, a message or a rule: that part is a unit test, and the end-to-end one keeps only the wiring.
- A unit test that replaces everything around the code with doubles and checks only that they were called: it proves the doubles. It goes up a level, with the real pieces.
- The affected tests regularly run past the expected time. Look first for tests above the level they need.
- A test that drives a browser fails now and then: find what it waits for before anything else.
