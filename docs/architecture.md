# How Avarx is built

One program and one SQLite file. The server in Rust has the web app inside of it and serves two kinds of visitors: people with a session cookie, and AIs with a token.

```
 browser ── /api ──────────┐
                           ├── Caller ── plans, varchive, map, vardrobe … ── SQLite
 AI ─┬─ /mcp ──┐           │                     │
     └─ /api/v1 ── tools ──┘                     └── events ── /api/events ── browser
```

## The server, `src/`

- **`auth/`** knows accounts, sessions and tokens, and what a `Caller` may do: a person, a workspace, a role, and the token if an AI is calling. Rights are decided there and nowhere else. A token never has more rights than its person.
- **One module for each thing** people see: `people`, `projects`, `map/`, `advice`, `varchive`, `plans`, `rules`, `skills`, `suggestions`, `vardrobe/`, `routines`, and `waiting` for what needs a person. They hold all logic and all queries.
- **`tools/`** is what an AI can do, one table in `tools/mod.rs`. `mcp.rs` and `api/v1.rs` offer the same table, so a new tool is there for every AI at once. Answers are text that says what to do next.
- **`api/`** is thin: it finds out who is asking (`extract.rs`), calls a module and answers.
- **`skills/`** (at the top of the repository) holds the instructions that make an AI good at this. MCP hands them out as skills, next to those that people write themselves. `instructions.md` is what every AI is told when it connects.
- **`db.rs`** opens the one SQLite file and brings it up to date. Before a new migration runs, it leaves a copy of how the file was, because there is no way back otherwise.
- **`events.rs`** tells open browsers which topic has changed. They ask again for what they show of it, and nothing else.

### Who may change what

| | Person | AI |
| --- | --- | --- |
| Map, advice, Varchive, Vardrobe, reports, progress of plans | yes | yes |
| Rules, skills, text of plans, routines | yes | only as a suggestion |
| New plans | yes | as a draft |
| Deleting | yes | no |
| Sensitive pages | editors and owners | only with a token that allows it |
| Who is in the workspace | owners | no |

The second line is the important one. These texts steer every AI that is connected, so none of them can change what the others are told. A draft by an AI fits into that because it tells nobody anything: no AI can begin with it until a person has read it and made it ready, and the AI can only write it anew until then.

Nobody saves over something they have not seen: a text goes back to the server with the time it was read at, and is refused if it has changed since. The Varchive also keeps older versions, because an AI writes there without asking.

### Who comes in, and who is out

`people.rs` makes invitations: links to `/join#…` that work once, for 7 days. The secret stands behind the `#`, which a browser never sends, so no proxy has it in its log. The page posts it, and only its hash is stored. Accepting makes a new account, or takes back in somebody who has one.

Every change of who is in a workspace goes through `auth/members.rs`, from the browser and from the command line. It leaves at least one owner, and it leaves nothing to come back with: whoever is removed loses their sessions, tokens and scan addresses at once. The invitations they made end as well, also when they only stop being an owner, because they know the links. Their account and their name on what they wrote stay. An open `/api/events` ends with its session, so a page notices within seconds.

## The map

1. **Scan.** `avarx scan` runs where the code is. `scan/` reads it with tree-sitter and sends paths, names and links to an address that works once. Code stays there. What cannot be resolved with certainty is left out, because a wrong link is worse than a missing one.
2. **Take in.** `map/take.rs` compares it with what is there. Descriptions stay, and files that have changed are marked as such.
3. **Describe.** `map_work` hands an AI the next files with their names and links, about 6,000 tokens at a time. `map_write` takes regions, titles, sentences and the links that no scan can see.
4. **Lay out.** `map/layout.rs` decides where everything lies. The same project always gives the same map, and a changed one starts from where things were, so that people find them again.
5. **Draw.** `web/src/map/engine.ts` moves the camera, picks what the pointer is at and writes labels. A `Skin` draws: `diagram`, `atlas` or `city`. A skin is only loaded with its theme.

A new language needs a module in `scan/` that fills in what a file defines and uses, and an entry in `scan/files.rs`.

Python and Go mostly say what a value is: `db: Database`, `store *Store`, `func New() *Server`. Their modules note that in `Found::types`, and `scan/resolve/follow.rs` goes from the value to its class, so `s.store.Find()` leads to one certain method even if five classes have a `Find`. If the value belongs to a library, there is no link. Only where nobody says what it is does the name of the method count, and only if there is a single one within reach.

Two things follow from the links alone, so nobody has to look for them: circles between regions, and files that nobody imports. `map/stand_out.rs` works them out, and `map_read` tells them.

### What a change touches

`avarx compare` scans two states of a project and says in Markdown what is different and what else uses it. It needs no server and no database, so `action.yml` can run it in a check on a pull request, where nobody's Avarx can be reached. The parts are folders, as on a map that nobody has described yet.

A name counts as changed when its own lines have, without those of the names inside of it, and not when it only moved. File names and names in the code come from whoever wrote the pull request. `compare/tell.rs` therefore puts them into code spans, or into numbers for Mermaid, and nowhere else.

### Advice

An AI that has just seen a whole project notices more than fits into its answer. `advice.rs` keeps that in pieces with a number of their own, each with how much it matters and the places it is about, which are marked on the map. Advice is information and no order: an AI begins with a piece only when a person asks for it, looks whether it still holds, and says what came out. What was settled stays, so that nobody brings it up again.

## The web app, `web/`

Solid 2, TanStack Router and Query, and Tailwind. `features/` has a folder for each part of the app, `components/` what they share. `api/types.ts` is generated from the Rust types.

- **Themes** are tokens in `styles/app.css`. `atlas.css` and `cyberpunk.css` add frames and ornaments.
- **Texts** are Markdown, drawn as elements by `components/prose.tsx`. HTML in them stays text. `[[Page]]` and `@src/file.rs` become links if there is such a page or place, which the server says.
- **Pieces of the Vardrobe** run foreign code. They live in a sandboxed frame, with a policy of their own that allows neither the network nor the session. See `vardrobe/preview.rs`.

## Growing

Everything belongs to a workspace, and people are members of one with a role. An account can be in several, but there is only one so far. What is missing are the screens to create another one and to switch between them, and mail for a forgotten password.
