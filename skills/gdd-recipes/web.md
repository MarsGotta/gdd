# Gates for the web

Use the runners the project already knows. Before setting up a gate, check what the installed version can select, as `../gdd-prepare/references/research.md` describes.

A throwaway draft, before the blueprint, is a static page that opens in a browser, with made-up data and no server.

## What usually goes wrong

Candidates for the rules of the product in the constitution, for the person to correct in their own words. Take only those the product has.

- **Money.** Check that amounts agree across steps and use the required precision. Look for repeated effects, reversals larger than the original, quantities below zero, use beyond what is available and changes to a final record. Submitting the same shared expense twice must never double what anyone owes for it.
- **Accounts and personal data.** One account seeing another person's private records, a password stored so it can be read, a session still open after logging out, personal data in a log or an error. What one account can see, another can't.
- **Data loaded from another system.** A record loaded twice or lost halfway, a load that half fails and reports success, a format that changes without warning. A load lands whole, or not at all.
- **The interface.** A page that misstates the current state, a form that loses what was typed on an error, what works only with a mouse or at one width. What a page shows is what the data says.

## What to start with

Start with checks the first change can use. [Planning a gate](../gdd-prepare/references/gates.md)

1. Tests of the scenarios at the lowest level that can observe their result. See [Tests for software](software.md).
2. One browser test through the parts a person sees when the change touches them.

### Pick the affected tests

For source changes, use `vitest run --changed <since>` or `vitest related --run <touched>` with a `looks_at` for the gate's source files. A Playwright gate can take touched specs from `<touched>` and pass their paths to `playwright test`. Escape them as regular expressions in the runner, since that's how Playwright reads its file arguments. When a shared component changes, let the runner map it to the specs that exercise it. Give the gate `on: [touch, schedule]` and `run_whole: playwright test` to run the full suite at night. [Vitest CLI](https://vitest.dev/guide/cli.html) and [Playwright CLI](https://playwright.dev/docs/test-cli)

Use `eslint -- <touched>` for changed lintable files and skip paths that were deleted. A type checker can work on `<touched>` if it takes a file list with the project's configuration. Keep a project-wide check for shared types and config changes. [ESLint CLI](https://eslint.org/docs/latest/use/command-line-interface)

## First times that usually need a gate

Look for coverage of the first form that sends something, the first page behind a sign-in, the first page that takes a payment, and the first cookie, tracker or third-party script. When you find a gap, follow [Brief's gate route](../gdd-brief/references/new-risk.md).

## What to add when something slips through

- An accessibility gate on the pages a change touches, when a page shipped that someone couldn't use.
- Mutation testing on the unit tests of the files a change touches, when a test passed without its behavior.
- The browser tests on more engines, when something worked in one and not in another.
- A scan of the dependencies, when one with a known hole got in.

## Run the gates in CI

Use one judging job for the change. Add the probe matrix if you want early results from separate gates. Run the full scheduled checks on `main` and the checks of the live site after a successful deployment. Keep their project log and backlog together using the workflow artifacts in the recipe. Writing these workflows touches what judges the project, so have a person review them the day you write them. [CI workflows for the three triggers](software.md#run-the-gates-in-ci)

## The traps of setting it up

- **Each runner, its own files.** Unit tests and browser tests in separate folders, and each runner given a pattern that takes its folder and leaves out the other's.
- **Mutation runs the unit tests.** A mutation tool drives a unit runner and doesn't find browser tests, so the page a browser test checks comes out with every mutant alive: 0 % on a cart that worked. It mutates only the files of rules, numbers and messages, which have unit tests, and leaves out the page that wires them. A rule a scenario asks for that only a browser test checks is a test at the wrong level, as `software.md` says.
- **A port and a build folder for each copy.** Builders and reviewers work in copies side by side, so each takes its port and its build folder from an environment variable, never a fixed one. The constitution's `Use it` command takes them the same way.
- **Nothing reloads during a test.** A development server reloads when a file changes, and a test that runs while one is being written fails at random. Browser tests run against the built product, or a server with reloading off.
- **The test makes what it needs.** A temporary folder, a database, a server: its setup creates them, outside the repository, and removes them.
- **Options in the runner's own configuration,** not in the environment of the language, each checked against the version the constitution names before it is written down.
- **A test waits for what it watches,** a text on the screen or a response, never for a fixed time, and keeps its tool's default timeout: a test that needs more has a cause to find.
