import { Color } from 'three'
import type { Theme } from '~/api/types'

/** The colours of one region: strong for its files, the others for its ground. */
export type Tone = { strong: string; soft: string; edge: string; ink: string }

/** Hues that stay clear of the red of `--mark`. The server counts in these twelve. */
const HUES = [250, 155, 85, 300, 205, 350, 125, 278, 62, 178, 228, 325]
const TONES = HUES.length

const oklch = (l: number, c: number, h: number) => `oklch(${l} ${c} ${h})`

const light: Tone[] = HUES.map((hue) => {
  // Yellows look darker than blues of the same lightness.
  const warm = hue > 55 && hue < 130 ? 0.05 : 0
  return {
    strong: oklch(0.62 + warm, 0.12, hue),
    soft: oklch(0.945, 0.026, hue),
    edge: oklch(0.82, 0.062, hue),
    ink: oklch(0.4, 0.085, hue),
  }
})

const dark: Tone[] = HUES.map((hue) => ({
  strong: oklch(0.7, 0.115, hue),
  soft: oklch(0.245, 0.03, hue),
  edge: oklch(0.42, 0.06, hue),
  ink: oklch(0.85, 0.07, hue),
}))

const atlas: Tone[] = HUES.map((hue) => ({
  strong: oklch(0.66, 0.075, hue),
  soft: oklch(0.27, 0.03, hue),
  edge: oklch(0.48, 0.05, hue),
  ink: oklch(0.86, 0.05, hue),
}))

/** Neon has few colours, so neighbours repeat them in another order. */
const NEON = [202, 352, 102, 300, 152, 25, 230, 330, 75, 180, 270, 45]
const cyberpunk: Tone[] = NEON.map((hue) => ({
  strong: oklch(0.8, hue > 60 && hue < 170 ? 0.19 : 0.17, hue),
  soft: oklch(0.21, 0.07, hue),
  edge: oklch(0.6, 0.15, hue),
  ink: oklch(0.88, 0.11, hue),
}))

export function tonesOf(theme: Theme, isDark: boolean): Tone[] {
  if (theme === 'atlas') return atlas
  if (theme === 'cyberpunk') return cyberpunk
  return isDark ? dark : light
}

export const toneAt = (tones: Tone[], tone: number) => tones[((tone % TONES) + TONES) % TONES]!

let probe: CanvasRenderingContext2D | null = null
const known = new Map<string, [number, number, number]>()

/** A CSS colour as red, green and blue from 0 to 1, the way a screen shows it. */
export function rgb(css: string): [number, number, number] {
  const cached = known.get(css)
  if (cached) return cached
  probe ??= new OffscreenCanvas(1, 1).getContext('2d', {
    willReadFrequently: true,
  }) as unknown as CanvasRenderingContext2D
  probe.clearRect(0, 0, 1, 1)
  probe.fillStyle = css
  probe.fillRect(0, 0, 1, 1)
  const [r = 0, g = 0, b = 0] = probe.getImageData(0, 0, 1, 1).data
  const value: [number, number, number] = [r / 255, g / 255, b / 255]
  known.set(css, value)
  return value
}

/** The same for light that is still to be added up, before it goes to a screen. */
export const linear = (css: string) => new Color().setRGB(...rgb(css)).convertSRGBToLinear()

/** What a token such as `--mark` is in the current theme. */
export const token = (name: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim()
