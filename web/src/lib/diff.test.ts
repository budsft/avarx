import { expect, test } from 'vitest'
import { diffLines, shortened } from './diff'

const told = (before: string, after: string) =>
  diffLines(before, after).map(({ kind, text }) => `${{ same: ' ', old: '-', new: '+' }[kind]}${text}`)

test('a diff says what was taken out and what was put in', () => {
  expect(told('a\nb\nc', 'a\nc\nd')).toEqual([' a', '-b', ' c', '+d'])
  expect(told('Never push.', 'Push only when asked.')).toEqual(['-Never push.', '+Push only when asked.'])
  expect(told('same', 'same')).toEqual([' same'])
  // Both texts come out of it again.
  const [before, after] = ['x\na\nb\ny\na', 'a\nx\nb\nz\na\na']
  const lines = diffLines(before, after)
  expect(
    lines
      .filter(({ kind }) => kind !== 'new')
      .map(({ text }) => text)
      .join('\n'),
  ).toBe(before)
  expect(
    lines
      .filter(({ kind }) => kind !== 'old')
      .map(({ text }) => text)
      .join('\n'),
  ).toBe(after)
})

test('what is far from any change is left out', () => {
  const lines = Array.from({ length: 20 }, (_, index) => `line ${index}`)
  const parts = shortened(diffLines(lines.join('\n'), lines.with(10, 'new').join('\n')), 2)
  expect(parts.map((part) => (part.kind === 'gap' ? part.count : part.kind))).toEqual([
    8,
    'same',
    'same',
    'old',
    'new',
    'same',
    'same',
    7,
  ])
  expect(shortened(diffLines('a', 'a'))).toEqual([{ kind: 'same', text: 'a' }])
})
