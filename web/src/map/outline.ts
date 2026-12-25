/** The border around the places of a region, drawn as one soft shape. */

type Circle = { x: number; y: number; r: number }
export type Loop = { x: number; y: number }[]

/** The size of the squares in which the border is looked for. */
const CELL = 7

/**
 * Closed lines at a distance of `edge` around all circles. Where two of them
 * are close, the line runs from one to the other without a notch.
 */
export function outline(circles: Circle[], edge: number): Loop[] {
  if (!circles.length) return []
  const margin = edge + CELL * 3
  const left = Math.min(...circles.map(({ x, r }) => x - r)) - margin
  const top = Math.min(...circles.map(({ y, r }) => y - r)) - margin
  const right = Math.max(...circles.map(({ x, r }) => x + r)) + margin
  const bottom = Math.max(...circles.map(({ y, r }) => y + r)) + margin
  const columns = Math.ceil((right - left) / CELL) + 1
  const rows = Math.ceil((bottom - top) / CELL) + 1
  // A smooth minimum of the distances to all circles.
  const softness = edge * 0.62
  const field = new Float32Array(columns * rows)
  for (let row = 0; row < rows; row += 1) {
    for (let column = 0; column < columns; column += 1) {
      const [x, y] = [left + column * CELL, top + row * CELL]
      let sum = 0
      for (const circle of circles) {
        const distance = Math.hypot(circle.x - x, circle.y - y) - circle.r
        if (distance < edge * 4) sum += Math.exp(-distance / softness)
      }
      field[row * columns + column] = sum > 0 ? edge + softness * Math.log(sum) : -edge * 3
    }
  }
  return trace(field, columns, rows).map((loop) =>
    smooth(loop.map(({ x, y }) => ({ x: left + x * CELL, y: top + y * CELL }))),
  )
}

type Side = 'north' | 'south' | 'west' | 'east'

/**
 * How the border runs through a square, by which of its corners are inside.
 * The inside is always on the same hand, so that the parts join up.
 */
const WAYS: Record<number, [Side, Side][]> = {
  1: [['west', 'south']],
  2: [['south', 'east']],
  3: [['west', 'east']],
  4: [['east', 'north']],
  5: [
    ['west', 'north'],
    ['east', 'south'],
  ],
  6: [['south', 'north']],
  7: [['west', 'north']],
  8: [['north', 'west']],
  9: [['north', 'south']],
  10: [
    ['north', 'east'],
    ['south', 'west'],
  ],
  11: [['north', 'east']],
  12: [['east', 'west']],
  13: [['east', 'south']],
  14: [['south', 'west']],
}

/** Marching squares: the lines along which the field is zero. */
function trace(field: Float32Array, columns: number, rows: number): Loop[] {
  const at = (column: number, row: number) => field[row * columns + column]!
  // Every edge of the grid that the border crosses, and where.
  const next = new Map<number, number>()
  const points = new Map<number, { x: number; y: number }>()
  const across = (column: number, row: number) => (row * columns + column) * 2
  const down = (column: number, row: number) => (row * columns + column) * 2 + 1
  const crossing = (key: number) => {
    if (points.has(key)) return key
    const cell = key >> 1
    const [column, row] = [cell % columns, Math.floor(cell / columns)]
    const a = at(column, row)
    const isDown = key % 2 === 1
    const b = isDown ? at(column, row + 1) : at(column + 1, row)
    const part = a / (a - b)
    points.set(key, isDown ? { x: column, y: row + part } : { x: column + part, y: row })
    return key
  }
  for (let row = 0; row < rows - 1; row += 1) {
    for (let column = 0; column < columns - 1; column += 1) {
      const [a, b] = [at(column, row) > 0, at(column + 1, row) > 0]
      const [d, c] = [at(column, row + 1) > 0, at(column + 1, row + 1) > 0]
      const [north, south] = [across(column, row), across(column, row + 1)]
      const [west, east] = [down(column, row), down(column + 1, row)]
      const sides = { north, south, west, east }
      const shape = (a ? 8 : 0) + (b ? 4 : 0) + (c ? 2 : 0) + (d ? 1 : 0)
      for (const [from, to] of WAYS[shape] ?? []) next.set(crossing(sides[from]), crossing(sides[to]))
    }
  }
  const loops: Loop[] = []
  while (next.size) {
    const [start] = next.keys()
    const loop: Loop = []
    let key: number | undefined = start
    while (key !== undefined && next.has(key)) {
      loop.push(points.get(key)!)
      const following: number = next.get(key)!
      next.delete(key)
      key = following
    }
    if (loop.length > 8) loops.push(loop)
  }
  return loops
}

/** Takes the corners off, twice. */
function smooth(loop: Loop): Loop {
  let points = loop.filter((_, index) => index % 2 === 0)
  for (let round = 0; round < 2; round += 1) {
    points = points.flatMap((point, index) => {
      const next = points[(index + 1) % points.length]!
      return [
        { x: point.x * 0.75 + next.x * 0.25, y: point.y * 0.75 + next.y * 0.25 },
        { x: point.x * 0.25 + next.x * 0.75, y: point.y * 0.25 + next.y * 0.75 },
      ]
    })
  }
  return points
}
