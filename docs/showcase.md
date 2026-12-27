# Avarx on itself

Everything here is Avarx looking at its own code. The pictures are taken by a script, `web/showcase/`, from a real scan of this repository. In them, the script plays the AI: it calls the same tools, with texts that were written before.

## “Vibemap this.”

![A map of Avarx appears next to a terminal and gets its regions one after another](pictures/vibemap.webp)

A scan takes a second and shows the folders. Then the AI says what the parts are responsible for, and the map arranges itself anew. At the end, one file is opened: `src/auth/caller.rs`, which decides what everybody may do. Everything that uses it lights up. The clip is sped up.

| Default | Atlas | Cyberpunk |
| --- | --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="pictures/default-dark.webp"><img src="pictures/default.webp" alt="The map as a diagram"></picture> | <img src="pictures/atlas.webp" alt="The map as painted lands"> | <img src="pictures/cyberpunk.webp" alt="The map as a city at night"> |

## “Vibecheck this.”

Before the first release, an AI looked at Avarx as a whole and left seven pieces of advice. Five were worth doing, and [one pull request](https://github.com/budsft/avarx/pull/4) did them. The most important one was a leak:

> When a page became sensitive, its earlier titles stayed on the front page, where every member could read them.

A test confirmed it first. Now the titles are replaced, also those from before. One part of Avarx keeps the pages and another what happened lately, and whoever works on only one of them does not notice.

The other four were a missing way to back up while the server runs, browser tests that overwrote a build in use, an AI that did not know what to do about a missing tool, and two modules that needed each other. The last two pieces are good to know, and nothing to do.

## “Vibeplan that.”

![A plan with the title “Scan Python projects”, six steps with boxes, and one question to decide. Its state is “Draft”.](pictures/vibeplan.webp)

An idea from a conversation becomes a plan that another AI can carry out next week, without having seen the conversation. It stays a draft until a person has read it and made it ready. Rules, skills and plans steer every AI that is connected, so no AI decides what another one is told.

## “Vibe-sect this button.”

![The Vardrobe with six pieces: a metal plate, a choice, two panels, a switch and a row of steps](pictures/vardrobe.webp)

Six parts of Avarx in its own Vardrobe. Each runs without the project it is from, in a frame that reaches neither the network nor your session. “Use No. 4 here” takes one into another project.
