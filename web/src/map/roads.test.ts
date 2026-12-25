import { expect, test } from 'vitest'
import { MapModel } from './model'
import { roads } from './roads'

test('roads join everything that is linked, without a circle', () => {
  const place = (id: number, x: number) => ({
    id,
    key: `${id}`,
    name: `${id}`,
    title: '',
    summary: '',
    region: 1,
    outside: false,
    language: 'rust',
    lines: 10,
    test: false,
    entry: false,
    state: 'described' as const,
    x,
    y: 0,
    r: 5,
  })
  const model = new MapModel({
    regions: [{ id: 1, key: 'a', name: 'A', summary: '', origin: 'ai', tone: 0, x: 0, y: 0, r: 300 }],
    places: [place(1, 0), place(2, 50), place(3, 100), place(4, 900)],
    names: [],
    links: [
      [1, 2, 'uses', '', false],
      [2, 3, 'uses', '', false],
      [1, 3, 'uses', '', false],
    ],
  })
  const joined = roads(model).map(({ from, to }) => `${from.id}-${to.id}`)
  // The long way round is left out, and nothing leads to what is not linked.
  expect(joined.sort()).toEqual(['1-2', '2-3'])
})
