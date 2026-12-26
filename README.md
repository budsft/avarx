# Avarx

The place your AI maps and reports to.

Avarx is a web app that you host yourself. Your AI fills it in while it works, and you read it in the browser. It runs no AI of its own, needs no key for one, and never sees the code of your projects, except for what you ask your AI to put there.

## What you say, and what you get

| Say to your AI | What you find in Avarx |
| --- | --- |
| “Vibemap this.” | **A map of the project.** Regions, files, classes and functions in one view, with the links between them. Press something, and everything connected to it lights up. |
| “Vibecheck this.” | **Advice on the project:** what is worth fixing, what could be better, and what is good to know. Every piece has a number, so you can say “look into advice 3”. “Vibemap with advice” does both at once. |
| “Varchive this.” | **The Varchive,** a private wiki that your AI writes without asking you anything: how the project works, how to run it, and why it is the way it is. “Vibescribe why there is no cache” writes down a single thing. Pages can be marked as sensitive, and then most AIs do not see them. |
| “Vibe-sect this button.” | **The Vardrobe,** a collection of interface parts from all your projects. Each has a number, runs on its own, and can be used again: “Use No. 12 here.” |
| “Do the plan.” | **Your plans,** ticked off step by step while you watch. You write them, and the AI says where it is stuck. |
| “Do my routine.” | **Reports** on work that is the same in many projects, such as a daily look at security alerts. What needs you stands on top. |

**Rules and skills** are written once in Avarx, for all projects or for one, and hold for every AI you connect. An AI can suggest a change to them. You decide.

Everything comes in three themes: a quiet one in light and dark, **Atlas** with painted lands, and **Cyberpunk** with a city in the rain.

## Start

With Docker:

```bash
git clone https://github.com/budsft/avarx && cd avarx
docker compose up -d --build
docker compose logs avarx
```

The log shows a setup code. Open <http://localhost:8900>, enter it and create your account. *Settings, Connected AIs* then gives you a line to paste, so that Claude Code, Codex, OpenCode or another program finds Avarx. Programs without MCP can use the web API; `/llms.txt` tells them how.

Avarx only listens on your own machine until you change that. Copy `.env.example` to `.env` for other devices, HTTPS and where the data is kept.

## Keep it running

- **Update:** `git pull && docker compose up -d --build`
- **Back up:** `docker compose exec avarx avarx backup /data/backup.db && docker compose cp avarx:/data/backup.db .` Avarx keeps running meanwhile, and all data is in that one file. Without Docker, it is `avarx backup backup.db`.
- **Go back:** stop Avarx, delete `avarx.db-wal` and `avarx.db-shm` in its data folder if they are there, and put the backup in the place of `avarx.db`. Before an update changes the database, Avarx leaves a copy next to it, such as `avarx-before-3.db`. You can delete old ones.
- **Forgot your password:** `docker compose exec avarx avarx reset-password`
- **More people:** the first account owns the workspace. Until there are screens for it, others are added on the command line, as `viewer`, `editor` or `owner`: `docker compose exec avarx avarx add-person mona --role editor`

## Development

You need [Rust](https://rustup.rs) 1.100 or later and [Bun](https://bun.sh) 1.4 or later.

```bash
(cd web && bun install && bun run build)
cargo run                                  # http://localhost:8900
```

The data lies in `data/`, in the folder you start it from.

For work on the web app, keep the server running and use `bun run dev` in `web/`. [AGENTS.md](AGENTS.md) has the conventions and checks, for people and for coding agents, and [docs/architecture.md](docs/architecture.md) says how the parts fit together.

## Licence

[MIT](LICENSE)
