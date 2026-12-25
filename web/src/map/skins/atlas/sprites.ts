import { CanvasTexture, LinearFilter, LinearMipmapLinearFilter } from 'three'
import { seeded } from '../../random'
import type { Prop } from './biomes'

/** Every drawing has a square of this size. It stands on the lower edge. */
const CELL = 160
const COLUMNS = 12
const INK = '#17100b'
/** Where the feet of a drawing are, from the top. */
const FLOOR = CELL * 0.88

type Pen = CanvasRenderingContext2D
type Draw = (pen: Pen, random: () => number) => void

export type Sprites = {
  texture: CanvasTexture
  /** The squares of each kind, as left, top, width and height from 0 to 1. */
  cells: Record<Prop | 'tower' | 'keep' | 'houses', [number, number, number, number][]>
}

const between = (random: () => number, low: number, high: number) => low + (high - low) * random()

/** A soft shadow on the ground, falling to the right. */
function shadow(pen: Pen, x: number, width: number, strength = 0.5) {
  pen.save()
  pen.translate(x + width * 0.24, FLOOR - 1)
  pen.scale(1, 0.24)
  const soft = pen.createRadialGradient(0, 0, 1, 0, 0, width)
  soft.addColorStop(0, `rgb(8 5 3 / ${strength})`)
  soft.addColorStop(0.55, `rgb(8 5 3 / ${strength * 0.55})`)
  soft.addColorStop(1, 'rgb(8 5 3 / 0)')
  pen.fillStyle = soft
  pen.fillRect(-width, -width, width * 2, width * 2)
  pen.restore()
}

function path(pen: Pen, points: [number, number][], close = true) {
  pen.beginPath()
  points.forEach(([x, y], index) => (index ? pen.lineTo(x, y) : pen.moveTo(x, y)))
  if (close) pen.closePath()
}

/** A line from one point to another that is not quite straight. */
function rough(
  random: () => number,
  from: [number, number],
  to: [number, number],
  steps: number,
  off: number,
) {
  const points: [number, number][] = [from]
  for (let step = 1; step < steps; step += 1) {
    const part = step / steps
    points.push([
      from[0] + (to[0] - from[0]) * part + between(random, -off, off),
      from[1] + (to[1] - from[1]) * part + between(random, -off, off) * 0.7,
    ])
  }
  points.push(to)
  return points
}

/** Mountains: a lit side, a dark side with strokes along the slope, and snow. */
function mountain(colors: { lit: string; dark: string; cap?: string; stroke: string }, tall: number): Draw {
  return (pen, random) => {
    shadow(pen, CELL / 2, 66)
    const count = random() < 0.45 ? 1 : 2
    const tops = Array.from({ length: count }, (_, index) => {
      const middle = count === 1 ? CELL / 2 : index === 0 ? CELL * 0.62 : CELL * 0.4
      return {
        x: middle + between(random, -6, 6),
        y: FLOOR - tall * (index === count - 1 ? 1 : 0.68) * between(random, 0.88, 1.06),
      }
    })
    for (const top of tops) {
      const wide = (FLOOR - top.y) * between(random, 0.6, 0.74)
      const left: [number, number] = [Math.max(6, top.x - wide), FLOOR]
      const right: [number, number] = [Math.min(CELL - 6, top.x + wide), FLOOR]
      const summit: [number, number] = [top.x, top.y]
      const up = rough(random, left, summit, 6, 5)
      const down = rough(random, summit, right, 6, 5)
      const ridge = rough(random, summit, [top.x + between(random, -4, 14), FLOOR], 7, 6)
      path(pen, [...up, ...down.slice(1)])
      pen.fillStyle = colors.lit
      pen.fill()
      path(pen, [...ridge, ...[...down].reverse()])
      pen.fillStyle = colors.dark
      pen.fill()
      // Strokes down the dark side, and a few on the other.
      pen.lineCap = 'round'
      for (let stroke = 0; stroke < 20; stroke += 1) {
        const part = between(random, 0.12, 0.96)
        const y = top.y + (FLOOR - top.y) * part
        const dark = stroke < 14
        const reach = (right[0] - top.x) * part
        const x = dark
          ? top.x + 6 + between(random, 0, reach * 0.86)
          : top.x - between(random, 0.1, 0.8) * (top.x - left[0]) * part
        const length = between(random, 7, 20)
        pen.strokeStyle = colors.stroke
        pen.globalAlpha = dark ? 0.62 : 0.3
        pen.lineWidth = between(random, 1.2, 2.4)
        pen.beginPath()
        pen.moveTo(x, y)
        pen.lineTo(x + (dark ? length * 0.62 : -length * 0.55), Math.min(FLOOR, y + length))
        pen.stroke()
      }
      pen.globalAlpha = 1
      if (colors.cap) {
        const deep = (FLOOR - top.y) * between(random, 0.26, 0.38)
        const teeth: [number, number][] = []
        for (let tooth = 0; tooth <= 7; tooth += 1) {
          const part = tooth / 7
          teeth.push([
            top.x - deep * 0.68 + deep * 1.36 * part,
            top.y +
              deep *
                (tooth % 2 ? 0.62 : 1.08) *
                between(random, 0.85, 1.1) *
                (1 - Math.abs(part - 0.5) * 0.22),
          ])
        }
        pen.save()
        path(pen, [...up, ...down.slice(1)])
        pen.clip()
        path(pen, [[top.x, top.y - 4], ...[...teeth].reverse()])
        pen.fillStyle = colors.cap
        pen.fill()
        pen.restore()
      }
      path(pen, [...up, ...down.slice(1)], false)
      pen.strokeStyle = INK
      pen.lineWidth = 3
      pen.lineJoin = 'round'
      pen.stroke()
    }
  }
}

const mesa: Draw = (pen, random) => {
  shadow(pen, CELL / 2, 64)
  const [top, wide, foot] = [
    FLOOR - between(random, 40, 56),
    between(random, 30, 42),
    between(random, 52, 64),
  ]
  const middle = CELL / 2
  const left = rough(random, [middle - foot, FLOOR], [middle - wide, top], 5, 4)
  const right = rough(random, [middle + wide, top + 2], [middle + foot, FLOOR], 5, 4)
  path(pen, [...left, ...right])
  pen.fillStyle = '#a5714a'
  pen.fill()
  pen.save()
  pen.clip()
  pen.fillStyle = 'rgb(58 30 20 / 0.55)'
  path(pen, [
    [middle + wide * 0.2, top],
    [CELL, top],
    [CELL, FLOOR],
    [middle + foot * 0.12, FLOOR],
  ])
  pen.fill()
  // Layers of stone.
  for (let layer = 0; layer < 4; layer += 1) {
    const y = top + 9 + layer * ((FLOOR - top) / 4.4)
    path(pen, rough(random, [0, y], [CELL, y + 2], 9, 2.4), false)
    pen.strokeStyle = layer % 2 ? 'rgb(66 34 22 / 0.6)' : 'rgb(226 176 128 / 0.45)'
    pen.lineWidth = between(random, 2, 4)
    pen.stroke()
  }
  pen.restore()
  path(pen, [...left, ...right], false)
  pen.strokeStyle = INK
  pen.lineWidth = 3
  pen.lineJoin = 'round'
  pen.stroke()
}

/** Firs: a stack of skirts, lit from the left. */
function fir(lit: string, dark: string, snow = false): Draw {
  return (pen, random) => {
    const [x, tall] = [CELL / 2 + between(random, -4, 4), between(random, 92, 122)]
    shadow(pen, x, 34)
    pen.fillStyle = '#2a1c13'
    pen.fillRect(x - 4, FLOOR - 14, 8, 14)
    const skirts = 5
    for (let skirt = 0; skirt < skirts; skirt += 1) {
      const part = skirt / skirts
      const y = FLOOR - 10 - tall * part * 0.82
      const wide = (1 - part * 0.86) * 31 * between(random, 0.9, 1.08)
      const top = y - tall * 0.36
      const edge: [number, number][] = [[x, top]]
      const teeth = 5
      for (let tooth = 0; tooth <= teeth; tooth += 1) {
        const across = x + wide - (2 * wide * tooth) / teeth
        edge.push([across, y + (tooth % 2 ? -5 : 3) + between(random, -2, 2)])
      }
      path(pen, edge)
      pen.fillStyle = lit
      pen.fill()
      pen.save()
      pen.clip()
      path(pen, [
        [x + 1, top - 4],
        [x + wide + 6, y + 8],
        [x - wide * 0.12, y + 8],
      ])
      pen.fillStyle = dark
      pen.fill()
      if (snow) {
        path(pen, [
          [x, top - 2],
          [x + 3, top + tall * 0.13],
          [x - wide * 0.72, y - 1],
          [x - wide - 4, y + 2],
        ])
        pen.fillStyle = 'rgb(222 232 240 / 0.9)'
        pen.fill()
      }
      pen.restore()
      path(pen, edge)
      pen.strokeStyle = INK
      pen.lineWidth = 2.6
      pen.lineJoin = 'round'
      pen.stroke()
    }
  }
}

/** Round trees: a cloud of leaves with a lit and a dark side. */
function round(lit: string, middle: string, dark: string, size = 1): Draw {
  return (pen, random) => {
    const [x, y] = [CELL / 2 + between(random, -5, 5), FLOOR - 50 * size]
    shadow(pen, x, 42 * size)
    pen.strokeStyle = '#2a1c13'
    pen.lineWidth = 8 * size
    pen.lineCap = 'round'
    pen.beginPath()
    pen.moveTo(x, FLOOR - 1)
    pen.lineTo(x + between(random, -3, 3), y + 6)
    pen.stroke()
    const puffs = Array.from({ length: 7 }, (_, index) => {
      const angle = (index / 7) * Math.PI * 2 + between(random, -0.3, 0.3)
      const far = index === 0 ? 0 : between(random, 15, 22) * size
      return {
        x: x + Math.cos(angle) * far * 1.2,
        y: y + Math.sin(angle) * far * 0.82,
        r: between(random, 15, 21) * size,
      }
    })
    const cloud = (grow: number, dx = 0, dy = 0) => {
      pen.beginPath()
      for (const puff of puffs) {
        pen.moveTo(puff.x + dx + puff.r + grow, puff.y + dy)
        pen.arc(puff.x + dx, puff.y + dy, Math.max(1, puff.r + grow), 0, Math.PI * 2)
      }
    }
    cloud(2.6)
    pen.fillStyle = INK
    pen.fill()
    cloud(0)
    pen.fillStyle = dark
    pen.fill()
    pen.save()
    pen.clip()
    cloud(-2, -5 * size, -6 * size)
    pen.fillStyle = middle
    pen.fill()
    cloud(-8 * size, -9 * size, -10 * size)
    pen.fillStyle = lit
    pen.fill()
    // Leaves, as short curved strokes.
    pen.lineWidth = 1.8
    for (let leaf = 0; leaf < 22; leaf += 1) {
      const [lx, ly] = [x + between(random, -38, 38) * size, y + between(random, -30, 28) * size]
      pen.strokeStyle = lx + ly * 0.6 < x + y * 0.6 ? shadeOf(dark, 0.55) : shadeOf(INK, 0.45)
      pen.beginPath()
      pen.arc(lx, ly, between(random, 3, 5.5) * size, between(random, 0, 2), between(random, 2.4, 4))
      pen.stroke()
    }
    pen.restore()
  }
}

const shadeOf = (color: string, alpha: number) =>
  `${color}${Math.round(alpha * 255)
    .toString(16)
    .padStart(2, '0')}`

const palm: Draw = (pen, random) => {
  const [x, lean, tall] = [CELL / 2, between(random, -16, 16), between(random, 74, 96)]
  shadow(pen, x, 34)
  const top: [number, number] = [x + lean, FLOOR - tall]
  pen.lineCap = 'round'
  for (const [color, width] of [
    [INK, 9.5],
    ['#7b5a3a', 5],
  ] as const) {
    pen.strokeStyle = color
    pen.lineWidth = width
    pen.beginPath()
    pen.moveTo(x, FLOOR - 1)
    pen.quadraticCurveTo(x - lean * 0.4, FLOOR - tall * 0.5, ...top)
    pen.stroke()
  }
  for (let frond = 0; frond < 8; frond += 1) {
    const angle = -Math.PI * 1.08 + (frond / 7) * Math.PI * 1.16 + between(random, -0.1, 0.1)
    const reach = between(random, 32, 42)
    const end: [number, number] = [
      top[0] + Math.cos(angle) * reach,
      top[1] + Math.sin(angle) * reach * 0.62 + 17,
    ]
    const bend: [number, number] = [
      top[0] + Math.cos(angle) * reach * 0.62,
      top[1] + Math.sin(angle) * reach * 0.9 - 9,
    ]
    pen.beginPath()
    pen.moveTo(...top)
    pen.quadraticCurveTo(...bend, ...end)
    pen.quadraticCurveTo(bend[0], bend[1] + 12, ...top)
    pen.fillStyle = Math.cos(angle) < 0.1 ? '#6f8a4c' : '#3f5a35'
    pen.fill()
    pen.strokeStyle = INK
    pen.lineWidth = 2
    pen.stroke()
  }
}

/** Bare trees and thorns: branches that split until they are thin. */
function branches(color: string, glow?: string, curl = 0): Draw {
  return (pen, random) => {
    const x = CELL / 2
    shadow(pen, x, 28, 0.32)
    const all: { from: [number, number]; to: [number, number]; width: number }[] = []
    const grow = (from: [number, number], angle: number, length: number, width: number, depth: number) => {
      const to: [number, number] = [from[0] + Math.cos(angle) * length, from[1] + Math.sin(angle) * length]
      all.push({ from, to, width })
      if (depth === 0) return
      const count = random() < 0.35 ? 3 : 2
      for (let index = 0; index < count; index += 1) {
        const turn =
          (index - (count - 1) / 2) * between(random, 0.62, 0.95) + between(random, -0.2, 0.2) + curl * 0.35
        grow(to, angle + turn, length * between(random, 0.62, 0.8), width * 0.62, depth - 1)
      }
    }
    grow([x, FLOOR], -Math.PI / 2 + between(random, -0.16, 0.16), between(random, 28, 36), 9, 4)
    pen.lineCap = 'round'
    for (const [paint, more] of [
      [INK, 3.4],
      [color, 0],
    ] as const) {
      pen.strokeStyle = paint
      for (const { from, to, width } of all) {
        pen.lineWidth = width + more
        pen.beginPath()
        pen.moveTo(...from)
        pen.quadraticCurveTo((from[0] + to[0]) / 2 + curl * 9, (from[1] + to[1]) / 2, ...to)
        pen.stroke()
      }
    }
    if (glow) {
      pen.fillStyle = glow
      for (const { to, width } of all) {
        if (width > 2.4 || random() < 0.4) continue
        pen.beginPath()
        pen.arc(...to, between(random, 2, 3.8), 0, Math.PI * 2)
        pen.fill()
      }
    }
  }
}

const dune: Draw = (pen, random) => {
  const [wide, tall] = [between(random, 56, 72), between(random, 22, 32)]
  const x = CELL / 2
  const crest = x + between(random, -14, 18)
  pen.beginPath()
  pen.moveTo(x - wide, FLOOR)
  pen.quadraticCurveTo(x - wide * 0.3, FLOOR - tall * 1.1, crest, FLOOR - tall)
  pen.quadraticCurveTo(x + wide * 0.52, FLOOR - tall * 0.7, x + wide, FLOOR)
  pen.closePath()
  const sand = pen.createLinearGradient(x - wide, 0, x + wide, 0)
  sand.addColorStop(0, '#d8b77f')
  sand.addColorStop(0.55, '#c39a62')
  sand.addColorStop(1, '#8c683f')
  pen.fillStyle = sand
  pen.fill()
  pen.save()
  pen.clip()
  pen.beginPath()
  pen.moveTo(crest, FLOOR - tall)
  pen.quadraticCurveTo(crest + 16, FLOOR - tall * 0.42, crest - 12, FLOOR + 4)
  pen.lineTo(x + wide, FLOOR + 4)
  pen.lineTo(x + wide, FLOOR - tall)
  pen.closePath()
  pen.fillStyle = 'rgb(74 47 26 / 0.45)'
  pen.fill()
  pen.restore()
  pen.strokeStyle = 'rgb(60 38 22 / 0.75)'
  pen.lineWidth = 2.4
  pen.lineCap = 'round'
  pen.beginPath()
  pen.moveTo(x - wide, FLOOR)
  pen.quadraticCurveTo(x - wide * 0.3, FLOOR - tall * 1.1, crest, FLOOR - tall)
  pen.quadraticCurveTo(x + wide * 0.52, FLOOR - tall * 0.7, x + wide, FLOOR)
  pen.stroke()
  for (let ripple = 0; ripple < 3; ripple += 1) {
    const y = FLOOR - 6 - ripple * 7
    pen.lineWidth = 1.4
    pen.globalAlpha = 0.5
    pen.beginPath()
    pen.moveTo(x - wide * 0.72 + ripple * 14, y)
    pen.quadraticCurveTo(x - wide * 0.3, y - 6, x - 6 + ripple * 3, y - 2)
    pen.stroke()
  }
  pen.globalAlpha = 1
}

/** Stones, ice and crystals: pieces with flat sides. */
function stones(colors: [string, string, string], sharp: boolean): Draw {
  return (pen, random) => {
    shadow(pen, CELL / 2, 36, 0.36)
    const count = sharp ? 4 : 3
    const pieces = Array.from({ length: count }, (_, index) => ({
      x: CELL / 2 + (index - (count - 1) / 2) * between(random, 15, 21),
      wide: between(random, 9, 14) * (sharp ? 0.8 : 1.25),
      tall: between(random, sharp ? 34 : 13, sharp ? 74 : 26) * (index === 1 ? 1.15 : 0.85),
      lean: between(random, -9, 9) * (sharp ? 1.6 : 0.6),
    })).sort((a, b) => b.tall - a.tall)
    for (const { x, wide, tall, lean } of pieces) {
      const top = FLOOR - tall
      const shape: [number, number][] = sharp
        ? [
            [x - wide, FLOOR - 3],
            [x - wide * 0.85 + lean * 0.7, top + tall * 0.24],
            [x + lean, top],
            [x + wide * 0.8 + lean * 0.7, top + tall * 0.3],
            [x + wide, FLOOR - 2],
          ]
        : [
            [x - wide, FLOOR - 2],
            [x - wide * 0.8, top + tall * 0.35],
            [x - wide * 0.1 + lean, top],
            [x + wide * 0.75, top + tall * 0.24],
            [x + wide * 1.05, FLOOR - 2],
          ]
      path(pen, shape)
      pen.fillStyle = colors[1]
      pen.fill()
      pen.save()
      pen.clip()
      path(pen, [shape[0]!, shape[1]!, shape[2]!, [x + lean * 0.4 - wide * 0.1, FLOOR]])
      pen.fillStyle = colors[0]
      pen.fill()
      path(pen, [shape[2]!, shape[3]!, shape[4]!, [x + wide * 0.42, FLOOR]])
      pen.fillStyle = colors[2]
      pen.fill()
      pen.restore()
      path(pen, shape)
      pen.strokeStyle = INK
      pen.lineWidth = 2.6
      pen.lineJoin = 'round'
      pen.stroke()
    }
  }
}

/** Grass and reeds: blades from one spot. */
function blades(colors: string[], tall: number, heads?: string): Draw {
  return (pen, random) => {
    shadow(pen, CELL / 2, 24, 0.25)
    pen.lineCap = 'round'
    const count = heads ? 11 : 13
    for (let blade = 0; blade < count; blade += 1) {
      const lean = (blade / (count - 1) - 0.5) * 2
      const x = CELL / 2 + lean * between(random, 12, 20)
      const high = tall * between(random, 0.6, 1.05) * (1 - Math.abs(lean) * 0.32)
      const end: [number, number] = [x + lean * between(random, 9, 20), FLOOR - high]
      for (const [paint, width] of [
        [INK, 5.4],
        [colors[blade % colors.length]!, 2.9],
      ] as const) {
        pen.strokeStyle = paint
        pen.lineWidth = width
        pen.beginPath()
        pen.moveTo(x, FLOOR)
        pen.quadraticCurveTo(x, FLOOR - high * 0.6, ...end)
        pen.stroke()
      }
      if (heads && blade % 2) {
        pen.save()
        pen.translate(...end)
        pen.rotate(lean * 0.3)
        pen.fillStyle = INK
        pen.beginPath()
        pen.ellipse(0, -1, 4.6, 11, 0, 0, Math.PI * 2)
        pen.fill()
        pen.fillStyle = heads
        pen.beginPath()
        pen.ellipse(0, -1, 2.8, 9, 0, 0, Math.PI * 2)
        pen.fill()
        pen.restore()
      }
    }
  }
}

const caps: Draw = (pen, random) => {
  shadow(pen, CELL / 2, 34)
  for (const [dx, size] of [
    [-22, 0.72],
    [20, 0.6],
    [0, 1.1],
  ] as const) {
    const [x, tall] = [CELL / 2 + dx, 46 * size * between(random, 0.9, 1.15)]
    pen.fillStyle = INK
    pen.fillRect(x - 6 * size, FLOOR - tall, 12 * size, tall)
    pen.fillStyle = '#b9a6a8'
    pen.fillRect(x - 3.6 * size, FLOOR - tall, 7.2 * size, tall - 2)
    pen.beginPath()
    pen.ellipse(x, FLOOR - tall, 24 * size, 21 * size, 0, Math.PI, 0)
    pen.quadraticCurveTo(x, FLOOR - tall + 9 * size, x - 24 * size, FLOOR - tall)
    pen.fillStyle = '#8f2f5c'
    pen.fill()
    pen.strokeStyle = INK
    pen.lineWidth = 2.6
    pen.stroke()
    pen.fillStyle = '#ff9ccb'
    for (let spot = 0; spot < 5; spot += 1) {
      pen.beginPath()
      pen.arc(
        x + between(random, -15, 15) * size,
        FLOOR - tall - between(random, 3, 13) * size,
        between(random, 1.8, 3.4) * size,
        0,
        Math.PI * 2,
      )
      pen.fill()
    }
  }
}

const ruin: Draw = (pen, random) => {
  shadow(pen, CELL / 2, 52)
  const stone = ['#c2b194', '#8f7f66']
  for (let column = 0; column < 4; column += 1) {
    const [x, tall] = [CELL * 0.24 + column * 27, between(random, 26, 74)]
    path(pen, [
      [x - 7, FLOOR],
      [x - 6, FLOOR - tall],
      [x - 1, FLOOR - tall - 5],
      [x + 4, FLOOR - tall + 2],
      [x + 7, FLOOR - tall + 5],
      [x + 7, FLOOR],
    ])
    pen.fillStyle = stone[0]!
    pen.fill()
    pen.fillStyle = stone[1]!
    pen.fillRect(x + 1, FLOOR - tall + 5, 6, tall - 5)
    pen.strokeStyle = INK
    pen.lineWidth = 2.6
    pen.stroke()
    if (tall > 58) {
      pen.fillStyle = stone[0]!
      pen.fillRect(x - 11, FLOOR - tall - 11, 22, 8)
      pen.strokeRect(x - 11, FLOOR - tall - 11, 22, 8)
    }
  }
}

function wall(
  pen: Pen,
  x: number,
  top: number,
  wide: number,
  bottom: number,
  light = '#a99b84',
  dark = '#5f5446',
) {
  pen.fillStyle = light
  pen.fillRect(x - wide / 2, top, wide, bottom - top)
  pen.fillStyle = dark
  pen.fillRect(x + wide * 0.08, top, wide * 0.42, bottom - top)
  pen.strokeStyle = INK
  pen.lineWidth = 3
  pen.strokeRect(x - wide / 2, top, wide, bottom - top)
}

function battlement(pen: Pen, x: number, top: number, wide: number, teeth: number) {
  const step = wide / (teeth * 2 - 1)
  pen.fillStyle = '#a99b84'
  pen.strokeStyle = INK
  pen.lineWidth = 2.6
  for (let tooth = 0; tooth < teeth; tooth += 1) {
    const left = x - wide / 2 + tooth * step * 2
    pen.fillRect(left, top - 8, step, 9)
    pen.strokeRect(left, top - 8, step, 9)
  }
}

function roof(pen: Pen, x: number, base: number, wide: number, tall: number) {
  path(pen, [
    [x - wide / 2, base],
    [x, base - tall],
    [x + wide / 2, base],
  ])
  pen.fillStyle = '#7d3b2b'
  pen.fill()
  path(pen, [
    [x, base - tall],
    [x + wide / 2, base],
    [x + wide * 0.04, base],
  ])
  pen.fillStyle = '#4a2119'
  pen.fill()
  path(pen, [
    [x - wide / 2, base],
    [x, base - tall],
    [x + wide / 2, base],
  ])
  pen.strokeStyle = INK
  pen.lineWidth = 3
  pen.lineJoin = 'round'
  pen.stroke()
}

/** A light in the dark: where the program begins. */
const tower: Draw = (pen) => {
  const x = CELL / 2
  shadow(pen, x, 44, 0.55)
  path(pen, [
    [x - 21, FLOOR],
    [x - 14, FLOOR - 78],
    [x + 14, FLOOR - 78],
    [x + 21, FLOOR],
  ])
  pen.fillStyle = '#a99b84'
  pen.fill()
  path(pen, [
    [x + 1, FLOOR],
    [x + 1, FLOOR - 78],
    [x + 14, FLOOR - 78],
    [x + 21, FLOOR],
  ])
  pen.fillStyle = '#5f5446'
  pen.fill()
  path(pen, [
    [x - 21, FLOOR],
    [x - 14, FLOOR - 78],
    [x + 14, FLOOR - 78],
    [x + 21, FLOOR],
  ])
  pen.strokeStyle = INK
  pen.lineWidth = 3
  pen.stroke()
  pen.fillStyle = '#ffd68a'
  for (const y of [28, 52]) pen.fillRect(x - 3, FLOOR - y, 5, 10)
  wall(pen, x, FLOOR - 90, 40, FLOOR - 77)
  battlement(pen, x, FLOOR - 90, 40, 4)
  const fire = pen.createRadialGradient(x, FLOOR - 106, 1, x, FLOOR - 106, 22)
  fire.addColorStop(0, '#fff6d8')
  fire.addColorStop(0.35, '#ffc25c')
  fire.addColorStop(1, 'rgb(255 120 30 / 0)')
  pen.fillStyle = fire
  pen.fillRect(x - 24, FLOOR - 130, 48, 48)
  path(pen, [
    [x - 8, FLOOR - 97],
    [x - 6, FLOOR - 112],
    [x - 1, FLOOR - 107],
    [x + 1, FLOOR - 122],
    [x + 6, FLOOR - 109],
    [x + 8, FLOOR - 97],
  ])
  pen.fillStyle = '#ffe3a1'
  pen.fill()
}

/** What everything else leans on. */
const keep: Draw = (pen) => {
  const x = CELL / 2
  shadow(pen, x, 72, 0.55)
  wall(pen, x, FLOOR - 82, 44, FLOOR)
  battlement(pen, x, FLOOR - 82, 44, 4)
  wall(pen, x + 9, FLOOR - 108, 18, FLOOR - 80)
  roof(pen, x + 9, FLOOR - 107, 27, 26)
  wall(pen, x, FLOOR - 40, 112, FLOOR)
  battlement(pen, x, FLOOR - 40, 112, 8)
  for (const side of [-1, 1]) {
    wall(pen, x + side * 56, FLOOR - 60, 26, FLOOR)
    roof(pen, x + side * 56, FLOOR - 59, 36, 28)
  }
  pen.beginPath()
  pen.moveTo(x - 10, FLOOR)
  pen.lineTo(x - 10, FLOOR - 16)
  pen.arc(x, FLOOR - 16, 10, Math.PI, 0)
  pen.lineTo(x + 10, FLOOR)
  pen.fillStyle = '#ffce7a'
  pen.fill()
  pen.strokeStyle = INK
  pen.lineWidth = 3
  pen.stroke()
  pen.fillStyle = '#ffd68a'
  for (const [dx, dy] of [
    [-10, 60],
    [8, 60],
    [-56, 34],
    [56, 34],
    [9, 94],
  ])
    pen.fillRect(x + dx! - 2.5, FLOOR - dy!, 5, 9)
}

const houses: Draw = (pen, random) => {
  shadow(pen, CELL / 2, 56, 0.45)
  for (const [dx, size] of [
    [-26, 0.8],
    [27, 0.74],
    [0, 1],
  ] as const) {
    const [x, wide, tall] = [CELL / 2 + dx, 34 * size, 24 * size]
    wall(pen, x, FLOOR - tall, wide, FLOOR, '#c0a982', '#7a664a')
    roof(pen, x, FLOOR - tall + 2, wide + 12 * size, 24 * size)
    pen.fillStyle = random() < 0.8 ? '#ffd68a' : '#2b2119'
    pen.fillRect(x - 3, FLOOR - tall * 0.62, 6 * size + 1, 8 * size)
  }
}

const drawings: Record<keyof Sprites['cells'], [Draw, number]> = {
  peak: [mountain({ lit: '#9aa6b4', dark: '#4b5667', cap: '#eef3f7', stroke: '#1d242d' }, 104), 5],
  crag: [mountain({ lit: '#7d7b84', dark: '#37363f', stroke: '#121116' }, 88), 5],
  mesa: [mesa, 4],
  fir: [fir('#4d6b45', '#263c2c'), 4],
  snowfir: [fir('#4f6c66', '#28403f', true), 4],
  oak: [round('#93a35a', '#6c8145', '#3f5531'), 4],
  maple: [round('#d9794a', '#a8412f', '#642320'), 5],
  jungle: [round('#5f9468', '#3c6f52', '#1f4438', 1.06), 4],
  palm: [palm, 3],
  bare: [branches('#7d6a58'), 4],
  thorn: [branches('#5b2b45', '#ff5fa2', 1), 5],
  dune: [dune, 4],
  rock: [stones(['#a39a8c', '#7a7166', '#4a443d'], false), 3],
  ice: [stones(['#e6f1f8', '#a9c4d6', '#6a8ba4'], true), 3],
  crystal: [stones(['#e0c8ff', '#a47bd8', '#5c3a94'], true), 4],
  reed: [blades(['#7c9468', '#56744f', '#93a673'], 58, '#7a5636'), 4],
  grass: [blades(['#a9a765', '#84894c', '#c0b878'], 34), 4],
  cap: [caps, 3],
  ruin: [ruin, 3],
  tower: [tower, 1],
  keep: [keep, 1],
  houses: [houses, 3],
}

let painted: Sprites | null = null

/** All drawings on one sheet. They are painted once. */
export function sprites(): Sprites {
  if (painted) return painted
  const total = Object.values(drawings).reduce((sum, [, count]) => sum + count, 0)
  const rows = Math.ceil(total / COLUMNS)
  const canvas = document.createElement('canvas')
  canvas.width = COLUMNS * CELL
  canvas.height = rows * CELL
  const pen = canvas.getContext('2d')!
  const cells = {} as Sprites['cells']
  let index = 0
  for (const [name, [draw, count]] of Object.entries(drawings) as [
    keyof Sprites['cells'],
    [Draw, number],
  ][]) {
    cells[name] = []
    for (let version = 0; version < count; version += 1) {
      const [column, row] = [index % COLUMNS, Math.floor(index / COLUMNS)]
      pen.save()
      pen.translate(column * CELL, row * CELL)
      pen.beginPath()
      pen.rect(1, 1, CELL - 2, CELL - 2)
      pen.clip()
      draw(pen, seeded(index * 7919 + 13))
      pen.restore()
      // From the bottom, as textures count.
      cells[name].push([column / COLUMNS, 1 - (row + 1) / rows, 1 / COLUMNS, 1 / rows])
      index += 1
    }
  }
  const texture = new CanvasTexture(canvas)
  texture.minFilter = LinearMipmapLinearFilter
  texture.magFilter = LinearFilter
  texture.anisotropy = 4
  texture.premultiplyAlpha = true
  painted = { texture, cells }
  return painted
}

export const SPRITE_FLOOR = 1 - FLOOR / CELL
