import { expect, test } from 'vitest'
import type { PieceCard } from '~/api/types'
import { counted, fitting } from './find'

const piece = (number: number, name: string, part: Partial<PieceCard> = {}): PieceCard => ({
  number,
  name,
  kind: 'button',
  summary: '',
  tags: [],
  stage: 'light',
  runs: true,
  hasPicture: false,
  project: ['boat', 'Boat'],
  sourcePath: '',
  uses: 0,
  updatedAt: 0,
  who: null,
  via: '',
  ...part,
})

const pieces = [
  piece(1, 'Ghost button', { tags: ['ghost', 'dark'] }),
  piece(12, 'Search palette', { kind: 'dialog', summary: 'Finds anything.', tags: ['dark'] }),
  piece(21, 'Dial', { kind: 'input', project: [null, 'Tram'] }),
]
const numbers = (wanted: Parameters<typeof fitting>[1]) => fitting(pieces, wanted).map(({ number }) => number)

test('pieces are found by words, number, section, tag and project', () => {
  expect(numbers({ find: 'DARK find' })).toEqual([12])
  expect(numbers({ find: 'tram' })).toEqual([21])
  expect(numbers({ find: '1' })).toEqual([1])
  expect(numbers({ find: 'No. 012' })).toEqual([12])
  expect(numbers({ tag: 'dark', kind: 'button' })).toEqual([1])
  expect(numbers({ project: 'Tram' })).toEqual([21])
  expect(numbers({})).toHaveLength(3)
})

test('tags are listed by how often they are used', () => {
  expect(counted(pieces.flatMap(({ tags }) => tags))).toEqual([
    { value: 'dark', count: 2 },
    { value: 'ghost', count: 1 },
  ])
})
