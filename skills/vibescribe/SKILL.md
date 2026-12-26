---
name: vibescribe
description: Write the Varchive, the private wiki of a project in Avarx. Either document a whole project without asking questions, from how it works and how to run it to decisions and traps, or write down one thing. Use when asked to "varchive it" or "varchive this", which always mean the whole project, to "vibescribe" something, to "write that down" or put it in the wiki, or when you need such knowledge. Not for a README, docs in the repository, a GitHub wiki or your own memory.
---

# Vibescribe

The Varchive is the private wiki of a project, outside of its repository. Whoever reads it should understand the project without reading its code: what it does, how it works, how to run it, and why it is the way it is.

If you only need to know something, `varchive_read` is enough: with `find` for a word, or without it for the list of pages.

## What is wanted

- **The whole project**, such as "varchive this", "varchive it", "vibescribe this project" or "fill the wiki". Document all of it, and **do not ask questions**.
- **One thing**, such as "vibescribe why there is no cache", "varchive the sign-in", "write that down" or "put it in the wiki". Write that, and nothing else. If you have learned something more that belongs here, offer to write it down.

"Varchive it" and "varchive this" always mean the project you are in, whatever you have talked about before. "Vibescribe this" right after you have talked about something means that.

## Document a project

The README and other docs are where you begin, not what you write down again. The worth of these pages is in what you learn from the code.

1. Call `start` with your folder, the repository and `create: true`, then `varchive_read` for the list of pages. Read those that are there.
2. Get an overview: the README, other docs, the configuration, the scripts, and the history of the repository. Read whole commit messages and not only their titles, because that is where reasons are. If the project has a map, `map_read` shows its regions and where it begins. Do not draw one for this.
3. List the parts of the project: what it can do for its users, and what that rests on. Then decide on the pages, so that **every part has its place**. A project of a few files needs 3 to 5 pages, one of some hundred files 8 to 15:
   - **Overview**: what it is, who it is for, its main parts, and where to read on.
   - **Getting started**: what one needs, and how to install, run and test it, with every command.
   - **How it is built**: the parts, how they work together, and the way of a typical request or action through them.
   - **A page for each important part or feature**: what it does, how it works step by step, where to begin when changing it, and what to look out for. In a larger project, most pages are of this kind.
   - **Data**, **Configuration** and **Deployment**, where there is something to say.
   - **Decisions and traps**: why something unusual is the way it is, and what looks wrong but is on purpose.
4. Go through the pages one after the other. For each, **open the main files of that part and read them**, then send it with `varchive_write` before you go on. Then nothing is lost if you are interrupted.
5. Go over your list of parts. If one has no place yet, go on. You are done when all have one, however long it takes.
6. Tell the person which pages there are, one line each, and give them the address. If something important could not be found out, name it in one sentence. That is no question, and they need not answer.

If there are pages already, bring them up to date instead of writing new ones next to them. Correct what the code shows to be wrong. Keep what the code cannot show, such as a reason or a name, because a person may have written it.

## Write one thing

1. Call `start` and `varchive_read` as above, and read the pages that are close to your subject.
2. Read the code it is about. If you need a reason, look for it in the comments, the docs and the history. Ask only if it is not there and the page would be empty without it.
3. Extend a page that fits instead of adding another one.

## What belongs on a page

- **What you have read or been told, and never what you suppose.** If you do not know a reason, describe what is the case. Leave out that the reason is unknown, and any open question.
- What somebody would otherwise have to piece together from many files. Explain it in your own words, and name the files with `@`.
- Commands in full, ready to paste. Never "see the README". Other code only as a short example.
- What a good colleague would add: who to ask, what to do when it breaks, what was rejected, quirks of other services.
- Nothing that is wrong after the next commit, such as line numbers, versions and counts, and no list of all files. The map has those.

**Never write a password, key or token on a page**, not even one that you found in the code. Write where it is kept and what it is for. Mark a page as `sensitive` when it would hurt if a stranger, or another AI, could read it.

## How to write

- The title names the subject: "Deployment", "Why there is no cache". Begin with the answer, then the details.
- Short paragraphs and lists, in Markdown. Dates in full, such as 2026-12-25, never "recently".
- Write `[[Title of a page]]` to lead to another page, and `@src/db.rs` or `@src/db.rs#Db::open` to lead to a place on the map.
- When you change a page, keep what is still true. Older versions stay available, but nobody likes to need them.

Tell the person at the end what you wrote and where.
