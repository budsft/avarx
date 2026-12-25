import { rgb } from '../../palette'

/** What grows or stands somewhere. Each has a few drawings. */
export type Prop =
  | 'peak'
  | 'crag'
  | 'mesa'
  | 'fir'
  | 'snowfir'
  | 'oak'
  | 'maple'
  | 'jungle'
  | 'palm'
  | 'bare'
  | 'thorn'
  | 'dune'
  | 'rock'
  | 'ice'
  | 'crystal'
  | 'reed'
  | 'grass'
  | 'cap'
  | 'ruin'

export type Biome = {
  /** Low, middle and high ground. */
  ground: [string, string, string]
  /** How much of ridges, how wide, how steep, and how much shine there is. */
  form: [number, number, number, number]
  /** How often something stands somewhere, and what: a share for each. */
  growth: number
  props: Partial<Record<Prop, number>>
}

/** One for each tone that the server gives to a region. */
export const BIOMES: Biome[] = [
  // Frozen peaks
  {
    ground: ['oklch(0.36 0.03 245)', 'oklch(0.53 0.028 240)', 'oklch(0.79 0.018 235)'],
    form: [0.9, 230, 1.25, 0.1],
    growth: 0.34,
    props: { peak: 5, snowfir: 5, ice: 1 },
  },
  // Deep forest
  {
    ground: ['oklch(0.225 0.04 150)', 'oklch(0.3 0.052 143)', 'oklch(0.395 0.056 132)'],
    form: [0.25, 190, 0.8, 0],
    growth: 0.92,
    props: { fir: 14, oak: 2, rock: 0.3 },
  },
  // Dunes
  {
    ground: ['oklch(0.4 0.052 68)', 'oklch(0.5 0.058 76)', 'oklch(0.61 0.054 84)'],
    form: [0.45, 150, 0.95, 0],
    growth: 0.2,
    props: { dune: 6, palm: 1.4, rock: 0.8, ruin: 0.7 },
  },
  // Violet moor
  {
    ground: ['oklch(0.245 0.03 300)', 'oklch(0.33 0.034 302)', 'oklch(0.45 0.035 315)'],
    form: [0.35, 200, 0.85, 0.05],
    growth: 0.36,
    props: { crystal: 5, bare: 3, rock: 2, grass: 3 },
  },
  // Marsh
  {
    ground: ['oklch(0.235 0.035 205)', 'oklch(0.32 0.04 175)', 'oklch(0.42 0.045 148)'],
    form: [0.1, 130, 0.5, 0.5],
    growth: 0.62,
    props: { reed: 12, jungle: 1.6, bare: 1 },
  },
  // Crimson vale
  {
    ground: ['oklch(0.25 0.038 22)', 'oklch(0.34 0.05 30)', 'oklch(0.455 0.056 44)'],
    form: [0.3, 190, 0.8, 0],
    growth: 0.7,
    props: { maple: 12, rock: 0.5, bare: 0.8 },
  },
  // Steppe
  {
    ground: ['oklch(0.345 0.048 116)', 'oklch(0.445 0.058 110)', 'oklch(0.55 0.058 102)'],
    form: [0.15, 240, 0.6, 0],
    growth: 0.44,
    props: { grass: 12, oak: 1.5, rock: 0.7, ruin: 0.25 },
  },
  // Ashen hills
  {
    ground: ['oklch(0.225 0.016 275)', 'oklch(0.32 0.02 272)', 'oklch(0.45 0.02 265)'],
    form: [0.95, 200, 1.3, 0.05],
    growth: 0.32,
    props: { crag: 5, bare: 3, rock: 3 },
  },
  // Badlands
  {
    ground: ['oklch(0.315 0.058 45)', 'oklch(0.43 0.074 50)', 'oklch(0.56 0.07 62)'],
    form: [0.7, 170, 1.15, 0],
    growth: 0.26,
    props: { mesa: 5, rock: 3, bare: 1.2, ruin: 0.4 },
  },
  // Jungle
  {
    ground: ['oklch(0.225 0.042 172)', 'oklch(0.305 0.054 163)', 'oklch(0.405 0.062 148)'],
    form: [0.2, 160, 0.8, 0.12],
    growth: 0.94,
    props: { jungle: 12, palm: 3 },
  },
  // Tundra
  {
    ground: ['oklch(0.35 0.022 222)', 'oklch(0.46 0.025 215)', 'oklch(0.61 0.024 205)'],
    form: [0.5, 260, 0.9, 0.12],
    growth: 0.36,
    props: { snowfir: 7, ice: 4, rock: 1.5 },
  },
  // Blight
  {
    ground: ['oklch(0.18 0.022 335)', 'oklch(0.25 0.032 342)', 'oklch(0.355 0.05 350)'],
    form: [0.6, 140, 1, 0.3],
    growth: 0.42,
    props: { thorn: 7, cap: 3, bare: 2.5, crystal: 0.6 },
  },
]

export const biomeOf = (tone: number) => ((tone % BIOMES.length) + BIOMES.length) % BIOMES.length

/** A colour as text for a canvas, lighter or darker by a factor. */
export function shade(css: string, factor: number, alpha = 1) {
  const [r, g, b] = rgb(css).map((part) => Math.round(Math.min(1, part * factor) * 255))
  return `rgb(${r} ${g} ${b} / ${alpha})`
}
