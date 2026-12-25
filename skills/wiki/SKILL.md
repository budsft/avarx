---
name: wiki
description: Read or write the private wiki of a project in Avarx, for knowledge that matters but does not belong in the repository. Use when asked to write something down, to document decisions, operations or background, or when you need such knowledge.
---

# Wiki

The wiki is private and lives outside of the repository. It holds what a good colleague would tell somebody new, but what must not or need not be public.

## Before you write

Write only what you were asked for. If you have learned something else that belongs here, offer to write it down.

1. Call `start` if you have not done so in this project, and `wiki_read` for the list of pages. Read those that are close to your subject.
2. Extend a page that fits instead of adding another one. A wiki with ten good pages is worth more than one with fifty.

## What belongs here

- Decisions, with the reason and what was rejected.
- Operations: how it is deployed, where it runs, what to do when it breaks, who to ask.
- Background: customers, contracts, plans, limits, and quirks of other services.
- Traps: what looks wrong but is on purpose, and what has gone wrong before.

What the code already says does not belong here, and neither does what the map says.

**Never write a password, key or token on a page.** Write where it is kept and what it is for. Mark a page as `sensitive` when it would hurt if a stranger, or another AI, could read it.

## How to write

- The title names the subject: "Deployment", "Why there is no cache". Begin with the answer, then the details.
- Short paragraphs and lists, in Markdown. Dates in full, such as 2026-12-25, never "recently".
- Write `[[Title of a page]]` to lead to another page, and `@src/db.rs` or `@src/db.rs#Db::open` to lead to a place on the map.
- When you change a page, keep what is still true. Older versions stay available, but nobody likes to need them.

Tell the person at the end what you wrote and where.
