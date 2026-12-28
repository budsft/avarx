import { Lexer, Marked, type Token, type Tokens } from 'marked'

export type { Token, Tokens }

/** `[[Deployment]]`, which leads to a page of the Varchive. */
export type PageToken = { type: 'page'; raw: string; name: string }
/** `@src/db.rs`, which may be a place on the map, and what follows it. */
export type PlaceToken = { type: 'place'; raw: string; spelled: string }

const marked = new Marked({
  extensions: [
    {
      name: 'page',
      level: 'inline',
      start: (text) => text.indexOf('[['),
      tokenizer(text): PageToken | undefined {
        const [raw, name] = /^\[\[([^\]\n]+)\]\]/.exec(text) ?? []
        return raw && name?.trim() ? { type: 'page', raw, name: name.trim() } : undefined
      },
    },
    {
      name: 'place',
      level: 'inline',
      // Not in the middle of a word, as in an address for mail.
      start(text) {
        const found = /(?:^|[^\p{L}\p{N}])@/u.exec(text)
        return found ? found.index + found[0].length - 1 : undefined
      },
      tokenizer(text): PlaceToken | undefined {
        const [raw] = /^@[^\s"',;<>|]+/.exec(text) ?? []
        return raw ? { type: 'place', raw, spelled: raw.slice(1) } : undefined
      },
    },
  ],
})

/** The parts of a text. HTML in it stays text, because nothing turns it into elements. */
export const parse = (text: string): Token[] => marked.lexer(text)

/** The parts of a line, in which nothing begins a list or a heading. */
export const parseLine = (text: string): Token[] => Lexer.lexInline(text, marked.defaults)

/**
 * Which place an `@` means: the longest spelling that is on the map, because
 * punctuation may follow it. The rest is given back as text.
 */
export function placeOf(spelled: string, places: readonly string[]): [key: string, rest: string] | null {
  let key = spelled
  while (key) {
    if (places.includes(key)) return [key, spelled.slice(key.length)]
    if (!/[.:)\]*_!?]$/.test(key)) return null
    key = key.slice(0, -1)
  }
  return null
}

/** Only addresses that lead somewhere, and no scripts. */
export const isSafeLink = (address: string) => /^(https?:|mailto:|\/(?!\/)|#)/i.test(address)

/**
 * How the next line of a list begins after this one: with nothing if the item
 * is empty, which ends the list, or null if it is no list.
 */
export function nextItem(line: string): string | null {
  const [, indent, marker, box = '', text] = /^(\s*)([-*+]|\d+[.)]) (\[[ xX]\] )?(.*)$/.exec(line) ?? []
  if (indent === undefined || marker === undefined) return null
  if (!text?.trim()) return ''
  const number = Number.parseInt(marker, 10)
  const next = Number.isNaN(number) ? marker : `${number + 1}${marker.at(-1)}`
  return `${indent}${next} ${box && '[ ] '}`
}
