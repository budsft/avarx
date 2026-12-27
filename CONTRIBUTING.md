# Contributing

Problems and ideas are welcome as [issues](https://github.com/budsft/avarx/issues). For anything larger than a fix, open one before you write code, so that no work is in vain. Security problems go [another way](SECURITY.md).

[AGENTS.md](AGENTS.md) has the commands, conventions and tests, for people and for coding agents alike, and [docs/architecture.md](docs/architecture.md) says how the parts fit together. Before a pull request, run what stands under *Commands* there; GitHub runs the same.

Work done with an AI is fine. Read it before you send it, and be able to say why it is the way it is.

**A new language for the scanner** is a good place to begin. It needs a module in `src/scan/` that says what a file defines and uses, and an entry in `src/scan/files.rs`.

If you change how the app looks, `bun run pictures` in `web/` takes the pictures of the README anew. It needs `ffmpeg`.
