/**
 * Avarx on its own map. The scan is a real one, and this is what an AI adds to
 * it. New files find their region by where they are.
 */

type Region = { name: string; summary: string; files: RegExp }

/** The first one that fits a path has it. */
const regions: Record<string, Region> = {
  tests: {
    name: 'Whole-app tests',
    summary: 'Tries Avarx as people and AIs use it, in a browser and over the network.',
    files: /^(tests\/|web\/(e2e|showcase)\/|web\/(playwright|vitest))/,
  },
  'map-drawing': {
    name: 'Map drawing',
    summary: 'Draws the map in the browser: camera, labels and roads, and a skin for each theme.',
    files: /^web\/src\/(map|features\/map)\//,
  },
  scanner: {
    name: 'Code scanner',
    summary: 'Reads the structure of a project where its code is, and hands on no code.',
    files: /^src\/(scan\/|api\/scan)/,
  },
  'map-data': {
    name: 'Map of the code',
    summary: 'Keeps what was scanned and described, and decides where everything lies.',
    files: /^src\/(map\/|api\/maps|tools\/map)/,
  },
  plans: {
    name: 'Plans and advice',
    summary: 'Holds what a person wants to have done, and what an AI would do about a project.',
    files: /(^|\/)(plans?|advice)(\.rs|\/)|routes\/\$project\.(plans|advice)|0002_|0004_/,
  },
  varchive: {
    name: 'Varchive',
    summary: 'Keeps private pages of a project, with links, search and older versions.',
    files: /varchive|routes\/\$project\.wiki|0003_/,
  },
  vardrobe: {
    name: 'Vardrobe',
    summary: 'Collects parts of interfaces, and shows them alive without trusting their code.',
    files: /vardrobe/,
  },
  routines: {
    name: 'Routines and reports',
    summary: 'Repeats the same work in many projects, and collects what was found.',
    files: /routine|reports/,
  },
  steering: {
    name: 'Rules and skills',
    summary: 'Keeps the texts that steer every AI. Only a person can change them.',
    files: /rules|skill|suggest|features\/guide|_guide/,
  },
  'sign-in': {
    name: 'Sign-in and rights',
    summary: 'Knows people, sessions and tokens, and decides what each of them may do.',
    files:
      /^src\/(auth\/|look|people|api\/(account|people))|0005_|features\/(account|settings)|routes\/(settings|join)|lib\/session/,
  },
  'ai-access': {
    name: 'Door for AIs',
    summary: 'Lets AIs connect over MCP or plain HTTP, and offers them the same tools.',
    files: /^src\/(mcp|tools\/|api\/v1)|features\/connect/,
  },
  projects: {
    name: 'Projects and front page',
    summary: 'Knows the projects, what happened in them and what waits for a person.',
    files:
      /^src\/(projects|activity|waiting|api\/projects)|features\/(home|project)|routes\/(\$project|index)/,
  },
  controls: {
    name: 'Controls and themes',
    summary: 'Gives every page the same buttons, dialogs and texts, in each theme.',
    files: /^web\/src\/(components|styles|lib)\//,
  },
  'app-frame': {
    name: 'App frame',
    summary: 'Holds the web app together: start, navigation and live data.',
    files: /^web\//,
  },
  server: {
    name: 'Server foundation',
    summary: 'Starts and ships the program, stores its data and answers requests.',
    files: /./,
  },
}

/** Files that one meets first on the map. The others are called what their name says. */
const titles: Record<string, string> = {
  'src/lib.rs': 'Server start',
  'src/main.rs': 'Command line',
  'src/state.rs': 'Shared state',
  'src/error.rs': 'Errors',
  'src/db.rs': 'Database access',
  'src/web.rs': 'Web app delivery',
  'src/words.rs': 'Fixed words',
  'src/text.rs': 'Safe text edits',
  'src/api/mod.rs': 'Routes',
  'src/api/extract.rs': 'Request reading',
  'src/api/guard.rs': 'Request guard',
  'src/api/events.rs': 'Event stream',
  'src/events.rs': 'Change events',
  'src/auth/mod.rs': 'Accounts',
  'src/auth/caller.rs': 'Caller and rights',
  'src/auth/tokens.rs': 'API tokens',
  'src/auth/throttle.rs': 'Sign-in brake',
  'src/mcp.rs': 'MCP server',
  'src/api/v1.rs': 'Web API',
  'src/tools/mod.rs': 'Table of tools',
  'src/tools/start.rs': 'First call',
  'src/map/mod.rs': 'Map storage',
  'src/map/take.rs': 'Taking in a scan',
  'src/map/tell.rs': 'Map for AIs',
  'src/map/view.rs': 'Map for the browser',
  'src/map/describe.rs': 'Descriptions',
  'src/map/tickets.rs': 'One-time addresses',
  'src/scan/mod.rs': 'Scan',
  'src/scan/resolve.rs': 'Link resolver',
  'src/scan/rust.rs': 'Rust reader',
  'src/scan/script.rs': 'TypeScript reader',
  'src/vardrobe/mod.rs': 'Collection of pieces',
  'src/vardrobe/preview.rs': 'Safe previews',
  'src/waiting.rs': 'What needs you',
  'tests/server/support.rs': 'Test browser and AI',
  'web/e2e/test.ts': 'Server for each test',
  'web/showcase/avarx.ts': 'Avarx on its own map',
  'web/src/main.tsx': 'Web app start',
  'web/src/api/client.ts': 'Requests',
  'web/src/api/queries.ts': 'Data from the server',
  'web/src/api/live.ts': 'Live updates',
  'web/src/components/prose.tsx': 'Markdown',
  'web/src/components/shell/page.tsx': 'Page frame',
  'web/src/features/map/details.tsx': 'Details panel',
  'web/src/map/engine.ts': 'Map engine',
  'web/src/map/model.ts': 'Map model',
  'web/src/map/skins/atlas/index.ts': 'Atlas skin',
  'web/src/map/skins/atlas/sprites.ts': 'Painted ornaments',
  'web/src/map/skins/city/index.ts': 'City skin',
  'web/src/map/skins/diagram.ts': 'Diagram skin',
  'web/src/routes/__root.tsx': 'Outer page',
}

/** What the scan cannot see. */
const last = {
  outside: [
    'sqlite | database | SQLite file | Holds everything Avarx knows, in one file.',
    'ai-programs | program | AI programs | Claude Code and others, which work through the tools.',
  ],
  links: [
    'web/src/api/client.ts > src/api/mod.rs | calls | Every request of the web app',
    'web/src/api/live.ts > src/api/events.rs | listens | What has changed',
    'src/db.rs > outside:sqlite | writes | Everything there is',
    'outside:ai-programs > src/mcp.rs | calls | Tools and skills over MCP',
    'outside:ai-programs > src/api/v1.rs | calls | The same tools over plain HTTP',
  ],
}

/** The one that is opened in the clip, because everything leans on it. */
export const opened = 'src/auth/caller.rs'
const sentence =
  'Says who is asking, a person or an AI, and what they may do. Every request becomes one first.'

function titleOf(path: string) {
  const [name = '', folder = ''] = path.split('/').reverse()
  const base = name.replace(/\.(test|spec)?\.?\w+$/, '')
  const words = (['mod', 'index'].includes(base) ? folder : base).replace(/[^a-z0-9]+/gi, ' ').trim()
  return words.charAt(0).toUpperCase() + words.slice(1)
}

/** What `map_write` takes, a region at a time, as an AI would send it. */
export function partsOf(paths: string[]) {
  const left = new Set(paths)
  const parts = Object.entries(regions).map(([key, { name, summary, files }]) => {
    const own = [...left].filter((path) => files.test(path))
    for (const path of own) left.delete(path)
    const lines = own.map((path) => {
      const about = path === opened ? sentence : `Belongs to “${name}”.`
      return `${path} | ${key} | ${titles[path] ?? titleOf(path)} | ${about}`
    })
    return { name, count: own.length, input: { regions: [`${key} | ${name} | ${summary}`], files: lines } }
  })
  return { parts, last }
}

/** What an AI drafts when somebody says "vibeplan the scanner for Python". */
export const plan = {
  title: 'Scan Python projects',
  text: `A map of a Python project has its files, but no names in them and no links between them. Afterwards it shows classes, functions and imports, like a Rust or TypeScript project does.

A link that cannot be resolved with certainty is left out, as everywhere in the scanner. Notebooks are not part of this.

- [ ] Add \`tree-sitter-python\` to \`Cargo.toml\`
- [ ] Read classes, functions and methods in a new \`src/scan/python.rs\`
- [ ] Resolve \`import a.b\` and \`from . import c\` to files in \`src/scan/resolve.rs\`
- [ ] Take what a file says about itself from its docstring, in \`src/scan/hints.rs\`
- [ ] Test it on a package with relative imports and an \`__init__.py\`
- [ ] Say in the README that Python is read

To decide:

- Should \`__all__\` say what is public? I would only look at a leading underscore first.`,
}
