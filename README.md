# Avarx

The place your AI maps and reports to.

Avarx is a web app you host yourself. Your AI fills it in while it works, and you read it in the browser: a map of every project, private notes, plans, routines and a collection of interface parts worth keeping. It runs no AI itself and needs no key for one.

## Start

With Docker:

```bash
git clone https://github.com/budsft/avarx && cd avarx
docker compose up -d --build
docker compose logs avarx
```

The log shows a setup code. Open <http://localhost:8900>, enter it and create your account. Settings, Connected AIs then shows what to paste so that your AI finds Avarx.

Avarx only listens on your own machine until you change that. Copy `.env.example` to `.env` for other devices, HTTPS and where the data is kept.

## People

The first account owns the workspace. Until there are screens for it, others are added on the command line, as `viewer`, `editor` or `owner`:

```bash
docker compose exec avarx avarx add-person mona --role editor
```

## Development

You need [Rust](https://rustup.rs) 1.100 or later and [Bun](https://bun.sh) 1.4.

```bash
(cd web && bun install && bun run build)
cargo run                                  # http://localhost:8900
```

For work on the web app, keep the server running and use `bun run dev` in `web/`. [AGENTS.md](AGENTS.md) has the conventions and checks, for people and for coding agents.

## Licence

[MIT](LICENSE)
