import { expect, test } from 'vitest'
import type { MapPlace, MapRegion, MapView } from '~/api/types'
import { keyOf, MapModel, shortName } from './model'

const region = (id: number, key: string, x: number): MapRegion => ({
  id,
  key,
  name: key,
  summary: '',
  origin: 'ai',
  tone: 0,
  x,
  y: 0,
  r: 100,
})
const place = (id: number, key: string, region: number, x: number): MapPlace => ({
  id,
  key,
  name: key,
  title: '',
  summary: '',
  region,
  outside: false,
  language: 'rust',
  lines: 100,
  test: false,
  entry: false,
  state: 'described',
  x,
  y: 0,
  r: 20,
})

const view: MapView = {
  regions: [region(1, 'server', 0), region(2, 'app', 400)],
  places: [place(10, 'src/api.rs', 1, 0), place(11, 'src/db.rs', 1, 50), place(12, 'web/app.ts', 2, 400)],
  names: [
    [21, 20, 'Db::open', 'method', 9, 4, true, '', 3, 1, 3],
    [20, 11, 'Db', 'struct', 2, 5, true, '', 2, 0, 8],
    [22, 12, 'save', 'function', 1, 3, true, '', 0, 0, 5],
  ],
  links: [
    [10, 21, 'uses', '', false],
    [10, 20, 'uses', '', false],
    [22, 10, 'calls', 'POST /save', true],
    [21, 20, 'uses', '', false],
    [22, 99, 'uses', '', false],
  ],
}

test('names lead to their file, and links of names join the files', () => {
  const model = new MapModel(view)
  const [api, db, app] = model.places
  expect(db!.names.map((name) => [name.name, name.parent?.name, name.x])).toEqual([
    ['Db', undefined, 52],
    ['Db::open', 'Db', 53],
  ])
  // Two uses of the same file are one link, and one inside of a file is none.
  expect(model.links.map(({ from, to, details, told }) => [from.id, to.id, details.length, told])).toEqual([
    [10, 11, 2, false],
    [12, 10, 1, true],
  ])
  expect(api!.in).toEqual(app!.out)
  expect(model.bonds).toMatchObject([{ count: 1 }])
  expect(model.bounds).toEqual({ left: -100, top: -100, right: 500, bottom: 100 })
})

test('everything has an address that leads back to it', () => {
  const model = new MapModel(view)
  for (const key of ['region:app', 'src/db.rs', 'src/db.rs#Db::open']) {
    expect(keyOf(model.find(key)!)).toBe(key)
  }
  expect(model.find('src/gone.rs')).toBeNull()
  expect(['Db::open', 'Store.fill', 'main'].map(shortName)).toEqual(['open', 'fill', 'main'])
})
