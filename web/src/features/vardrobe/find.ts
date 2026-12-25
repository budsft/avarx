import type { PieceCard, PieceKind } from '~/api/types'

/** What somebody looks for. It is part of the address. */
export type Wanted = { kind?: PieceKind; tag?: string; project?: string; find?: string }

/** The project a piece is from. Without one any more, its name has to do. */
export const originOf = ({ project: [slug, name] }: PieceCard) => slug ?? name

export function fitting(pieces: PieceCard[], { kind, tag, project, find = '' }: Wanted) {
  const words = find.toLowerCase().split(/\s+/).filter(Boolean)
  // `7` and `No. 007` are a number, and not part of a name.
  const number = /^(?:no\.?\s*|#)?0*(\d+)$/i.exec(find.trim())?.[1]
  return pieces.filter((piece) => {
    if (kind && piece.kind !== kind) return false
    if (tag && !piece.tags.includes(tag)) return false
    if (project && originOf(piece) !== project) return false
    if (number) return piece.number === Number(number)
    const text = [piece.name, piece.summary, piece.kind, piece.project[1], ...piece.tags]
      .join(' ')
      .toLowerCase()
    return words.every((word) => text.includes(word))
  })
}

/** What pieces have in common, the most frequent first. */
export function counted<T>(values: T[]): { value: T; count: number }[] {
  const counts = new Map<T, number>()
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1)
  return [...counts].map(([value, count]) => ({ value, count })).sort((a, b) => b.count - a.count)
}
