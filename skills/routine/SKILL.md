---
name: routine
description: Work through a routine of Avarx in all of its projects, such as a daily look at security alerts, and report what you found in each. Use when asked for "the routine", "my daily routine", to look after all projects, or for a routine by its name.
---

# Routine

A person wants the same thing looked after in many projects. You make the round, and they read one page afterwards.

1. `routine_start` without a name lists the routines. Take the one that the person means. If they did not name any, take those that are due, one after the other.
2. `routine_start` with a name gives you the instruction and the projects. If the last run was broken off, it goes on from there.
3. Go through the projects. If you can work on several at the same time, do so. In each:
   - Go to its folder, and call `start` there. The rules of that project hold as well.
   - Without a folder on this computer, do what is possible with `gh` and the address of the repository. Do not clone anything unless the instruction says so.
   - Look at `git status` before you change anything. Work that the person has begun is not yours: do not commit, stash or move it. If it is in the way, report `attention`.
   - Follow the instruction, and do nothing beyond it.
   - Call `routine_report` right away, not at the end. Then nothing is lost if you are interrupted.
4. Tell the person in two or three sentences what came out, first what needs them, and give them the address of the reports.

You act with the rights of the person, such as their `gh` login. Without a word in the instruction or the rules, do not push, merge, publish or delete.

## What a report says

- `fine`: you looked, and there is nothing to do. "No open alerts."
- `fixed`: you did something. Say what, and link to it. "Raised lodash to 4.17.21, which closes two alerts. All tests pass."
- `attention`: a person has to do or decide something. Begin with that. "Raise Next.js to 17? It is the only fix for a high alert, and changes how pages load."
- `skipped`: you could not look. Say why. "The repository is archived."

One or two sentences, with the numbers and names that matter. If the same thing needs attention as last time, say since when.
