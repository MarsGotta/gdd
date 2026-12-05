# The first plan approval

Show the actual files as they will be approved. Alongside them, explain what needs protecting, why, and any rules or known debt you propose. If an approved file changes, take the revised file back for a new yes.

Under **Before you say yes**, give one short line for each of these:

- Which parts of the product the draft would protect on recent or planned work, and where past fixes fell if you know.
- What the gates would miss, based on the work you looked at.
- Which protection still protects nothing and what you could not verify.
- What still needs setting up or proving, and which change will bring that work.

Use the person's language. For someone who isn't technical, describe what each file or step does in their words and leave tool, model and Git terminology out of the message. End with one question a yes can answer.

Put the complete message in `.gdd/approval.txt` and record it with `gdd ask blueprint --of blueprint "<question>" --message .gdd/approval.txt`. Send the accepted text as it stands, with nothing before or after it.
