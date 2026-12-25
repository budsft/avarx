import { DataTexture, LinearFilter, LinearMipmapLinearFilter, RepeatWrapping, RGBAFormat } from 'three'
import { seeded } from './random'

const SIZE = 512

let made: DataTexture | null = null

/**
 * Four kinds of noise in one picture that repeats without a seam: red is soft
 * and cloudy, green has ridges, blue has cells, and alpha is as soft as red but
 * different. Reading it is much cheaper than working it out for each pixel.
 */
export function noise(): DataTexture {
  if (made) return made
  const data = new Uint8Array(SIZE * SIZE * 4)
  const [soft, ridged, other] = [layers(11, 4, 6, false), layers(29, 4, 6, true), layers(47, 5, 5, false)]
  const cells = worley(71, 12)
  for (let index = 0; index < SIZE * SIZE; index += 1) {
    data[index * 4] = soft[index]! * 255
    data[index * 4 + 1] = ridged[index]! * 255
    data[index * 4 + 2] = cells[index]! * 255
    data[index * 4 + 3] = other[index]! * 255
  }
  made = new DataTexture(data, SIZE, SIZE, RGBAFormat)
  made.wrapS = RepeatWrapping
  made.wrapT = RepeatWrapping
  made.magFilter = LinearFilter
  made.minFilter = LinearMipmapLinearFilter
  made.generateMipmaps = true
  made.needsUpdate = true
  return made
}

/** Several octaves of gradient noise, spread over 0 to 1. */
function layers(seed: number, first: number, octaves: number, ridges: boolean): Float32Array {
  const random = seeded(seed)
  const result = new Float32Array(SIZE * SIZE)
  let strength = 1
  for (let octave = 0; octave < octaves; octave += 1) {
    const grid = first * 2 ** octave
    const slopes = Array.from({ length: grid * grid }, () => {
      const angle = random() * Math.PI * 2
      return [Math.cos(angle), Math.sin(angle)] as const
    })
    const at = (column: number, row: number) => slopes[(row % grid) * grid + (column % grid)]!
    for (let y = 0; y < SIZE; y += 1) {
      const [gy, row] = [(y / SIZE) * grid, Math.floor((y / SIZE) * grid)]
      const fy = gy - row
      const sy = fy * fy * fy * (fy * (fy * 6 - 15) + 10)
      for (let x = 0; x < SIZE; x += 1) {
        const [gx, column] = [(x / SIZE) * grid, Math.floor((x / SIZE) * grid)]
        const fx = gx - column
        const sx = fx * fx * fx * (fx * (fx * 6 - 15) + 10)
        const [a, b] = [at(column, row), at(column + 1, row)]
        const [c, d] = [at(column, row + 1), at(column + 1, row + 1)]
        const top = (a[0] * fx + a[1] * fy) * (1 - sx) + (b[0] * (fx - 1) + b[1] * fy) * sx
        const bottom = (c[0] * fx + c[1] * (fy - 1)) * (1 - sx) + (d[0] * (fx - 1) + d[1] * (fy - 1)) * sx
        const value = top * (1 - sy) + bottom * sy
        result[y * SIZE + x]! += (ridges ? 0.5 - Math.abs(value) * 1.6 : value) * strength
      }
    }
    strength *= 0.52
  }
  let [low, high] = [Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]
  for (const value of result) {
    if (value < low) low = value
    if (value > high) high = value
  }
  for (let index = 0; index < result.length; index += 1) result[index] = (result[index]! - low) / (high - low)
  return result
}

/** The distance to the nearest of many points. */
function worley(seed: number, grid: number): Float32Array {
  const random = seeded(seed)
  const points = Array.from({ length: grid * grid }, () => [random(), random()] as const)
  const result = new Float32Array(SIZE * SIZE)
  for (let y = 0; y < SIZE; y += 1) {
    for (let x = 0; x < SIZE; x += 1) {
      const [gx, gy] = [(x / SIZE) * grid, (y / SIZE) * grid]
      const [column, row] = [Math.floor(gx), Math.floor(gy)]
      let nearest = 2
      for (let dy = -1; dy <= 1; dy += 1) {
        for (let dx = -1; dx <= 1; dx += 1) {
          const point = points[((row + dy + grid) % grid) * grid + ((column + dx + grid) % grid)]!
          nearest = Math.min(nearest, Math.hypot(column + dx + point[0] - gx, row + dy + point[1] - gy))
        }
      }
      result[y * SIZE + x] = Math.min(1, nearest)
    }
  }
  return result
}
