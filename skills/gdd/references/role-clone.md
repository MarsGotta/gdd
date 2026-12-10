# When git cannot add your worktree

Use your own worktree inside the project. If git cannot add it, clone the project in your own temporary folder. Copy the project's `user.name` and `user.email` into the clone's git config. Read each value in the project with `git config --get user.name` or `git config --get user.email` and set it in the clone with `git config --local`.

Start from the project's current branch tip when resuming a role, and keep your branch on top of it, merging it in if needed. Don't fetch your branch into the project yourself. End your report block with the clone's absolute path, and the layer brings your branch back from it, that branch alone and fast-forward only. Keep the clone until your report is read.

For example:

    clone: /tmp/gdd-checks-labels-r2

In a clone, `gdd prove` and `gdd report --check` don't serve: they read the branch in the project, which holds your commits only once your report brings them back. Give your proofs in a `json` block before the report block instead.
