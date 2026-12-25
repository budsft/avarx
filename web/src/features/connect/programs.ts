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
