# Gates for the web

Start with [the software recipe](software.md) for the floor and runner research. Look up what the project's installed tools can select before writing the gate.

## Prototype a visual front end

For a visual front end, use Kimen as the prototype default and propose it for the product during Prepare's tools step. Its `ki-*` Web Components work with HTML and across frameworks, and the token stylesheets let the prototype share the look of the proposed product. The component contracts give agents the props, slots and events they can use. Say, "If you prefer another library, say which." Follow the team's choice. A TUI or a non-visual interface uses its own area's prototype. [Kimen getting started](https://kimen.dev/docs/getting-started/), [Kimen's component contracts](https://kimen.dev/docs/resources/working-with-ai/)

After the person agrees to a goal, let another agent prototype its important screens and states in a temporary page with made-up data. Open the documentation for the release you plan to use. Kimen's site can describe work ahead of the published packages, so check the package versions and keep them aligned. Use either route to show the goal.

- **A page in the browser.** Install `@kimen/elements` and `@kimen/tokens` in the prototype. Load the theme and `@kimen/tokens/css/base` on each page. Register the elements the page uses. Put documented components such as `ki-button` in the HTML and wire their events to local state so the person can try the scenario. The prototype can run as a static page with no backend. [Kimen setup and theme imports](https://kimen.dev/docs/getting-started/), [Button contract](https://kimen.dev/docs/components/button/)
- **Generative UI.** The `@kimen/mcp-server` package runs the `kimen-mcp` stdio server on Node.js 22 or later. Use `kimen_list_components` and `kimen_describe_component` to choose components and read their contracts. Write a JSON UI spec with catalog tags, typed props, slots and declared actions. Send it to `kimen_validate_spec`, fix what the diagnostics point to and use `kimen_render_spec` to preview it in an MCP Apps host. A host without MCP Apps gets a text outline. For a visual preview there, give the spec to `renderUiSpec` from `@kimen/catalog` in a browser page set up as above. Handle demo actions locally. [Kimen MCP server README](https://raw.githubusercontent.com/kimen-dev/kimen/main/packages/mcp-server/README.md), [UI spec and guarded renderer](https://kimen.dev/docs/guides/ui-spec/), [MCP Apps adapter](https://kimen.dev/docs/guides/mcp-apps/)

Watch how the person reacts to the scenarios. If they approve the appearance, save an image in `gdd/context/` as a [design to follow](design.md). Keep the reaction and discard the prototype code. The optional draft stays outside the product's gates, seals and log.

## What usually goes wrong

Candidates for the rules of the product in the constitution, for the person to correct in their own words. Take only those the product has.

- **Money.** Check that amounts agree across steps and use the required precision. Look for repeated effects, reversals larger than the original, quantities below zero, use beyond what is available and changes to a final record. Submitting the same shared expense twice must never double what anyone owes for it.
- **Accounts and personal data.** One account seeing another person's private records, a password stored so it can be read, a session still open after logging out, personal data in a log or an error. What one account can see, another can't.
- **Data loaded from another system.** A record loaded twice or lost halfway, a load that half fails and reports success, a format that changes without warning. A load lands whole, or not at all.
- **The interface.** A page that misstates the current state, a form that loses what was typed on an error, what works only with a mouse or at one width. What a page shows is what the data says.

## What to start with

Pin Node and the package manager the gates use in the plan's `env`, as [the software recipe](software.md) says, when the machine's PATH holds others.

Build the first change with the form gate (lint with its size and complexity limits, types where available and boundaries) and a separate whole start gate. Start the page and check a value it reads through the product's real data path. The first change also gives the product [its own commands](software.md#the-products-own-commands), so `npm test` and the editor work without the layer. At `piece`, exercise a component or a rule in isolation. At `together`, render with the real pieces that pass data and state between them. Use a browser journey through the touched parts when the outcome needs the `whole` rung. [Tests for software](software.md), [Playwright web server](https://playwright.dev/docs/test-webserver)

## Accessibility at each rung

- **Form, from the first change.** Enable accessibility lint rules for the project's markup. In JSX, `eslint-plugin-jsx-a11y` can flag missing image alternatives and label associations. Configure the linter to recognize any custom components it needs to check. [JSX accessibility lint rules](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y#supported-rules)
- **Piece.** Render a control on its own and check the accessible name, role and state where its behavior calls for them. [Playwright locators](https://playwright.dev/docs/locators)
- **Together.** Exercise interactions between pieces, such as a form and the error message it shows after a failed submission. Check what happens to focus and whether the error is associated with its field. [W3C accessibility principles](https://www.w3.org/WAI/fundamentals/accessibility-principles/)
- **Whole, before publishing.** Audit the rendered pages and the states people will use. For example, `@axe-core/playwright` can run an automated scan after a form error or after a dialog opens. Record the pages, states and findings. Keep a check at this rung when it needs the assembled page. [Playwright accessibility testing](https://playwright.dev/docs/accessibility-testing)
- **Reviewer.** Try the changed workflow with a keyboard and a screen reader. Look for an unreachable control, a focus trap and changes in state that are hard to hear. Record the browser, assistive technology and what happened. When the reviewer's environment lacks either, ask for that walkthrough from someone who can make it. [W3C Easy Checks](https://www.w3.org/WAI/test-evaluate/preliminary/), [W3C evaluation tools](https://www.w3.org/WAI/test-evaluate/tools/selecting/)

Research which norms apply to the service and where it is offered. The European Accessibility Act (Directive (EU) 2019/882) covers specified products and services, including e-commerce services in scope. In Spain, look at Title I of Ley 11/2023, Article 2 and Annex I. Check the scope, exemptions and transition rules against the project. Save the source in `gdd/sources/` and put the applicable product rule and its source in the constitution. If the norm calls for a gate, cite the saved file in its `why: norm:<file>`. This is not legal advice. [European Accessibility Act](https://eur-lex.europa.eu/eli/dir/2019/882/oj), [Ley 11/2023, consolidated text](https://www.boe.es/buscar/act.php?id=BOE-A-2023-11022)

### Pick the affected tests

For source changes, use the [software map](software.md#what-the-project-already-runs-by-what-a-change-touches). Include the dependent browser specs in the output when a shared component or a route changes. A Playwright launcher can take the selected specs from `<touched>`, escape their paths as regular expressions and pass them to `npx playwright test --config playwright.config.ts`. Name the launcher and the config in the gate. Give it `on: [touch, schedule]` and `run_whole: npx playwright test --config playwright.config.ts` for the full suite at night. [Playwright CLI](https://playwright.dev/docs/test-cli)

Use the [software recipe's lint and type commands](software.md#what-the-project-already-runs-by-what-a-change-touches) with the web project's configuration.

## First times that usually need a gate

Look for coverage of the first form that sends something, the first page behind a sign-in, the first page that takes a payment, and the first cookie, tracker or third-party script. When you find a gap, follow [Brief's gate route](../gdd-brief/references/new-risk.md).

When you write the scenarios, a second browser tab alone is no reason to add a scenario. Show which rule, money or data acting from both tabs puts at risk.

## Visual evidence for review

For a visible change, capture desktop and mobile screenshots at `<start>` and on the change, or record a short video of the changed flow. [Playwright screenshots](https://playwright.dev/docs/screenshots), [Playwright video](https://playwright.dev/docs/videos)

## Where to see whether a goal helped

Use the place the team can see the outcome in use. For a form, that might be the completion and error rates in an existing report or the retries observed in a usability session. For an account page, it might be fewer support tickets asking where to find a record. Give the person the exact place to look and the change they would recognize as help.

## What to add when something slips through

- A check for the specific accessibility failure that slipped through, on the lowest rung that can see it.
- Mutation testing on the unit tests of the files a change touches, when a test passed without its behavior.
- The browser tests on more engines, when something failed in one the gates skipped. [Playwright browser configuration](https://playwright.dev/docs/browsers)
- A scan of the dependencies, when one with a known hole got in.

## Run the gates in CI

Use one judging job for the change. Add the probe matrix if you want early results from separate gates. Run the full scheduled checks on `main` and the checks of the live site after a successful deployment. Keep their project log and backlog together using the workflow artifacts in the recipe. Writing these workflows touches what judges the project, so have a person review them the day you write them. [CI workflows for the three triggers](software.md#run-the-gates-in-ci)

## The traps of setting it up

- **Each runner, its own files.** Give unit tests and browser tests separate folders and configure each runner to select its own. [Vitest projects](https://vitest.dev/guide/projects), [Playwright test configuration](https://playwright.dev/docs/test-configuration)
- **Mutation runs the unit tests.** Keep its targets on the rules the unit runner exercises. If only a browser test checks a rule that a lower rung can see, put a check down there. [Mutation in the software recipe](software.md#planted-faults-when-tests-change)
- **A port and a build folder for each copy.** Builders and reviewers work in copies side by side, so each takes its port and its build folder from an environment variable, never a fixed one. The constitution's `Use it` command takes them the same way.
- **A server that stays put.** Run browser tests against the built product or with reloading disabled. [Playwright web server](https://playwright.dev/docs/test-webserver)
- **The test makes what it needs.** A temporary folder, a database, a server: its setup creates them, outside the repository, and removes them.
- **Options in the runner's own configuration,** not in the environment of the language, each checked against the version the constitution names before it is written down.
- **A test waits for what it watches.** Wait for the text or response without fixed waits. Keep the runner's default timeout and find the cause when a test needs longer. [Playwright waits](https://playwright.dev/docs/api/class-page#page-wait-for-timeout), [Playwright timeouts](https://playwright.dev/docs/test-timeouts)
