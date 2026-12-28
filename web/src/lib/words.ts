/** `3 files`, `1 file`, `2,233 names`. */
export const plural = (count: number, one: string, many = `${one}s`) =>
  `${count.toLocaleString()} ${count === 1 ? one : many}`

/** `a`, `a and b`, `a, b and c`. */
export const listed = (words: string[]) =>
  words.length < 2 ? (words[0] ?? '') : `${words.slice(0, -1).join(', ')} and ${words.at(-1)}`

/** Whom something is from: the AI if it was one, and otherwise the person. */
export const by = (who: string | null, via: string) => via || who || 'Somebody'
