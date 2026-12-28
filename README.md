# Avarx

The place your AI maps and reports to.

![“vibemap this” in a terminal. Next to it, a map of Avarx appears as a city at night. Wireframes become houses, folders become named districts, and in the end everything that uses one file lights up.](docs/pictures/vibemap.webp)

Avarx is a web app that you host yourself. Your AI fills it in while it works, and you read it in the browser. It runs no AI of its own, needs no key for one, and never sees the code of your projects, except for what you ask your AI to put there.

## What you say, and what you get

| Say to your AI | What you find in Avarx |
| --- | --- |
| “Vibemap this.” | **A map of the project.** Regions, files, classes and functions in one view, with the links between them. Press something, and everything connected to it lights up. |
| “Vibecheck this.” | **Advice on the project:** what is worth fixing, what could be better, and what is good to know. Every piece has a number, so you can say “look into advice 3”. “Vibemap with advice” does both at once. |
| “Vibedoc it.” | **The Varchive,** a private wiki that your AI writes without asking you anything: how the project works, how to run it, and why it is the way it is. “Vibedoc why there is no cache” writes down a single thing. Pages can be marked as sensitive, and then most AIs do not see them. |
| “Vibe-sect this button.” | **The Vardrobe,** a collection of interface parts from all your projects. Each has a number, runs on its own, and can be used again: “Use No. 12 here.” |
| “Vibeplan that.” | **Plans** from what you just talked about, as drafts with steps. No AI begins with one until you have read it and made it ready. |
| “Do the plan.” | **Your plans,** ticked off step by step while you watch. You write them or have them drafted, and the AI says where it is stuck. |
| “Do my routine.” | **Reports** on work that is the same in many projects, such as a daily look at security alerts. What needs you stands on top. |

**Rules and skills** are written once in Avarx, for all projects or for one, and hold for every AI you connect. An AI can suggest a change to them. You decide.

Everything comes in three themes: a quiet one in light and dark, **Atlas** with painted lands, and **Cyberpunk** with a city in the rain. This is the same map, of Avarx itself, in the first two:

| Default | Atlas |
| --- | --- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/default-dark.webp"><img src="docs/pictures/default.webp" alt="The map as a diagram: coloured regions with a circle for each file"></picture> | <img src="docs/pictures/atlas.webp" alt="The map as painted lands in a dark sea, with bronze medallions for files"> |

[More to look at](docs/showcase.md): what Avarx found in its own code, a plan from a conversation, and a Vardrobe.

## What a map knows

The scanner runs where your code is and sends paths, names and links, but no code.

| Language | On the map |
| --- | --- |
| Rust, TypeScript, JavaScript, Python, Go | Files, classes, functions and other names, and what uses what |
| Astro, HTML, CSS | Files, and what they bring in |
| Java, Kotlin, Swift, Ruby, PHP, C#, C, C++, Vue, Svelte, QML, SQL and more | Files. Your AI still describes them, sorts them into regions and adds the links it knows of. |

## On a pull request

A GitHub Action shows which parts of a project a pull request touches, and what else uses them. It needs no Avarx of your own, and writes nothing if no code has changed.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/pictures/pull-request-dark.webp"><img src="docs/pictures/pull-request.webp" width="600" alt="A comment on a pull request: a sentence on what changed, a drawing of the parts it touches, and a list of functions with what uses them"></picture>

This is [the comment on the pull request](https://github.com/budsft/avarx/pull/8) that brought it here.

```yaml
# .github/workflows/map.yml
name: Map
on: pull_request
permissions:
  contents: read
  pull-requests: write # for the comment
jobs:
  map:
    runs-on: ubuntu-latest
    steps:
      - uses: budsft/avarx@v0.1.4
```

The result is also in the summary of the job. For that alone, add `with: { comment: false }` and leave out the permission to write. Pull requests from forks always get only the summary, because GitHub does not let them write.

For any two folders on your own machine, `avarx compare before after` prints the same.

## Start

With Docker:

```bash
git clone https://github.com/budsft/avarx && cd avarx
docker compose up -d
docker compose logs avarx
```

The log shows a setup code. Open <http://localhost:8900>, enter it and create your account. *Settings, Connected AIs* then gives you a line to paste, so that Claude Code, Codex, OpenCode or another program finds Avarx. Programs without MCP can use the web API; `/llms.txt` tells them how.

Avarx only listens on your own machine until you change that. Copy `.env.example` to `.env` for other devices, HTTPS and where the data is kept.

## Keep it running

- **Update:** `git pull && docker compose pull && docker compose up -d`
- **Back up:** `docker compose exec avarx avarx backup /data/backup.db && docker compose cp avarx:/data/backup.db .` Avarx keeps running meanwhile, and all data is in that one file. Without Docker, it is `avarx backup backup.db`.
- **Go back:** stop Avarx, delete `avarx.db-wal` and `avarx.db-shm` in its data folder if they are there, and put the backup in the place of `avarx.db`. Before an update changes the database, Avarx leaves a copy next to it, such as `avarx-before-3.db`. You can delete old ones.
- **Forgot your password:** `docker compose exec avarx avarx reset-password`
- **More people:** the first account owns the workspace. Under *Settings, People*, an owner makes a link that lets in one person as viewer, editor or owner. It works once, within 7 days, and begins with the address at which you opened Avarx, so open it at one that the others can reach. Owners also change roles and remove people there. On the command line, it is `docker compose exec avarx avarx add-person mona --role editor`.

## Development

You need [Rust](https://rustup.rs) 1.100 or later and [Bun](https://bun.sh) 1.4 or later.

```bash
(cd web && bun install && bun run build)
cargo run                                  # http://localhost:8900
```

The data lies in `data/`, in the folder you start it from.

To run your own changes in Docker, use `docker compose up -d --build`. For work on the web app, keep the server running and use `bun run dev` in `web/`. [AGENTS.md](AGENTS.md) has the conventions and checks, for people and for coding agents, and [docs/architecture.md](docs/architecture.md) says how the parts fit together. [CONTRIBUTING.md](CONTRIBUTING.md) says how to take part, and [SECURITY.md](SECURITY.md) where to report a security problem.

## Licence

[MIT](LICENSE)
