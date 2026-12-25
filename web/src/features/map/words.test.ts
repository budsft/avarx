import { expect, test } from 'vitest'
import { linkWords, sourceLink } from './words'

test('links between files are summed up', () => {
  expect(linkWords(['uses', 'uses', 'calls'])).toBe('uses ×2, calls')
})

test('a file leads to its source at the mapped commit', () => {
  const link = (repo: string) => sourceLink(repo, 'abc', 'web/src/$id.tsx', 7)
  expect(link('https://github.com/budsft/avarx')).toBe(
    'https://github.com/budsft/avarx/blob/abc/web/src/%24id.tsx#L7',
  )
  expect(link('https://gitlab.com/a/b')).toBe('https://gitlab.com/a/b/-/blob/abc/web/src/%24id.tsx#L7')
  expect(link('')).toBeNull()
  expect(sourceLink('https://github.com/a/b', '', 'outside:tmdb')).toBeNull()
})
