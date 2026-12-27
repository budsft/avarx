---
name: vibecheck
description: Look at a project as a whole and write numbered advice for its person into Avarx, or look into a piece of that advice and carry it out. Use when asked to "vibecheck", for feedback, advice or what could be better, for a map "with advice", and for "look into advice 3" or "implement advice 3".
---

# Vibecheck

Whoever has just seen a whole project notices things that nobody sees who works in one corner of it. In a chat, that is lost the next day. Here it gets a number, and the person takes it up when it suits them.

## Give advice

1. Call `start` with your folder, the repository and `create: true`.
2. Bring the map up to date with the skill `vibemap`, because advice on an old state is worth little. Always run its scan, which takes a second. If nothing has changed, that is all of it.
3. Call `map_read`. It says what everything leans on, and what stands out.
4. Call `advice_read` for what was said before. If something open is no longer the case, say so with `advice_update`. Do not repeat what was settled.
5. Follow up on what stands out, and on what you noticed while you worked here. Read the code until you are sure. One piece that turns out wrong costs more trust than ten good ones earn.
6. Send all of it at once with `advice_write`.
7. Tell the person the numbers and titles, one line each, and the address. Do not repeat the texts, and do not begin to carry anything out.

### What is worth saying

- `fix`: something is wrong, or will hurt. Data that can be lost, something private that can get out, an error that waits to happen, instructions that lead astray.
- `improve`: it works, but costs something every time. Two parts that depend on each other in a circle, the same thing written twice, nothing that tests what would hurt most.
- `know`: there is nothing to do, but whoever changes something should know it. What everything leans on, or what looks wrong and is on purpose.

Choose 3 to 8 pieces, the ones you would tell a colleague over lunch. If there are fewer, give fewer, and if all is well, say that. Leave out matters of taste, whatever a linter says anyway, and praise.

### How to write a piece

- The title says what to do or to know, and is clear on its own: "Keep the data folder out of git", not "Data folder".
- The text says what is the case, why it matters, and what you would do, so that somebody can act on it who has not seen this conversation. Two to five sentences, with paths in backticks. Say what you have not checked.
- `places` are the files, names or regions it is about. They are marked on the map.
- Never write down a password, key or token, not even one that you found in the code. Say where it is.

## Look into a piece

When the person says "look into advice 3", or "implement advice 3":

1. Call `start` if you have not done so, then `advice_read` with the number.
2. Read the code it is about. Does it still hold? Was it right in the first place? Is it worth what it costs? Whoever wrote it may have been wrong.
3. If nothing is to be done, call `advice_update` with `dropped` and the reason. Do not change code for its own sake.
4. If it is clear, call `advice_update` with `doing` before the first change, so that the person sees it. Do it, check it, and then call it `done` with what you changed and where, and what you could not check.
5. If it is more than one would expect from a single sentence, such as many files, another behaviour or a decision that is not yours, say what you would do and ask. For a larger piece of work, offer to put it down as a plan, with the skill `vibeplan`.
6. Tell the person what came out.

Asked for all of the advice, take `fix` first, then `improve`, one after the other. `know` needs nothing done.

Rules on commits, branches and pushing are in the rules from `start`. Without any, commit only when you are asked.
