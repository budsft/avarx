import { expect, test } from 'vitest'
import { isSafeLink, nextItem, parse, parseLine, placeOf, type Token, withSteps } from './markdown'

const inline = (text: string) => {
  const [first] = parse(text) as (Token & { tokens?: Token[] })[]
  return (first?.tokens ?? []).map(({ type, raw }) => [type, raw])
}

test('pages and places are found in a sentence, and not in code or mail', () => {
  expect(inline('See [[Going live]] and (@src/db.rs).')).toEqual([
    ['text', 'See '],
    ['page', '[[Going live]]'],
    ['text', ' and ('],
    ['place', '@src/db.rs).'],
  ])
  expect(inline('`[[no]] @no` or mail@example.org').map(([type]) => type)).toEqual([
    'codespan',
    'text',
    'link',
  ])
  expect(inline('**@src/db.rs** first').map(([type]) => type)).toEqual(['strong', 'text'])
})

test('a note stays a line, whatever it begins with', () => {
  expect(parseLine('- `src/db.rs`, see @src/api.rs').map(({ type, raw }) => [type, raw])).toEqual([
    ['text', '- '],
    ['codespan', '`src/db.rs`'],
    ['text', ', see '],
    ['place', '@src/api.rs'],
  ])
})

test('a place ends where the sentence goes on', () => {
  const places = ['src/db.rs', 'app/(shop)/page.tsx', 'src/db.rs#Db::open']
  expect(placeOf('src/db.rs).', places)).toEqual(['src/db.rs', ').'])
  expect(placeOf('src/db.rs#Db::open:', places)).toEqual(['src/db.rs#Db::open', ':'])
  expect(placeOf('app/(shop)/page.tsx', places)).toEqual(['app/(shop)/page.tsx', ''])
  expect(placeOf('tanstack/solid-router', places)).toBeNull()
})

test('steps carry their number into the list', () => {
  const body = 'Why\n\n- [ ] One\n  - [ ] Two'
  expect(
    withSteps(body, [
      { id: 7, line: 2 },
      { id: 9, line: 3 },
    ]),
  ).toBe('Why\n\n- [ ] ⟦7⟧One\n  - [ ] ⟦9⟧Two')
})

test('a link never runs a script', () => {
  for (const address of ['https://a.org', 'mailto:a@b.org', '/boat/varchive', '#top'])
    expect(isSafeLink(address)).toBe(true)
  // eslint-disable-next-line no-script-url
  for (const address of ['javascript:alert(1)', 'data:text/html,x', '//evil.org', ' javascript:x'])
    expect(isSafeLink(address)).toBe(false)
})

test('a list goes on with the next line, until an item is left empty', () => {
  expect(nextItem('- [x] Done')).toBe('- [ ] ')
  expect(nextItem('  * One')).toBe('  * ')
  expect(nextItem('9. Nine')).toBe('10. ')
  expect(nextItem('- [ ] ')).toBe('')
  expect(nextItem('Not a list')).toBeNull()
})
