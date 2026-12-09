# Proposing parts

A change serves one goal and has one nature. Propose parts when the person asks for them, when the request mixes goals or natures, or when a usable first piece could come before its extras. A piece that serves nobody by itself is never a part. Each part keeps the result working and can be undone on its own. Parts serving the same outcome share a goal.

For the project's first change, the floor rides with the smallest piece someone can use: propose that piece first and the rest as later parts, unless the goal is already that small. The floor alone serves nobody and is never a part. On red, that first change goes whole only if the person says so after hearing how many scenarios it holds. So does any new change past the plan's `scenarios_per_change`: a change of four to eight scenarios goes faster, so propose parts of that size.

Give each part one line with what it delivers and the rough cost if you know it. Put the first usable part first. Ask about parts once with `gdd ask <id> --of parts "<proposal>"`. Record a clear yes with `gdd answer <id> "<their words>" --part <id>`, repeating `--part` for each agreed id. Record any other answer without those flags and brief the whole request. "You decide" gives no permission to split. While a question is still open, let the layer hold the brief. Never split on your own.

Refer each agreed child back to that decision with `gdd brief <id> --part-of <parent-id>`. Keep the request and goal that the person agreed to in view. Brief a later part when it comes up, using the request and agreed scenarios. Leave the builder's implementation out of the brief.

## Split a sealed brief

If the brief is already sealed and logged, show the person which scenarios the parent would keep and which each child would take. Ask in the parent's log with `gdd ask <parent-id> --of parts "<proposal>"`. When the person keeps the parent first and takes out one child, record `gdd answer <parent-id> "<their words>" --part <child-id>`. The layer records the parent first. For a split with more children, name every agreed id in order, including the parent where it goes.

Give the parent a new version. Take the moved scenarios out of its feature files and its brief's scenario list, and update the scope and closing signal to match what it still delivers. Seal the revised files with `gdd seal <parent-id> <revised files>`, then record them with `gdd brief <parent-id> <revised files>` and the paths the parent still expects to touch. Put the moved scenarios under their child brief tags and list them in the child briefs. Seal each child's files and log its brief with `--part-of <parent-id>`. Follow `gdd next` for any reading or approval the revised brief needs. A spent cap still needs the person's decision before the parent starts another round.
