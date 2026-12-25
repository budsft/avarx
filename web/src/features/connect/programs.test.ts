import { expect, test } from 'vitest'
import { programs, setup } from './programs'

test('every program gets the address and the token', () => {
  for (const { value } of programs) {
    const text = setup(value, 'https://avarx.test', 'avx_secret')
    expect(text).toContain('https://avarx.test/mcp')
    expect(text).toContain('Bearer avx_secret')
    if (value === 'opencode' || value === 'other') expect(() => JSON.parse(text) as unknown).not.toThrow()
  }
})
