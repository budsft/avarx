import { expect, test } from 'vitest'
import { programs, ruleLoader, setup } from './programs'

test('every program gets the address and the token', () => {
  for (const { value } of programs) {
    const text = setup(value, 'https://avarx.test', 'avx_secret')
    expect(text).toContain('https://avarx.test/mcp')
    expect(text).toContain('Bearer avx_secret')
    if (value === 'opencode' || value === 'other') expect(() => JSON.parse(text) as unknown).not.toThrow()
  }
})

test('Claude Code loads the rules of the folder it starts in', () => {
  const hooks = JSON.parse(ruleLoader('claude', 'https://avarx.test', 'avx_secret')) as {
    hooks: { SessionStart: { hooks: { type: string; command: string }[] }[] }
  }
  const [hook] = hooks.hooks.SessionStart[0]!.hooks
  expect(hook!.type).toBe('command')
  expect(hook!.command).toContain("https://avarx.test/api/v1/rules -H 'Authorization: Bearer avx_secret'")
  expect(hook!.command).toContain('"folder=$CLAUDE_PROJECT_DIR"')
  expect(ruleLoader('codex', 'https://avarx.test', 'avx_secret')).not.toContain('avx_secret')
})
