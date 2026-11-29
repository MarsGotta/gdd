# Setting up the layer

The layer is `gdd`, a command the skills need from version 0.11 on: it keeps the order of each change, counts its limits and writes its log. In a project it is the file `.gdd/gdd`, which git leaves out, so every new clone sets it up again.

## Where it comes from

From the `engine/` folder of the plugin the skills were loaded from: two folders up from this skill's own folder, next to `skills/`. Where the skills were copied by hand, it is the `engine/` folder of the GDD repository they came from.

1. Build it with `sh <plugin>/engine/build.sh`. It needs a Rust toolchain, Rust 1.89 or later, and builds outside the plugin's folder. Its last line is the path of the binary.
2. Copy that binary to `.gdd/gdd` in the project, and add a line `.gdd/` to the project's `.gitignore` if it isn't there.
3. Check it: `.gdd/gdd --version` names the layer and its version, and `.gdd/gdd next` ends with a line that starts with `gdd {`. Where a `gdd` on the path gives the same, that one does as well; GNU coreutils installs its `dd` under the same name, and that one is not the layer.

## It is never yours to change

Set it up from that `engine/` folder as it is, never from source you changed. When `.gdd/gdd --version` is older than the skills, build it again from that folder: that is how a project gets the layer its skills need. If the layer looks wrong, or it and a skill say different things, tell the person in one line with the step you'd take, for a yes: "The tool asks for your approval now, and its guide for another agent to read this first. I'd go on as the tool says. Yes?" Never ask them for a yes to fix the layer.

## When it can't be built

Without a working Rust toolchain nothing builds, and the skills don't work by hand: tell the person in one line what it takes, and stop. That line is the whole message: what is missing and the one step that gets it. Leave out the error text, what else is on the path and what you tried. "GDD needs a small tool built with Rust, which this computer doesn't have yet: install it from rustup.rs and I'll go on. Shall I wait?" Never write the log yourself meanwhile.

The first build downloads what the layer depends on, once for each computer. Where it can't reach the network, say so the same way, in one line with the one step that gets it, and stop. Never fetch a built binary from anywhere else. "GDD's small tool has to download its parts once and I have no network here: run `sh <plugin>/engine/build.sh` in your terminal and I'll go on. Shall I wait?"

## What CI runs

On `rule`, the layer is within the reach of the agents that run it, like any file of the repository. What keeps it honest is CI, where no agent writes:

- Run `gdd verify --all` on every change with the full Git history. In GitHub Actions, set `fetch-depth: 0` in the `actions/checkout` step. A shallow clone gives one error and asks for the full history. A broken log, a mismatched hash or a step out of order also exits 1.
- `gdd gates <id> --at .` where the platform builds the change's branch, with its dependencies installed and its seal fetched (`gdd-seal/<id>`, which a full fetch brings): it runs the checks the change's color asks for on exactly that commit, from the seal git holds.

The gates run in a fresh copy of the repository, which holds only what git holds. When the checks need more, such as the project's dependencies, the blueprint names the command that installs them (`install: npm ci`): the layer runs it in that copy before any check. Without it, a check that ends with "command not found" there is the environment and not the change, and the layer says so and names `--at`.

A job that runs in a container often checks the repository out as another user, and git then refuses to read it. The layer refuses every command there, `verify` included, instead of going on without git, and names the line that marks the folder as safe: put it in the job, before the layer runs (`git config --global --add safe.directory "$PWD"`). Neither command writes a commit, so CI needs no name and email in git. A copy that seals or ships does, and where git has none the layer stops and asks whose they are: never make them up.

CI builds the layer from the same source and the same version, with `cargo install --locked --git https://github.com/MarsGotta/gdd --tag v<version> gdd`, where `<version>` is the `version` in this skill's front matter: each version of the skills has its tag there. Both go in the protections you give the person to apply, as required checks of the main branch, because setting them up takes their credentials.
