# Tests for software

Put each test where it can run quickly. When it fails, its output should point you to the rule that broke.

## The machine rungs

- **Form (`form`), static analysis.** A linter, a type checker where the language has one and a boundary checker read the source without starting the product. For a TypeScript project, examples are `npx eslint --config eslint.config.js src` and `npx tsc --project tsconfig.json --noEmit`. [ESLint CLI](https://eslint.org/docs/latest/use/command-line-interface), [TypeScript CLI](https://www.typescriptlang.org/docs/handbook/compiler-options.html)
- **Piece (`piece`), unit.** Exercise the public function or interface that decides a calculation, validation or state change. Use real collaborators inside the process. Use doubles only for what lies outside it, such as the network, clock or disk. A runner such as Vitest or pytest can run these in their own suite. [Vitest projects](https://vitest.dev/guide/projects), [pytest configuration](https://docs.pytest.org/en/stable/reference/customize.html)
- **Together (`together`), integration.** Run the project's pieces when the result only exists once they meet. Store and read back a value, exercise an endpoint with its store or render a component with the data it shows. Use a local stand-in for an outside system where you need one. Run these with a separate selection or configuration in the project's runner.
- **Whole (`whole`), end to end.** Start the built product and use it the way a person or another system would. For a web product, Playwright can start its server and drive the browser. The start check is the first whole-product check. Later journeys check wiring where the lower rungs cannot see it. [Playwright web server](https://playwright.dev/docs/test-webserver)

## The floor

Seal a form gate for lint, types where available and boundaries, and a separate whole gate for start. Set `why: floor` on both and run them on what the first new change ships. The start gate uses the normal entry and asserts one recognizable value fetched or read through the real data path. It can use a controlled record in a real local store. An empty shell, a listening port or a constant that happens to match does not establish that the product started and showed real data.

The lint check also limits the size and complexity of each function, so a whole flow piled into one function fails at the first rung. Start at a cyclomatic complexity of 10, the limit NIST's structured testing method recommends, and about 50 lines of code per function, and let the team move them. Write both values in the gate's config rather than leaving them to the tool's defaults. In ESLint they are the core rules `complexity` and `max-lines-per-function` with `skipBlankLines` and `skipComments`. In Python, select Ruff's `C901` with `lint.mccabe.max-complexity`, and for length `PLR0915` with `lint.pylint.max-statements`, which counts statements rather than lines. In an existing project, have the lint launcher print one `gdd-failure:` line per breach, naming its rule, file and function, and give the gate `failure_ids: gdd-failure` and `debt: compare`. The inherited breaches stay as debt and a new one still fails. [NIST SP 500-235, section 2.5](https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication500-235.pdf), [ESLint complexity](https://eslint.org/docs/latest/rules/complexity), [ESLint max-lines-per-function](https://eslint.org/docs/latest/rules/max-lines-per-function), [Ruff C901](https://docs.astral.sh/ruff/rules/complex-structure/), [Ruff PLR0915](https://docs.astral.sh/ruff/rules/too-many-statements/), [Known debt](../CONTRACT.md#known-debt)

For separate gate setup on a legacy `gdd/1` plan with no code yet, start with the seal and a secret scan.

Write down the public entry of each piece. Check that callers outside the piece use that entry and that forbidden directions fail, including an import into a private file. For inherited violations, use the project's no-worsening comparison and keep the existing failures visible as debt. Give each breach a stable failure ID based on its rule and dependency. An architecture test that reports every breach under one ID can hide a new violation inside a known failure. [Known debt](../CONTRACT.md#known-debt)

| Language | Boundary check |
|---|---|
| JavaScript or TypeScript | **dependency-cruiser** uses path-based rules. Forbid imports into internal paths from other pieces and configure the resolver the project uses. Run `npx dependency-cruiser --config .dependency-cruiser.cjs src` with the project's config. **eslint-plugin-boundaries** is an alternative inside the lint gate. Classify pieces and their entry files, and set dependency policies that allow the public entries. Check that files outside a classification cannot slip through. [dependency-cruiser CLI](https://github.com/sverweij/dependency-cruiser/blob/main/doc/cli.md), [rule reference](https://github.com/sverweij/dependency-cruiser/blob/main/doc/rules-reference.md), [ESLint boundary policies](https://github.com/javierbrea/eslint-plugin-boundaries/blob/master/packages/website/docs/rules/dependencies.md) |
| Python | **Import Linter** can protect implementation modules and name the packages or entry modules allowed to import them. Pass the tracked config to `lint-imports .importlinter` on a release that supports positional configs. [Protected contracts](https://import-linter.readthedocs.io/en/stable/contract_types/protected/), [Import Linter release notes](https://import-linter.readthedocs.io/en/stable/release_notes/) |
| Java | **ArchUnit** inspects class files. Define the allowed layer or module dependencies and the packages that make up their public API. Run the architecture test by itself with the project's test runner and name the rule source and runner configuration in the gate or its tracked launcher. This is a form check because it inspects structure without starting the application. [ArchUnit user guide](https://www.archunit.org/userguide/html/000_Index.html) |

## Where each scenario's test goes

Put each scenario's test at the lowest rung that can observe its outcome. Use a touch gate that runs those tests, or add it with the change.

1. When one place of the code decides the outcome, it is a unit test, even when the scenario is told from what a person sees: the rule is what it checks, and the screen only shows it.
2. When the outcome only exists once two parts meet, it is an integration test. So is a scenario that creates, uses up or ends something, or changes a value in another zone: its test reads the result where the scenario says.
3. When only the built product seems to show it, look for the part below that decides what it shows, and test that. If only the whole product can see the outcome, add a narrowly scoped whole check when the scenario needs it. Report `MISSING:` if the check cannot run in the current setup, with what would let it run.

## The end-to-end test of a change

When a change needs a browser gate, drive the built product through the parts it touched. Follow the scenario that crosses most of those parts, cite it as `gdd:<id>`, and check the wiring with one value the part below gives, enough to reject a screen that shows a constant. Keep the other checks for that rule in the tests below. Add another journey when its own scenario needs it, when Adjust follows something that slipped through, or when irreversible work or a norm calls for it.

## The shape of the whole

Many tests at the bottom, fewer in the middle and a few at the top. Where the interface is built of components, a component rendered with its data holds most of what a screen shows, and the middle grows. The project's own mix wins when its team has one, and adjusting corrects it with what slipped through, never with a count of tests.

Keep end-to-end tests few. They take longer to run and a failure can come from several places. A unit test gives more direct evidence when a single function decides the outcome.

## First times that usually need a gate

Look for coverage when a change first stores data, migrates it, moves money, keeps personal data, adds sign-in or permissions, calls an outside service or runs on a schedule. Use [Brief's gate route](../gdd-brief/references/new-risk.md) to decide which gap calls for a gate before ship.

## What to try in a full review

- Where inputs or paths matter, try equivalent Unicode forms, case variants, trailing slashes, `.` and `..`, symlinks, special files and Git-ignored files. [Unicode normalization forms](https://www.unicode.org/reports/tr15/), [gitignore](https://git-scm.com/docs/gitignore)
- Check environment variables and feature flags that can change behavior or what the gates judge, even when the changed paths miss that risk.

## Where to see whether a goal helped

Find the signal where the person already sees the work getting done. A faster task can show up in the duration of completed jobs. Fewer manual corrections can show up in the operations queue. Give each story its own signal and the exact screen, report or sample to open after release. For a prototype, give another agent one goal and its scenarios. Have them try the decision that is still in doubt with a small runnable example, such as a command taking stand-in records and showing the result. Follow the [prototype rules](README.md#what-goes-in-an-areas-recipe).

## Research the project's tools

Before proposing the stack or writing a gate, look up the test runner, linter, type checker, boundary checker and scanners the project needs. For each, record the installed or proposed version, whether it is maintained, its license, and what it can select and report at that version. Use the maintainer's release notes or registry and the matching command reference. Check the CI and existing config when the project already runs it. Keep the dated evidence in `gdd/sources/` and cite it in the recipe. A dependency scanner such as OSV-Scanner or a secret scanner such as Gitleaks is a candidate when the project has the corresponding risk. Research applicable rules and common failures before proposing protection. [OSV-Scanner usage](https://google.github.io/osv-scanner/usage/), [Gitleaks documentation](https://github.com/gitleaks/gitleaks)

Where the project pins its toolchain (`.nvmrc`, `.tool-versions`, `packageManager`, `rust-toolchain.toml`) and the machine's PATH holds another, put the pinned one first on the gates' PATH with the plan's `env`, or the gates judge the change with the wrong tools.

Fill the [constitution's table](../CONTRACT.md#the-constitution) with the project's pinned tools, full dependency install and build commands, runner commands and the command that puts the product in use from a fresh copy. Take the local forms from the project's scripts and the CI forms from its workflows when they exist. In a new project, name the scripts the first change will add, as [the product's own commands](#the-products-own-commands) describes. Use the product's actual data and workflows to decide what needs protection. Candidates include a migration that changes persisted data, deploy configuration, credentials and the files that judge the work.

## The product's own commands

The gates call their tools with the config their commands name, and the seal protects it, so no change can loosen what judges it. In an existing project that config is often the product's own. In a new one the checks role installs the judges apart from the product, under `gdd/checks/`, and the root stays the product's. The product still needs its own commands for whoever works on it without the layer: an editor, a CI job, a person who clones it. Every command in the constitution's table runs from a fresh copy. When one doesn't exist yet, the builder adds it with the change, as product code: for a TypeScript project, a `tsconfig.json` at the root and `lint`, `typecheck` and `test` scripts in the manifest. `test` runs every test the product has, the sealed ones included. The product's config can extend the gate's and add to it. The gate's config never extends the product's, because then editing a product file would change what judges the work. Some tools look for the nearest `tsconfig.json` on their own, as Playwright and typescript-eslint do. Name the gate's in their config, with Playwright's `tsconfig` or typescript-eslint's `parserOptions.project`. The gates call their tools directly, as the next section says. [Playwright tsconfig](https://playwright.dev/docs/api/class-testconfig#test-config-tsconfig), [typescript-eslint project](https://typescript-eslint.io/packages/parser#project)

## Call the runner with its config

Write the tool and the config it uses in the gate, for example `npx vitest run --config vitest.config.ts`. Install the project's pinned runner first. `npm test` resolves a script in the dependency manifest, and edits to that script can change the judgment without changing the gate command. The direct command lets the seal protect the named config at the change's start. Keep ordinary manifest and lockfile edits provisional unless another protection rule applies. The reviewer reads each dependency change, including the resolved versions and any change to how the gate runs. [Vitest CLI](https://vitest.dev/guide/cli.html), [npx documentation](https://docs.npmjs.com/commands/npx/), [npm test documentation](https://docs.npmjs.com/cli/commands/npm-test/), [The seal](../CONTRACT.md#the-seal)

## Planted faults when tests change

Mutation testing changes production code a little at a time and measures which faults the tests catch. Bring it in when adjusting the pyramid. Set `mutates: touched-tests` so the layer passes the changed test paths as separate arguments. The reviewer gets the output, including any mutants that survived. Give the same gate `on: [touch, schedule]` and a `run_whole` command to run the full suite at night. In the example, `mutation-gap` is an existing backlog item recording what slipped through.

```yaml
- id: mutation-changed-tests
  type: machine
  scope: piece
  why: escaped:mutation-gap
  mutates: touched-tests
  looks_at: [':(glob)tests/**/*.test.js']
  on: [touch, schedule]
  command: sh tools/mutate-tests.sh stryker.config.json <touched>
  run_whole: npx stryker run stryker.config.json
```

With StrykerJS, have the script take the config as its first argument. Leave out deleted test paths and pass the rest as the comma-separated value to `--testFiles`, as in `npx stryker run stryker.config.json --testFiles 'tests/total.test.js,tests/quantity.test.js'`. If the list is empty, explain why and exit before starting Stryker. Keep production mutation targets in the project's `mutate` configuration. Use the configuration's `testFiles` array directly if you need patterns containing commas. End the report with each survivor's file, line and mutation. [StrykerJS config file](https://stryker-mutator.io/docs/stryker-js/config-file/), [StrykerJS options](https://stryker-mutator.io/docs/stryker-js/configuration/#testfiles)

## What the project already runs by what a change touches

The plan's [`affected` command](README.md#map-what-a-change-affects) runs before the layer chooses gates. A runner's own selection works inside a gate after it has been chosen. Give the gate `looks_at` pathspecs that match the paths the map actually returns, including test paths if it returns tests. Try a change to a shared piece, an ordinary leaf and a deleted path. Have an incomplete map fail so the layer runs the full set of touch gates.

| Provider | Find the affected work |
|---|---|
| Vitest | Use `npx vitest list --config vitest.config.ts --filesOnly --changed <since>` to list affected specs for the map. Adapt its output to tracked paths. A gate can run `npx vitest run --config vitest.config.ts --changed <since>` or `npx vitest related --run --config vitest.config.ts <touched>` with source paths. `related` follows imports it can resolve statically. Keep `npx vitest run --config vitest.config.ts` in `run_whole`. [Vitest CLI](https://vitest.dev/guide/cli.html) |
| Nx | Use `npx nx show projects --affected --base <since> --head HEAD` for project names. Resolve each root with `npx nx show project <name> --json`, then print tracked files from the affected roots that the gates watch. `npx nx affected -t test --base <since> --head HEAD` runs the affected test targets if you need to inspect what the workspace already runs. [Nx command reference](https://nx.dev/docs/reference/nx-commands), [Nx affected guide](https://nx.dev/docs/features/ci-features/affected) |
| Turborepo | Use `TURBO_SCM_BASE=<since> TURBO_SCM_HEAD=HEAD npx turbo ls --affected --output=json`. Turn the reported package directories into tracked files the gates watch. Check the installed version's support for the JSON output, which the CLI documents as experimental, and keep enough Git history to resolve the comparison. [Turborepo ls reference](https://turborepo.dev/docs/reference/ls), [Turborepo run reference](https://turborepo.dev/docs/reference/run#--affected) |

Use the [Git tracked-file list](https://git-scm.com/docs/git-ls-files) to expand project roots to files. For a map that only sees one test runner, keep other touch gates covered by their own paths or include their dependencies in the map.

If the person chooses an index, build it in the judgment copy in `affected` or in the plan's `install`. That copy starts without the developer's local index. Run `codegraph init` for fresh code indexes before querying affected tests. For document dependencies, use `graphify extract .` with the approved semantic backend and read the resulting `graphify-out/graph.json`. Have the map fail if it lacks an index for the files being judged or cannot cover the change. The layer then runs every touch gate. [CodeGraph indexing](https://colbymchenry.github.io/codegraph/guides/indexing/), [CodeGraph affected tests](https://colbymchenry.github.io/codegraph/guides/affected-tests/), [Graphify CLI](https://docs.graphify.com/open-source/configuration/cli#graphify-extract)

A lint gate can run `npx eslint --config eslint.config.js -- <touched>` with a `looks_at` for the file types it handles. If the runner expects files on disk, have the tracked launcher skip deleted paths and pass along the named config. Use `<touched>` for type checks only when the tool keeps the project's configuration with a file list. TypeScript ignores its project configuration when given input files. Run it at project scope. [ESLint CLI](https://eslint.org/docs/latest/use/command-line-interface), [TypeScript CLI](https://www.typescriptlang.org/docs/handbook/compiler-options.html)

## Run the gates in CI

Start with one job that judges the change. Give it the change head, main and seal refs, the change log, and the `gdd` binary. Use Prepare's [CI template](../gdd-prepare/assets/ci.yml) for the pinned layer download, checksum, verification and scheduled run. The excerpts assume your workflow supplies those inputs and `CHANGE_ID`. [GitHub Actions workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax)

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

Use the schedule in Prepare's CI template or a separate workflow for a nightly run on `main`. It runs gates with `schedule` in `on` and uses their `run_whole` command when set. [Scheduled workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#schedule), [Checkout action](https://github.com/actions/checkout), [Workflow artifacts](https://docs.github.com/en/actions/tutorials/store-and-share-data)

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

When your deployment reports success to GitHub, run the `after-ship` gates. This example checks that the deployed commit is still the head of `main` before running them. [Deployment status events](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#deployment_status), [Git revision lookup](https://git-scm.com/docs/git-rev-parse)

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

Download the named artifact from the workflow run, including failed runs. It holds the backlog, plan log and journal together. Bring the new items and their records back through the project’s bookkeeping workflow. Keep one item per failing gate and commit, and keep each journal receipt paired with its log entry. The failure item gives the commit and trigger, and names the shipped changes when the layer can identify them after deployment. Use that record to decide whether to brief a fix or adjust a gate. Have a person review these workflow files the day you write them. [Workflow artifacts](https://docs.github.com/en/actions/tutorials/store-and-share-data)

## Failures the change inherited

Use `debt: compare` where a gate must distinguish inherited failures from new ones, including at the boundary check. The layer judges the change first. To reproduce an unrecorded failure on the base, it reruns the filled gate command and its prerequisites. Keep its file selection narrow. When the project runs its own comparison, rerun only the failed test files on the base. Only use a cache of base results at `rule` and keep it outside the builder's writable paths. Use the full base commit and a hash of the runner's files to identify each cached result. [Known debt](../CONTRACT.md#known-debt)

### Write a JUnit report

Set `junit: <path>` to the fresh UTF-8 JUnit XML file relative to the judgment copy. Use the same gate id when measuring it in inventory. The layer compares stable `classname::name` failure and error IDs and uses the same reading at the base (decision 313). A missing, stale or unreadable report fails the gate. Keep console diagnostics visible and preserve the runner's exit status. A report cannot excuse an unexplained nonzero exit or override `fails_on` (decision 317). [Known debt](../CONTRACT.md#known-debt)

The layer also reads failure IDs from the console output of Cargo, pytest and Python's unittest. For unittest, inventory can assign a failure to a piece when its module matches a unique tracked Python file. [Layer inventory](../../engine/README.md#start-with-what-the-project-already-runs), [Cargo test](https://doc.rust-lang.org/cargo/commands/cargo-test.html), [pytest](https://docs.pytest.org/en/stable/how-to/usage.html), [Python unittest](https://docs.python.org/3/library/unittest.html)

| Runner | Report command or configuration |
|---|---|
| Vitest | `npx vitest run --config vitest.config.ts --reporter=default --reporter=junit --outputFile.junit=vitest-junit.xml`. Set `junit: vitest-junit.xml`. [Vitest CLI](https://vitest.dev/guide/cli.html), [Vitest reporters](https://vitest.dev/guide/reporters) |
| Playwright Test | `PLAYWRIGHT_JUNIT_OUTPUT_FILE=playwright-junit.xml npx playwright test --config playwright.config.ts --reporter=line,junit`. Set `junit: playwright-junit.xml`. [Playwright CLI](https://playwright.dev/docs/test-cli), [Playwright reporters](https://playwright.dev/docs/test-reporters#junit-reporter) |
| Jest | Install the project's `jest-junit` reporter. Run `JEST_JUNIT_OUTPUT_FILE=jest-junit.xml npx jest --config jest.config.cjs --reporters=default --reporters=jest-junit` and set `junit: jest-junit.xml`. [Jest CLI](https://jestjs.io/docs/cli), [jest-junit](https://github.com/jest-community/jest-junit#configuration) |
| pytest | `pytest -c pytest.ini --junitxml=pytest-junit.xml`. Set `junit: pytest-junit.xml`. [pytest configuration](https://docs.pytest.org/en/stable/reference/customize.html), [pytest JUnit XML](https://docs.pytest.org/en/stable/how-to/output.html#creating-junitxml-format-files) |
| cargo-nextest | Run `cargo nextest run --config-file .config/nextest.toml --profile ci` with `[profile.ci.junit]` and `path = "junit.xml"` in the file. With the default target directory, set `junit: target/nextest/ci/junit.xml`. [Nextest configuration](https://nexte.st/docs/configuration/), [Nextest JUnit support](https://nexte.st/docs/machine-readable/junit/) |
| Maven Surefire or Gradle Test | These write one XML report per test class. A gate that runs several classes needs a tracked step to combine the fresh reports into one JUnit file and preserve the runner's exit. Point `junit` at that file. [Surefire XML reports](https://maven.apache.org/surefire/maven-surefire-plugin/), [Gradle test reporting](https://docs.gradle.org/current/userguide/java_testing.html) |

## A run with no tests is no pass

Try the gate with no matching tests. When the installed runner exits zero in that situation, give its gate a `fails_on` with the exact message it prints, such as `Ran 0 tests` on older Python unittest versions. Current unittest documents a nonzero exit when no tests run or skip. [Python unittest](https://docs.python.org/3/library/unittest.html#unittest.main)

## Signs a test sits on the wrong rung

- An end-to-end test that checks a number, a message or a rule: that part is a unit test, and the end-to-end one keeps only the wiring.
- A unit test that replaces everything around the code with doubles and checks only that they were called proves the doubles. Run it one rung up with the real pieces.
- The affected tests regularly run past the expected time. Look first for tests above the rung they need.
- A test that drives a browser fails now and then: find what it waits for before anything else.
