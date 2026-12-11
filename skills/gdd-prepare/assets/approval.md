# The first plan approval

Show the actual files as they will be approved. Alongside them, explain what needs protecting, why, and any rules or known debt you propose. If an approved file changes, take the revised file back for a new yes.

Under **Before you say yes**, give one short line for each of these:

- The default protection list for what judges changes and what cannot be undone. For an existing product, include the protection the draft would give recent work and where past fixes fell.
- Where the person will be, by color: by default they approve what must be true before building on yellow and red, and review red at the end. Ask in the same question whether that suits them, or every color, or only red.
- What the gates would miss, which protection matches nothing and what you could not verify.
- What still needs setting up or proving, and which change will bring that work.
- When Adjust will bring back decisions on gates, trust or the time allowed for work, and when changes start to count as in use. For a new project they count from release.

Use the person's language. For someone who isn't technical, describe what each file or step does in their words and leave tool, model and Git terminology out of the message. End with one question a yes can answer.

Put the complete message in `.gdd/approval.txt` and record it with `gdd ask blueprint --of blueprint "<question>" --message .gdd/approval.txt`. Send the accepted text as it stands, with nothing before or after it.
