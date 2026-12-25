import { expect, test } from 'vitest'
import type { Advice } from '~/api/types'
import { isAbout, flagsOf } from './weights'

const piece = (weight: Advice['weight'], places: string[], state: Advice['state'] = 'open'): Advice => ({
  number: 1,
  weight,
  title: '',
  body: '',
  places: places.map((key) => ({ key, title: key })),
  mentions: { pages: [], places: [] },
  state,
  note: '',
  createdAt: 0,
  who: null,
  via: '',
  updatedAt: 0,
  updatedBy: [null, ''],
})

test('files are marked by what matters most about them, and only while there is something to do', () => {
  const flags = flagsOf([
    piece('fix', ['src/db.rs#Db::open']),
    piece('improve', ['src/db.rs', 'src/state.rs']),
    piece('know', ['src/error.rs']),
    piece('fix', ['src/old.rs'], 'done'),
  ])
  expect([...flags]).toEqual([
    ['src/db.rs', 'fix'],
    ['src/state.rs', 'improve'],
  ])
})

test('advice on something in a file is about the file', () => {
  expect(isAbout(piece('fix', ['src/db.rs#Db']), 'src/db.rs')).toBe(true)
  expect(isAbout(piece('fix', ['src/db.rs.md']), 'src/db.rs')).toBe(false)
})
