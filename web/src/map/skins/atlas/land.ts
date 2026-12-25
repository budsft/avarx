import { DataTexture, LinearFilter, NearestFilter, RedFormat, RGBAFormat } from 'three'
import type { MapModel, Place } from '../../model'
import { biomeOf } from './biomes'

/** So far around a file there is land. */
export const SHORE = 44
/** Room around the map for the sea and the mist at its end. */
const MARGIN = 640
const RESOLUTION = 880
const CELL = 90

export type Land = {
  left: number
  top: number
  size: number
  resolution: number
  /** The biome of each square. */
  kinds: Uint8Array
  /** Distance to the nearest file, to the next region, and mist, for each square. */
  fields: Uint8Array
  /** What a point of the map is like: biome, distance to a file, to a border. */
  at(x: number, y: number): { biome: number; reach: number; border: number }
}

const mistOf = ({ state }: Place) => (state === 'unknown' ? 1 : state === 'changed' ? 0.62 : 0)

/** Finds out for every spot which file is nearest, and what follows from that. */
export function survey(model: MapModel): Land {
  const { bounds, places } = model
  const wide = bounds.right - bounds.left
  const high = bounds.bottom - bounds.top
  const size = Math.max(wide, high) + 2 * MARGIN
  const left = (bounds.left + bounds.right - size) / 2
  const top = (bounds.top + bounds.bottom - size) / 2

  // Files by the cell they are in, so that only a few have to be compared.
  const cells = new Map<number, Place[]>()
  const cellAt = (x: number, y: number) => Math.floor((y - top) / CELL) * 4096 + Math.floor((x - left) / CELL)
  for (const place of places) {
    const key = cellAt(place.x, place.y)
    const cell = cells.get(key)
    if (cell) cell.push(place)
    else cells.set(key, [place])
  }
  const look = (x: number, y: number) => {
    let nearest: Place | null = null
    let [first, second] = [400, 400]
    const middle = cellAt(x, y)
    for (let row = -2; row <= 2; row += 1) {
      for (let column = -2; column <= 2; column += 1) {
        for (const place of cells.get(middle + row * 4096 + column) ?? []) {
          const distance = Math.hypot(place.x - x, place.y - y) - place.r
          if (distance < first) {
            if (nearest && nearest.area !== place.area) second = first
            first = distance
            nearest = place
          } else if (distance < second && place.area !== nearest?.area) {
            second = distance
          }
        }
      }
    }
    return { nearest, first, border: (second - first) / 2 }
  }

  const total = RESOLUTION * RESOLUTION
  const kinds = new Uint8Array(total)
  const fields = new Uint8Array(total * 4)
  const mist = new Float32Array(total)
  const step = size / RESOLUTION
  for (let row = 0; row < RESOLUTION; row += 1) {
    for (let column = 0; column < RESOLUTION; column += 1) {
      const index = row * RESOLUTION + column
      const { nearest, first, border } = look(left + (column + 0.5) * step, top + (row + 0.5) * step)
      kinds[index] = nearest ? biomeOf(nearest.area.tone) : 0
      fields[index * 4] = Math.min(255, Math.max(0, first + 40))
      fields[index * 4 + 1] = Math.min(255, Math.max(0, border * 4))
      mist[index] = nearest ? mistOf(nearest) : 0
    }
  }
  const soft = blur(blur(mist, 7), 5)
  for (let index = 0; index < total; index += 1) fields[index * 4 + 2] = soft[index]! * 255

  return {
    left,
    top,
    size,
    resolution: RESOLUTION,
    kinds,
    fields,
    at(x, y) {
      const { nearest, first, border } = look(x, y)
      return { biome: nearest ? biomeOf(nearest.area.tone) : 0, reach: first, border }
    },
  }
}

/** The average over a square around each spot, in both directions in turn. */
function blur(values: Float32Array, radius: number): Float32Array {
  const across = new Float32Array(values.length)
  const result = new Float32Array(values.length)
  const share = 1 / (radius * 2 + 1)
  const pass = (from: Float32Array, to: Float32Array, step: number, line: number) => {
    for (let start = 0; start < RESOLUTION; start += 1) {
      let sum = 0
      const at = (index: number) => from[start * line + Math.min(RESOLUTION - 1, Math.max(0, index)) * step]!
      for (let index = -radius; index <= radius; index += 1) sum += at(index)
      for (let index = 0; index < RESOLUTION; index += 1) {
        to[start * line + index * step] = sum * share
        sum += at(index + radius + 1) - at(index - radius)
      }
    }
  }
  pass(values, across, 1, RESOLUTION)
  pass(across, result, RESOLUTION, 1)
  return result
}

export function landTextures(land: Land) {
  const kinds = new DataTexture(land.kinds, land.resolution, land.resolution, RedFormat)
  kinds.magFilter = NearestFilter
  kinds.minFilter = NearestFilter
  kinds.unpackAlignment = 1
  kinds.needsUpdate = true
  const fields = new DataTexture(land.fields, land.resolution, land.resolution, RGBAFormat)
  fields.magFilter = LinearFilter
  fields.minFilter = LinearFilter
  fields.needsUpdate = true
  return { kinds, fields }
}
