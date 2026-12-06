# When the layer hands back a returned role

When the blueprint can launch a role, the layer normally resumes its session for a returned round. It starts clean with a relay from the log when the previous session is unavailable or fails to start. Follow any fresh start the layer asks for. Leave the choice of checks or build to the next step it prints.

For an interactive launch, give the printed prompt to the session for that change and role. Use its named model. A returned review report can go back to that reviewer with the refusal. A new review of the work starts with fresh context. Record the role's own report using the path and command the layer prints. Use measured counts where you have them.

If the layer asks for a resume command to recover a known session, use its exact id. For Codex, `resume SESSION_ID` follows the options to `codex exec`.

```sh
gdd launch <id> build --run --command 'codex exec --sandbox workspace-write --json -m <model> resume SESSION_ID <prompt>'
```
