/** Placeholder for the secret while no token has been created. */
export const NO_SECRET = 'YOUR_TOKEN'

export type Program = 'claude' | 'codex' | 'opencode' | 'other'

export const programs: readonly { value: Program; label: string; where: string }[] = [
  { value: 'claude', label: 'Claude Code', where: 'Paste this into a terminal.' },
  { value: 'codex', label: 'Codex', where: 'Add this to ~/.codex/config.toml.' },
  { value: 'opencode', label: 'OpenCode', where: 'Add this to ~/.config/opencode/opencode.json.' },
  { value: 'other', label: 'Another one', where: 'Most programs take this in their MCP settings.' },
]

/** What to paste so that a program finds this Avarx. */
export function setup(program: Program, address: string, secret: string): string {
  const url = `${address}/mcp`
  const headers = { Authorization: `Bearer ${secret}` }
  switch (program) {
    case 'claude':
      return `claude mcp add --scope user --transport http avarx ${url} --header "Authorization: Bearer ${secret}"`
    case 'codex':
      return `[mcp_servers.avarx]\nurl = "${url}"\nhttp_headers = { "Authorization" = "Bearer ${secret}" }`
    case 'opencode':
      return JSON.stringify({ mcp: { avarx: { type: 'remote', url, headers } } }, null, 2)
    case 'other':
      return JSON.stringify({ mcpServers: { avarx: { type: 'http', url, headers } } }, null, 2)
  }
}

/** Where each program reads what it should always know. */
export const alwaysRead: Record<Program, string> = {
  claude:
    'Add this to ~/.claude/settings.json. If there are hooks in it already, ask Claude Code to add this one.',
  codex: 'Add this line to ~/.codex/AGENTS.md.',
  opencode: 'Add this line to ~/.config/opencode/AGENTS.md.',
  other: 'Add this line to the instructions that it reads in every project.',
}

/**
 * What makes a program begin with the rules by itself. Claude Code can run a
 * command when a session starts. The others are told to ask for them.
 */
export function ruleLoader(program: Program, address: string, secret: string): string {
  if (program !== 'claude')
    return 'At the beginning of every session, call the tool `start` of the MCP server avarx with your folder and repository, and follow the rules it gives you.'
  const command = [
    `curl -sf -m 5 -G ${address}/api/v1/rules`,
    `-H 'Authorization: Bearer ${secret}'`,
    '--data-urlencode "folder=$CLAUDE_PROJECT_DIR"',
    '--data-urlencode "repo=$(git remote get-url origin 2>/dev/null)"',
    "|| echo 'The rules from Avarx could not be loaded.'",
  ].join(' ')
  return JSON.stringify({ hooks: { SessionStart: [{ hooks: [{ type: 'command', command }] }] } }, null, 2)
}
