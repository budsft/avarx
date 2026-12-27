# Working on Avarx

For people and coding agents alike. [docs/architecture.md](docs/architecture.md) says how the parts fit together.

## Commands

```bash
cargo test                                   # server
cargo clippy --all-targets -- -D warnings
cargo fmt

cd web
bun run typecheck && bun run lint && bun run test
bun run format
bun run types                                # after changing a type the API returns
bun run e2e                                  # in a browser, against a real server
bun run pictures                             # takes the pictures of the README anew, needs ffmpeg
```

## Conventions

- Avarx is a web app, hosted in Docker first and on the web later. Nothing may depend on the server seeing the code of a project.
- Fix the cause, not the place where it shows. Leave no code, option or comment behind that nothing uses.
- Comments say why, in full sentences. What the code does should be clear from the code.
- Text for people is short, plain and specific: what happened, and what they can do. Text for an AI also says what to do next.
- Never log secrets, pages or what a tool was called with.

### Rust

- Every request becomes a `Caller` first. What it may do is decided there: `must_write` for what describes a project, `must_steer` for what tells an AI what to do, `must_own` for what cannot be undone.
- Every query names the workspace, or starts from a project that was found in it.
- What an AI can do is a tool in `src/tools/`. MCP and `/api/v1` both offer all of them, so neither has logic of its own. How it should be done stands in `skills/`; when you change a tool, read the skill that uses it.
- A text that a person edits goes through `must_be_seen`, so that nobody saves over a change they have not seen.
- `migrations/` only grows. People have databases already, and a changed file would lock them out.

### Web

- Solid 2 is not Solid 1. `web/node_modules/solid-js/CHEATSHEET.md` lists the differences. Read signals and props in JSX, in memos or in the first function of an effect.
- `aria-*` attributes take `'true'`, `'false'` or `undefined`, not booleans.
- Query data is reactive down to its last field. In a list, read an item where it is shown, and do not take it apart in the arguments of the callback.
- Take colours only from the tokens in `styles/app.css`, or a theme will miss them. `mark` is for what is selected and what is news.
- Everything works by keyboard and by touch, in every theme, at 360 pixels, and with reduced motion.

## Tests

Test behaviour that would hurt if it broke: rights, data, the scanner, what an AI is told, and flows across pages. A browser test that expects an error in the console says so with `expectConsole`. One that opens a map calls `test.slow()`.

A new page also belongs into `web/e2e/phone.spec.ts`, which looks at its width and title.
