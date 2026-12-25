import {
  AdditiveBlending,
  CanvasTexture,
  Color,
  CustomBlending,
  DataTexture,
  LinearFilter,
  LinearMipmapLinearFilter,
  OneFactor,
  OneMinusSrcAlphaFactor,
  PlaneGeometry,
  Scene,
  Texture,
  Vector2,
  Vector3,
  Vector4,
  type WebGLRenderer,
} from 'three'
import type { Flag, Label } from '../../labels'
import type { MapModel, Name, Place } from '../../model'
import { noise } from '../../noise'
import { rgb, type Tone, toneAt } from '../../palette'
import { seeded } from '../../random'
import { between, Ribbons } from '../../ribbon'
import { roads } from '../../roads'
import { painted, squares } from '../../shapes'
import { signOf, signSheet } from '../../signs'
import type { Focus, Frame, Skin } from '../../skin'
import { shapeOf, spotVertex } from '../spots'
import { BIOMES, type Prop } from './biomes'
import { type Land, landTextures, SHORE, survey } from './land'
import { drawing, ember, flat, gem, glow, medal, mist, standing, terrain, trail, veil } from './shaders'
import { SPRITE_FLOOR, sprites } from './sprites'

const TILT = 0.5
/** Clouds hang above the ground, so that they move differently. */
const CLOUDS = 24
/** Seconds in which the mist lifts from what has been described. */
const LIFTING = 2.6

const GOLD = '#f2c879'
const IVORY = '#eee0c2'
const INK = '#120c07'

/** Width of a drawing on the map. The drawing fills only a part of it. */
const SIZES: Record<Prop, number> = {
  peak: 60,
  crag: 54,
  mesa: 46,
  fir: 21,
  snowfir: 20,
  oak: 23,
  maple: 22,
  jungle: 22,
  palm: 24,
  bare: 23,
  thorn: 25,
  dune: 38,
  rock: 21,
  ice: 23,
  crystal: 25,
  reed: 17,
  grass: 15,
  cap: 20,
  ruin: 34,
}
const LARGE = 30

type Standing = { x: number; y: number; size: number; mirrored: boolean; cell: number[] }

/** The world of Atlas: painted land, a biome for each region, and mist over what nobody has described. */
export class AtlasSkin implements Skin {
  readonly tilt = TILT
  readonly reach = SHORE
  readonly opens = 54
  readonly titles = 1.36
  readonly fonts = ["400 20px 'IM Fell English SC'", "500 13px 'Alegreya Sans'", "700 13px 'Alegreya Sans'"]
  private readonly scene = new Scene()
  private readonly shared = {
    unit: { value: 1 },
    time: { value: 0 },
    lively: { value: 1 },
    hush: { value: 0 },
    chosen: { value: -1 },
    lifted: { value: 1 },
    grain: { value: noise() as Texture },
    kinds: { value: null as DataTexture | null },
    fields: { value: null as DataTexture | null },
    before: { value: null as DataTexture | null },
    signs: { value: new Texture() },
    sheet: { value: sprites().texture as Texture },
    frame: { value: new Vector4(0, 0, 1, 1) },
    torch: { value: new Vector3() },
    up: { value: new Vector3(0, Math.sin(TILT), -Math.cos(TILT)) },
    foot: { value: SPRITE_FLOOR },
    mark: { value: new Color().setRGB(...rgb('oklch(0.86 0.15 78)')) },
    screen: { value: new Vector2(1, 1) },
    low: { value: BIOMES.map(({ ground }) => new Vector3(...rgb(ground[0]))) },
    middle: { value: BIOMES.map(({ ground }) => new Vector3(...rgb(ground[1]))) },
    high: { value: BIOMES.map(({ ground }) => new Vector3(...rgb(ground[2]))) },
    form: { value: BIOMES.map(({ form }) => new Vector4(...form)) },
    band: { value: BIOMES.map(() => new Vector3()) },
  }
  private readonly trails = new Ribbons({ order: 1, fragment: trail })
  private readonly traces = new Ribbons({ order: 5, fragment: ember, blending: AdditiveBlending })
  private readonly fixed: ReturnType<typeof painted>[] = []
  private parts: ReturnType<typeof painted>[] = []
  private medals: ReturnType<typeof painted> | null = null
  private gems: ReturnType<typeof painted> | null = null
  private readonly spotlight: ReturnType<typeof painted>
  private model: MapModel | null = null
  private order: Name[] = []
  private hushed = 0
  private ready = false
  private torched = 0

  constructor() {
    const plane = () => new PlaneGeometry(60_000, 60_000)
    const uniforms = { ...this.shared, height: { value: 0 } }
    const ground = painted(plane(), 0, { vertexShader: flat, fragmentShader: terrain, uniforms, side: 2 })
    ground.material.transparent = false
    const clouds = painted(plane(), 4, {
      vertexShader: flat,
      fragmentShader: mist,
      uniforms: { ...this.shared, height: { value: CLOUDS } },
      side: 2,
    })
    const corners = painted(new PlaneGeometry(2, 2), 9, {
      vertexShader: veil.vertex,
      fragmentShader: veil.fragment,
      uniforms: this.shared,
    })
    this.spotlight = painted(
      squares(1, {
        spot: { size: 4, of: () => [0, 0, 0, 0] },
        tint: { size: 3, of: () => [0.5, 0.34, 0.13] },
      }),
      2,
      {
        vertexShader: glow.vertex,
        fragmentShader: glow.fragment,
        uniforms: this.shared,
        blending: AdditiveBlending,
      },
    )
    this.fixed.push(ground, clouds, corners, this.spotlight)
    this.scene.add(...this.fixed, this.trails.mesh, this.traces.mesh)
    void signSheet().then((canvas) => {
      const texture = new CanvasTexture(canvas)
      texture.minFilter = LinearMipmapLinearFilter
      texture.magFilter = LinearFilter
      texture.anisotropy = 4
      this.shared.signs.value.dispose()
      this.shared.signs.value = texture
      this.ready = true
    })
  }

  build(model: MapModel, tones: Tone[]) {
    this.model = model
    BIOMES.forEach((_, index) => this.shared.band.value[index]!.set(...rgb(toneAt(tones, index).strong)))

    const land = survey(model)
    this.spread(land)
    for (const part of this.parts) {
      this.scene.remove(part)
      part.geometry.dispose()
      part.material.dispose()
    }
    const ways = roads(model)
    this.trails.set(
      ways.map(({ from, to }) => ({
        ...between(from, to, from.area === to.area ? 0.14 : 0.09, 4),
        width: from.area === to.area ? 2.1 : 2.6,
        color: from.area === to.area ? rgb('#cdb68a') : rgb('#e3c98f'),
        alpha: from.area === to.area ? 0.62 : 0.74,
      })),
    )
    this.parts = [this.wilds(model, land, ways), this.lights(model), ...this.spots(model, tones)]
    this.scene.add(...this.parts)
  }

  /** The land as pictures. Mist lifts slowly where there was more of it. */
  private spread(land: Land) {
    const { shared } = this
    const { kinds, fields } = landTextures(land)
    const frame = new Vector4(land.left, land.top, land.size, land.resolution)
    const same = shared.fields.value !== null && shared.frame.value.equals(frame)
    if (shared.before.value !== shared.fields.value) shared.before.value?.dispose()
    if (same) {
      shared.before.value = shared.fields.value
      shared.lifted.value = 0
    } else {
      shared.fields.value?.dispose()
      shared.before.value = fields
      shared.lifted.value = 1
    }
    shared.kinds.value?.dispose()
    shared.kinds.value = kinds
    shared.fields.value = fields
    shared.frame.value.copy(frame)
  }

  /** Trees, mountains and whatever else stands between the files. */
  private wilds(model: MapModel, land: Land, ways: ReturnType<typeof roads>) {
    const { cells } = sprites()
    const random = seeded(4711)
    const standing_: Standing[] = []
    const taken = new Set<number>()
    const STEP = 6
    const spot = (x: number, y: number) => Math.round(y / STEP) * 8192 + Math.round(x / STEP)
    const reserve = (x: number, y: number, reach: number) => {
      for (let dy = -reach; dy <= reach; dy += STEP) {
        for (let dx = -reach; dx <= reach; dx += STEP) {
          if (Math.hypot(dx, dy) <= reach) taken.add(spot(x + dx, y + dy))
        }
      }
    }
    // Nothing grows on a road.
    for (const { from, to } of ways) {
      const { ax, ay, bx, by, bend } = between(from, to, from.area === to.area ? 0.14 : 0.09, 4)
      const [cx, cy] = [(ax + bx) / 2 + (by - ay) * bend, (ay + by) / 2 - (bx - ax) * bend]
      const steps = Math.ceil(Math.hypot(bx - ax, by - ay) / 5)
      for (let step = 0; step <= steps; step += 1) {
        const t = step / steps
        const [u, v, w] = [(1 - t) ** 2, 2 * t * (1 - t), t ** 2]
        reserve(ax * u + cx * v + bx * w, ay * u + cy * v + by * w, 3)
      }
    }
    const build = (name: 'tower' | 'keep' | 'houses', x: number, y: number, size: number) => {
      const drawings = cells[name]
      standing_.push({
        x,
        y,
        size,
        mirrored: random() < 0.5,
        cell: drawings[Math.floor(random() * drawings.length)]!,
      })
      reserve(x, y - size * 0.1, size * 0.34)
    }
    const centre = [...model.places].sort((a, b) => b.in.length - a.in.length)[0]
    for (const place of model.places) {
      if (place.outside) continue
      if (place.entry) build('tower', place.x - place.r - 13, place.y - place.r * 0.25, 56)
      if (place === centre) build('keep', place.x + place.r * 0.5, place.y - place.r - 4, 74)
      else if (place.standing === 0 && !place.entry && place.area.places.length > 4)
        build('houses', place.x + place.r * 0.7, place.y - place.r - 2, 42)
    }

    const grain = this.shared.grain.value.image as { data: Uint8Array; width: number }
    const clump = (x: number, y: number) => {
      const at = (value: number) => Math.floor((((value / 330) % 1) + 1) * grain.width) % grain.width
      return grain.data[(at(y) * grain.width + at(x)) * 4]! / 255
    }
    const { bounds } = model
    const GRID = 10.5
    for (let y = bounds.top - 60; y < bounds.bottom + 60; y += GRID) {
      for (let x = bounds.left - 60; x < bounds.right + 60; x += GRID) {
        const [px, py] = [x + (random() - 0.5) * GRID * 1.25, y + (random() - 0.5) * GRID * 1.25]
        const [luck, choice, version, turn, vary] = [random(), random(), random(), random(), random()]
        const { biome, reach, border } = land.at(px, py)
        if (reach > SHORE - 10 || reach < 5 || border < 3.5) continue
        const { growth, props } = BIOMES[biome]!
        // Groves and clearings, not a carpet.
        if (luck > growth * (0.35 + clump(px, py) * 1.3)) continue
        const all = Object.entries(props) as [Prop, number][]
        let rest = choice * all.reduce((sum, [, share]) => sum + share, 0)
        const [name] = all.find(([, share]) => (rest -= share) < 0) ?? all[0]!
        const size = SIZES[name] * (0.8 + vary * 0.42)
        const isLarge = size > LARGE
        if (isLarge && (reach < size * 0.26 || border < size * 0.2)) continue
        if (
          taken.has(spot(px, py)) ||
          (isLarge && taken.has(spot(px - 12, py)) && taken.has(spot(px + 12, py)))
        )
          continue
        if (isLarge) reserve(px, py, size * 0.33)
        const drawings = cells[name]
        standing_.push({
          x: px,
          y: py,
          size,
          mirrored: turn < 0.5 && !isLarge,
          cell: drawings[Math.floor(version * drawings.length)]!,
        })
      }
    }
    // From the back to the front, as a painter does it.
    standing_.sort((a, b) => a.y - b.y)
    return painted(
      squares(standing_.length, {
        spot: {
          size: 4,
          of: (index) => [
            standing_[index]!.x,
            standing_[index]!.y,
            standing_[index]!.size,
            +standing_[index]!.mirrored,
          ],
        },
        cell: { size: 4, of: (index) => standing_[index]!.cell },
        faded: { size: 1, of: () => [1] },
      }),
      3,
      {
        vertexShader: standing,
        fragmentShader: drawing,
        uniforms: this.shared,
        side: 2,
        blending: CustomBlending,
        blendSrc: OneFactor,
        blendDst: OneMinusSrcAlphaFactor,
      },
    )
  }

  /** Towers light up the land around them, and so does the keep. */
  private lights(model: MapModel) {
    const bright = model.places.filter(({ entry, outside }) => entry && !outside)
    return painted(
      squares(bright.length, {
        spot: {
          size: 4,
          of: (index) => [bright[index]!.x - bright[index]!.r - 10, bright[index]!.y - 4, 132, index * 1.7],
        },
        tint: { size: 3, of: () => [0.46, 0.27, 0.09] },
      }),
      2,
      {
        vertexShader: glow.vertex,
        fragmentShader: glow.fragment,
        uniforms: this.shared,
        blending: AdditiveBlending,
      },
    )
  }

  private spots(model: MapModel, tones: Tone[]) {
    const { places } = model
    const colors = (tone: number) => rgb(toneAt(tones, tone).strong)
    this.medals = painted(
      squares(places.length, {
        spot: { size: 3, of: (index) => [places[index]!.x, places[index]!.y, places[index]!.r] },
        strong: { size: 3, of: (index) => colors(places[index]!.area.tone) },
        soft: { size: 3, of: (index) => rgb(toneAt(tones, places[index]!.area.tone).soft) },
        traits: {
          size: 4,
          of: (index) => {
            const place = places[index]!
            const state = place.state === 'unknown' ? 0 : place.state === 'changed' ? 2 : 1
            return [state, signOf(place), +(place.entry || place.standing === 0), +place.test]
          },
        },
        lit: { size: 1, of: () => [0] },
      }),
      6,
      { vertexShader: spotVertex, fragmentShader: medal, uniforms: this.shared },
    )
    this.order = [...model.names].sort((a, b) => b.r - a.r)
    const { order } = this
    this.gems = painted(
      squares(order.length, {
        spot: { size: 3, of: (index) => [order[index]!.x, order[index]!.y, order[index]!.r] },
        strong: { size: 3, of: (index) => colors(order[index]!.place.area.tone) },
        soft: { size: 3, of: () => [0, 0, 0] },
        traits: {
          size: 4,
          of: (index) => [shapeOf(order[index]!), +order[index]!.public, order[index]!.place.r, 0],
        },
        lit: { size: 1, of: () => [0] },
      }),
      7,
      { vertexShader: spotVertex, fragmentShader: gem, uniforms: this.shared },
    )
    return [this.medals, this.gems]
  }

  focus(focus: Focus | null) {
    this.hushed = focus ? (focus.firm ? 1 : 0.4) : 0
    const { model, medals, gems, order } = this
    if (!model || !medals || !gems) return
    this.shared.chosen.value = focus?.region ? focus.region.tone % BIOMES.length : -1
    const chosen = focus?.thing
    const light = (mesh: NonNullable<typeof medals>, count: number, of: (index: number) => number) => {
      const attribute = mesh.geometry.getAttribute('lit')
      for (let index = 0; index < count; index += 1) attribute.setX(index, of(index))
      attribute.needsUpdate = true
    }
    light(medals, model.places.length, (index) => {
      const place = model.places[index]!
      if (chosen?.kind === 'place' && chosen.place === place) return 2
      return focus?.places.has(place) ? 1 : 0
    })
    light(gems, order.length, (index) => {
      const name = order[index]!
      if (chosen?.kind === 'name') return chosen.name === name ? 2 : focus?.names.has(name) ? 1 : 0
      return focus?.places.has(name.place) ? 1 : 0
    })
    const at = chosen?.kind === 'place' ? chosen.place : chosen?.kind === 'name' ? chosen.name.place : null
    const spot = this.spotlight.geometry.getAttribute('spot')
    spot.setXYZW(0, at?.x ?? 0, at?.y ?? 0, at && focus?.firm ? at.r + 105 : 0, 0.6)
    spot.needsUpdate = true

    const own = (place: Place) => (chosen?.kind === 'region' ? place.area === focus?.region : place === at)
    const [away, back] = [rgb('#ffb44d'), rgb('#7fc7d9')]
    this.traces.set(
      (focus?.links ?? []).map(({ from, to, details }) => ({
        ...between(from, to, from.area === to.area ? 0.14 : 0.09, 3),
        width: (chosen?.kind === 'region' ? 7 : 11) + Math.min(9, details.length * 0.6),
        color: own(from) ? away : back,
        alpha: chosen?.kind === 'region' ? 0.15 : focus?.firm ? 1 : 0.62,
      })),
    )
  }

  point(at: { x: number; y: number } | null) {
    this.torched = at ? 0.62 : 0
    if (at) this.shared.torch.value.set(at.x, at.y, this.shared.torch.value.z)
  }

  draw(renderer: WebGLRenderer, { camera, time, delta, lively }: Frame): boolean {
    const { shared, trails, traces } = this
    const ease = (from: number, to: number, speed: number) =>
      Math.abs(to - from) < 0.008 ? to : from + (to - from) * Math.min(1, delta * speed)
    const [hush, torch] = [shared.hush.value, shared.torch.value.z]
    shared.hush.value = ease(hush, this.hushed, 10)
    shared.torch.value.z = ease(torch, this.torched, 6)
    const lifting = shared.lifted.value < 1
    if (lifting) shared.lifted.value = Math.min(1, shared.lifted.value + delta / LIFTING)
    if (lively) shared.time.value = time
    shared.lively.value = 1
    const unit = 1 / camera.scale
    shared.unit.value = unit
    for (const ribbons of [trails, traces]) {
      ribbons.uniforms.unit!.value = unit
      ribbons.uniforms.time!.value = shared.time.value
    }
    trails.uniforms.opacity!.value = 1 - shared.hush.value * 0.55
    traces.uniforms.flow!.value = lively ? 1 : 0
    renderer.render(this.scene, camera.lens)
    return lively || lifting || !this.ready || shared.hush.value !== hush || shared.torch.value.z !== torch
  }

  label(label: Label, context: CanvasRenderingContext2D) {
    const { kind, look, size, x, y } = label
    const base = context.globalAlpha
    if (look === 'hushed') context.globalAlpha = base * 0.42
    context.lineJoin = 'round'
    if (kind === 'region') {
      const large = size * 1.32
      context.font = `400 ${large}px 'IM Fell English SC', serif`
      context.letterSpacing = `${large * 0.045}px`
      context.strokeStyle = 'rgb(14 9 5 / 0.82)'
      context.lineWidth = large * 0.24
      context.strokeText(label.text, x, y)
      context.fillStyle = look === 'marked' || look === 'lit' ? GOLD : '#f6e8c9'
      context.fillText(label.text, x, y)
      context.letterSpacing = '0px'
    } else {
      const strong = look === 'lit' || look === 'marked'
      context.font = `${strong ? 700 : 500} ${size * 1.09}px 'Alegreya Sans', sans-serif`
      context.strokeStyle = 'rgb(16 11 6 / 0.88)'
      context.lineWidth = 3.8
      context.strokeText(label.text, x, y)
      context.fillStyle = look === 'marked' ? GOLD : IVORY
      context.fillText(label.text, x, y)
      if (label.more) {
        context.font = "460 10.5px 'JetBrains Mono Variable', monospace"
        context.lineWidth = 3.4
        context.strokeStyle = INK
        context.strokeText(label.more, x, y + size * 0.5 + 8)
        context.fillStyle = '#c4b08a'
        context.fillText(label.more, x, y + size * 0.5 + 8)
      }
    }
    context.globalAlpha = base
  }

  /** A plate of brass on its corner, as over somebody who has something to tell. */
  flag(flag: Flag, x: number, y: number, size: number, context: CanvasRenderingContext2D) {
    const isUrgent = flag === 'fix'
    const half = size * 1.28
    context.beginPath()
    context.moveTo(x, y - half)
    context.lineTo(x + half, y)
    context.lineTo(x, y + half)
    context.lineTo(x - half, y)
    context.closePath()
    context.shadowColor = isUrgent ? 'rgb(255 190 80 / 0.85)' : 'rgb(0 0 0 / 0.6)'
    context.shadowBlur = isUrgent ? 12 : 5
    context.fillStyle = isUrgent ? GOLD : '#1d140c'
    context.fill()
    context.shadowBlur = 0
    context.lineWidth = 1.5
    context.strokeStyle = isUrgent ? '#2a1a0a' : GOLD
    context.stroke()
    context.font = `700 ${size * 1.85}px 'Alegreya Sans', sans-serif`
    context.letterSpacing = '0px'
    context.fillStyle = isUrgent ? '#2a1a0a' : GOLD
    context.fillText('!', x, y + size * 0.08)
  }

  resize(width: number, height: number) {
    this.shared.screen.value.set(width, height)
  }

  dispose() {
    for (const part of [...this.parts, ...this.fixed]) {
      part.geometry.dispose()
      part.material.dispose()
    }
    this.trails.dispose()
    this.traces.dispose()
    const { kinds, fields, before, signs } = this.shared
    for (const texture of new Set([kinds.value, fields.value, before.value, signs.value])) texture?.dispose()
  }
}
