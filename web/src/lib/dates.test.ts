import { expect, test } from 'vitest'
import { since } from './dates'

test('a moment is told by how long ago it was, and later by its date', () => {
  const now = new Date(2026, 11, 25, 12, 0).getTime()
  const ago = (minutes: number) => since(now - minutes * 60_000, now)
  expect(ago(0)).toBe('just now')
  expect(ago(-5)).toBe('just now')
  expect(ago(3)).toBe('3 minutes ago')
  expect(ago(130)).toBe('2 hours ago')
  expect(ago(60 * 24)).toBe('yesterday')
  expect(ago(60 * 24 * 20)).not.toContain('2026')
  expect(ago(60 * 24 * 400)).toContain('2025')
})
