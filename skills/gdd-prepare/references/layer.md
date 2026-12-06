# Setting up the layer

The layer is `gdd`. It keeps each change in order, counts its limits and writes its log. Each clone can build its own git-ignored `.gdd/gdd` or use the matching binary on PATH.

## Where it comes from

From the `engine/` folder of the plugin the skills were loaded from: two folders up from this skill's own folder, next to `skills/`. Where the skills were copied by hand, it is the `engine/` folder of the GDD repository they came from.

1. Build it with `sh <plugin>/engine/build.sh`. It needs a Rust toolchain, Rust 1.89 or later, and builds outside the plugin's folder. Its last line is the path of the binary.
2. Copy that binary to `.gdd/gdd` in the project, and add a line `.gdd/` to the project's `.gitignore` if it isn't there.
3. Check it: `.gdd/gdd --version` names the layer and its version, and `.gdd/gdd next` ends with a line that starts with `gdd {`. Where a `gdd` on the path gives the same, that one does as well; GNU coreutils installs its `dd` under the same name, and that one is not the layer.

## It is never yours to change

Set it up from that `engine/` folder as it is, never from source you changed. When `.gdd/gdd --version` is older than the skills, build it again from that folder: that is how a project gets the layer its skills need. If the layer looks wrong, or it and a skill say different things, tell the person in one line with the step you'd take, for a yes: "The tool asks for your approval now, and its guide for another agent to read this first. I'd go on as the tool says. Yes?" Never ask them for a yes to fix the layer.

## When it can't be built

The first build needs Rust and access to its dependencies. If it cannot run, say what's missing and how to get it. Use [the manual workflow](../../gdd/SKILL.md#without-the-layer) where the project allows it. Leave the layer's logs to the layer and obtain the binary from the supplied source.

## What CI runs

On `rule`, the layer is within the reach of the agents that run it, like any file of the repository. What keeps it honest is CI, where no agent writes:

- Run `gdd verify --all` on every change with the full Git history. Fetch the full Git history in the platform's job.
- `gdd gates <id> --at .` where the platform builds the change's branch, with its dependencies installed and its seal fetched (`gdd-seal/<id>`, which a full fetch brings): it runs the gates that apply to the paths touched on exactly that commit, from the seal git holds.

The gates run in a fresh copy of the repository, which holds only what git holds. When the gates need more, such as the project's dependencies, the plan's `install` names the command that installs them: the layer runs it in that copy before the project gates. Without it, a gate that ends with "command not found" there is the environment and not the change, and the layer says so and names `--at`.

A job that runs in a container often checks the repository out as another user, and git then refuses to read it. The layer refuses every command there, `verify` included, instead of going on without git, and names the line that marks the folder as safe: put it in the job, before the layer runs (`git config --global --add safe.directory "$PWD"`). Neither command writes a commit, so CI needs no name and email in git. A copy that seals or ships does, and where git has none the layer stops and asks whose they are: never make them up.

CI builds the layer from the same source and the same version, with `cargo install --locked --git https://github.com/MarsGotta/gdd --tag v<version> gdd`, where `<version>` is the `version` in this skill's front matter: each version of the skills has its tag there. Both go in the protections you give the person to apply, as required checks of the main branch, because setting them up takes their credentials.
