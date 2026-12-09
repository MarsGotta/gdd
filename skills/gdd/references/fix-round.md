# When the layer hands back a returned role

The layer normally resumes a returned role. It starts clean if the previous session is unusable, its launch fails to start or the repetition notice calls for it. You can also use `gdd launch <id> build --fresh --why "<reason>"` for a fresh builder. A clean session gets a relay from the log with the earlier requests, reports, stops, cited lines and gates that failed. Give a manual clean launch its printed relay and leave out the previous conversation. Follow the layer's next step for the role and level.

For an interactive launch, give the printed prompt to the session for that change and role. Use its named model. A returned review report can go back to that reviewer with the refusal, and a refused checks or build report to the role that wrote it, whose prompt then carries it. A new review of the work starts with fresh context. Record the role's own report using the path and command the layer prints. Use measured counts where you have them.

If the layer asks for a resume command to recover a known session, use its exact id. For Codex, `resume SESSION_ID` follows the options to `codex exec`.

```sh
gdd launch <id> build --run --command 'codex exec --sandbox danger-full-access --json -m <model> resume SESSION_ID <prompt>'
```
