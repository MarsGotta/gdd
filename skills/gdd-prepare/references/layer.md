# Setting up the layer

The layer is `gdd`. It keeps each change in order, counts its limits and writes its log. Each clone can keep its own Git-ignored `.gdd/gdd` or use the matching binary on PATH.

## Where it comes from

Run `sh <plugin>/engine/install.sh <project>` from the copy of the plugin that supplied the skills. Its `engine/` folder sits beside `skills/`. If you copied the skills by hand, use that folder in the GDD repository they came from.

The installer reads the version from `skills/gdd/SKILL.md`, downloads that release's binary and checks its SHA-256. It puts the binary in `.gdd/gdd`, adds `.gdd/` to the project's `.gitignore`, checks the version and prints the path. Pass a version after the project path to select another release. On a machine where the release can't be used, the installer tries `engine/build.sh` if Rust is available. That build needs Rust 1.89 or later and access to its dependencies.

Run `.gdd/gdd next` and look for the line that starts with `gdd {`. When you use `gdd` from PATH, check its version and that same output first. The layer's version line is `gdd <version>`; Homebrew's coreutils installs GNU `dd` as `gdd`, which answers `dd (coreutils) <version>`, and then only `.gdd/gdd` is the layer.

## It is never yours to change

Set it up from that `engine/` folder as it is, never from source you changed. When `.gdd/gdd --version` is older than the skills, run the installer from the matching plugin. If the layer looks wrong, or it and a skill say different things, tell the person in one line with the step you'd take, for a yes: "The tool asks for your approval now, and its guide for another agent to read this first. I'd go on as the tool says. Yes?" Never ask them for a yes to fix the layer.

## When installation fails

Tell the person what the installer reports and what would let it run. Use [the manual workflow](../../gdd/SKILL.md#without-the-layer) where the project allows it. Leave the layer's logs to the layer.

## What CI runs

On `rule`, the layer is within reach of the agents that run it. CI can judge the change outside the builder's working copy and credentials.

Use [the GitHub Actions workflow](../assets/ci.yml) with the version of the skills that supplied the plan. It downloads the release binary and checks its SHA-256 the same way as the installer. A pull request needs a change branch and its log. The workflow fetches the head, the full history and the seal, then verifies and judges the head in place. A push to `main` runs verification. The night run calls `gdd gates --schedule` and uploads the backlog and blueprint log.

If a gate reports “command not found” in a fresh copy, fix the environment: put the setup command in the plan's `install` field. The layer runs it in its own copy before the gates, and in a copy you give it with `gdd gates <id> --at <dir> --install`.

Verification and gate judgment need no Git commit identity. If a copy that seals or ships needs one, ask whose name and email to use. If Git refuses to read a trusted working copy owned by another user, add its directory to `safe.directory` before the layer runs (`git config --global --add safe.directory "$PWD"`). The workflow needs read access to the repository. The person approves the judging workflow and sets the required checks for `main` when the platform enforces them. [Git commit information](https://git-scm.com/docs/git-commit#_commit_information), [Git safe.directory](https://git-scm.com/docs/git-config#Documentation/git-config.txt-safedirectory), [Platform protection on GitHub](../../gdd-recipes/github-platform.md)
