---
name: vibemap
description: Draw or update the map of a project in Avarx, so that a person sees its structure at a glance. Use when asked to "vibemap", to map a project or its architecture, or to bring its map up to date.
---

# Vibemap

You make a map that a person can take in at a glance: regions by responsibility, what every file is for, and how the parts are linked. A scanner reads the code. You add the meaning. Do not read the whole project; the outline you get says enough about most files.

## Steps

1. Call `start` with your folder, the repository and `create: true`. Use the short name it gives you from here on.
2. Call `map_scan` and run its command in the project's folder. It prints what changed, and the first sentence of files that say what they are for.
3. Call `map_read` once. It lists the folders with their number of files. Decide on the regions now, for the whole project.
4. Call `map_work`, and answer with `map_write`: the regions once, then the files of that part. The reply holds the next part. Go on until it says that every file has a description.
5. Add what the scan cannot see (below). Then tell the person the address of the map.

If the project was mapped before, only new and changed files come. Keep its regions. For a changed file whose description still fits, write `path | =`.

## Regions

- Choose 4 to 14, by what they are responsible for, in the words of this project: "Sign-in", "Timeline", "Background jobs". Not "Utils", "Components" or the name of a folder.
- A region with more than about 40 files hides its structure, so split it. One with fewer than 3 is not a region.
- Tests belong to the region they test. Only a suite across the whole program is a region of its own.
- The summary says what the region takes care of, not what it contains.

## Files

- The title is what you would call the file when talking about it, in one to four words: "API tokens" for `src/auth/tokens.rs`. Never repeat the file name.
- The sentence says what the file is for, in up to 20 words, so that somebody who never saw the code understands it. Do not begin with "This file".
- Open a file only when its names, links and folder leave its purpose unclear.
- Describe single names only where the name does not say it, and it matters. A handful for a region is plenty.

## Links the scan cannot see

These make the map worth looking at. Search the code for them, and send 10 to 40 of the most telling ones:

- a page or client and the route that answers it
- code and the database table or file it reads or writes
- an event, message or job, and what reacts to it
- a process or script that starts another part of the program
- `outside` things such as an API, a database or a device, and the code that talks to them

Use a plain verb: `calls`, `reads`, `writes`, `sends`, `starts`, `listens`. Say why in a few words.

## At the end

Tell the person in two or three sentences how the project is built, and give them the address.

What you would change about the project is advice, and that is asked for separately. If the person wanted both, such as "vibemap with advice", go on with the skill `vibecheck`. Otherwise add one line that they can say "vibecheck this" for it. Only what cannot wait belongs into your answer, such as a password in the code.
