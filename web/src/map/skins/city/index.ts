import {
  AdditiveBlending,
  BoxGeometry,
  type BufferGeometry,
  Color,
  DataTexture,
  FloatType,
  HalfFloatType,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  LinearFilter,
  type Mesh,
  OctahedronGeometry,
  PlaneGeometry,
  RGBAFormat,
  Scene,
  type ShaderMaterial,
  Vector2,
  Vector3,
  Vector4,
  type WebGLRenderer,
  WebGLRenderTarget,
} from 'three'
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js'
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js'
import { ShaderPass } from 'three/addons/postprocessing/ShaderPass.js'
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js'
import type { Camera } from '../../camera'
import type { Flag, Label } from '../../labels'
import type { MapModel, Name, Place } from '../../model'
import { noise } from '../../noise'
import { outline } from '../../outline'
import { linear } from '../../linear'
import { type Tone, toneAt } from '../../palette'
import { seeded } from '../../random'
import { between, Ribbons } from '../../ribbon'
import { roads } from '../../roads'
import { areas, type Attribute, borders, painted, squares } from '../../shapes'
import type { Focus, Frame, Skin } from '../../skin'
import { shapeOf } from '../spots'
import { beacon, building, column, district, lens, rain, skyway, street, traffic } from './shaders'

type Painted = Mesh<BufferGeometry, ShaderMaterial>

/** One box of a building. */
type Block = {
  x: number
  y: number
  base: number
  /** Radius of the file it belongs to, which decides when it opens. */
  radius: number
  size: [number, number, number]
  color: readonly number[]
  traits: [number, number, number, number]
  place: Place | null
  name: Name | null
}

const TILT = 0.86
const GLOW = 288
const DROPS = 850
/** Seconds in which the city grows out of the ground. */
const GROWING = 1.5

const light = (css: string) => {
  const { r, g, b } = linear(css)
  return [r, g, b] as const
}

/** How tall a file is. Ten times the code is about three times as high. Without a scan, nobody has counted it. */
const heightOf = ({ lines, test, outside }: Place) =>
  outside ? 0 : (10 + 3.5 * Math.sqrt(Math.min(lines || 60, 2600))) * (test ? 0.62 : 1)
const widthOf = ({ r }: Place) => Math.min(58, Math.max(9, r * 1.24))

/** Cyberpunk: a city at night in the rain, built from the files of a project. */
export class CitySkin implements Skin {
  readonly tilt = TILT
  readonly reach = 12
  readonly opens = 72
  readonly titles = 1.42
  readonly fonts = ["600 13px 'Chakra Petch'", "700 20px 'Chakra Petch'"]
  private readonly scene = new Scene()
  private readonly shared = {
    unit: { value: 1 },
    time: { value: 0 },
    hush: { value: 0 },
    chosen: { value: -1 },
    grown: { value: 0 },
    mark: { value: new Color(...light('oklch(0.72 0.26 352)')) },
    glow: { value: null as DataTexture | null },
    grain: { value: noise() },
    frame: { value: new Vector4(0, 0, 1, 1) },
    eye: { value: new Vector3() },
  }
  private readonly cars = new Ribbons({
    order: 2,
    fragment: traffic,
    blending: AdditiveBlending,
    solid: true,
    height: 0.4,
  })
  private readonly arcs = new Ribbons({ order: 8, fragment: skyway, blending: AdditiveBlending })
  private readonly fixed: Painted[] = []
  private readonly drops: Painted
  private readonly beam: Painted
  private parts: Painted[] = []
  private houses: Painted | null = null
  private crystals: Painted | null = null
  private blocks: Block[] = []
  private outside: Place[] = []
  private model: MapModel | null = null
  private tones: Tone[] = []
  private composer: EffectComposer | null = null
  private bloom: UnrealBloomPass | null = null
  private lensPass: ShaderPass | null = null
  private size = { width: 1, height: 1, ratio: 1 }
  private hushed = 0

  constructor() {
    this.scene.background = new Color(0.0025, 0.0022, 0.008)
    const ground = painted(new PlaneGeometry(60_000, 60_000), 0, {
      vertexShader: street.vertex,
      fragmentShader: street.fragment,
      uniforms: this.shared,
      side: 2,
      transparent: false,
      depthTest: true,
    })
    const random = seeded(99)
    this.drops = painted(
      squares(DROPS, { seed: { size: 4, of: () => [random(), random(), random(), random()] } }),
      9,
      {
        vertexShader: rain.vertex,
        fragmentShader: rain.fragment,
        uniforms: this.shared,
        side: 2,
        blending: AdditiveBlending,
      },
    )
    this.beam = painted(
      upright(1, { spot: { size: 4, of: () => [0, 0, 0, 0] }, tint: { size: 3, of: () => [0, 0, 0] } }),
      7,
      {
        vertexShader: column.vertex,
        fragmentShader: column.fragment,
        uniforms: this.shared,
        side: 2,
        blending: AdditiveBlending,
      },
    )
    this.fixed.push(ground, this.drops, this.beam)
    this.scene.add(...this.fixed, this.cars.mesh, this.arcs.mesh)
    this.arcs.uniforms.arch!.value = 0.17
  }

  build(model: MapModel, tones: Tone[]) {
    this.model = model
    this.tones = tones
    for (const part of this.parts) {
      this.scene.remove(part)
      part.geometry.dispose()
      part.material.dispose()
    }
    const tone = (place: Place) => light(toneAt(tones, place.area.tone).strong)
    this.illuminate(model, tone)

    const shapes = model.regions.map((region) => ({
      loops: outline(region.places, 20),
      color: light(toneAt(tones, region.tone).strong),
    }))
    const plates = painted(areas(shapes), 1, {
      vertexShader: district.vertex,
      fragmentShader: district.fragment,
      uniforms: this.shared,
      side: 2,
      blending: AdditiveBlending,
    })
    const edges = painted(borders(shapes), 1.5, {
      vertexShader: district.edgeVertex,
      fragmentShader: district.edgeFragment,
      uniforms: this.shared,
      side: 2,
      blending: AdditiveBlending,
      depthTest: true,
    })

    const ways = roads(model)
    this.cars.set(
      ways.map(({ from, to }) => ({
        ...between(from, to, from.area === to.area ? 0.13 : 0.09, 2),
        width: from.area === to.area ? 6 : 8.5,
        color: [0.24, 0.42, 1],
        alpha: from.area === to.area ? 0.7 : 1,
      })),
    )

    this.blocks = [...towers(model, tone), ...fillers(model, ways), ...inner(model, tone)]
    const { blocks } = this
    this.houses = painted(
      many(new BoxGeometry(1, 1, 1).translate(0, 0.5, 0), blocks.length, {
        spot: {
          size: 4,
          of: (index) => [blocks[index]!.x, blocks[index]!.y, blocks[index]!.base, blocks[index]!.radius],
        },
        extent: { size: 3, of: (index) => blocks[index]!.size },
        tint: { size: 3, of: (index) => blocks[index]!.color },
        traits: { size: 4, of: (index) => blocks[index]!.traits },
        lit: { size: 1, of: () => [0] },
      }),
      3,
      {
        vertexShader: building.vertex,
        fragmentShader: building.fragment,
        uniforms: this.shared,
        transparent: false,
        depthTest: true,
        depthWrite: true,
        side: 2,
      },
    )
    this.outside = model.places.filter(({ outside }) => outside)
    const { outside } = this
    this.crystals = painted(
      many(new OctahedronGeometry(1), outside.length, {
        spot: {
          size: 4,
          of: (index) => [outside[index]!.x, outside[index]!.y, outside[index]!.r, index * 0.37],
        },
        tint: { size: 3, of: (index) => tone(outside[index]!) },
        lit: { size: 1, of: () => [0] },
      }),
      6,
      {
        vertexShader: beacon.vertex,
        fragmentShader: beacon.fragment,
        uniforms: this.shared,
        side: 2,
        blending: AdditiveBlending,
        depthTest: true,
      },
    )
    // Where the program begins, light goes up.
    const bright = model.places.filter(({ entry, outside }) => entry && !outside)
    const lamps = painted(
      upright(bright.length, {
        spot: {
          size: 4,
          of: (index) => [bright[index]!.x, bright[index]!.y, 9, heightOf(bright[index]!) + 150],
        },
        tint: { size: 3, of: (index) => tone(bright[index]!).map((part) => part * 0.42) },
      }),
      7,
      {
        vertexShader: column.vertex,
        fragmentShader: column.fragment,
        uniforms: this.shared,
        side: 2,
        blending: AdditiveBlending,
      },
    )
    this.parts = [plates, edges, this.houses, this.crystals, lamps]
    this.scene.add(...this.parts)
  }

  /** A picture of how much light falls on each spot of the ground. */
  private illuminate(model: MapModel, tone: (place: Place) => readonly number[]) {
    const { bounds, places } = model
    const size = Math.max(bounds.right - bounds.left, bounds.bottom - bounds.top) + 400
    const left = (bounds.left + bounds.right - size) / 2
    const top = (bounds.top + bounds.bottom - size) / 2
    const data = new Float32Array(GLOW * GLOW * 4)
    const step = size / GLOW
    for (const place of places) {
      const color = tone(place)
      const strength = place.state === 'described' ? 1 : 0.28
      const reach = place.r * 1.5 + 34
      const [column, row] = [(place.x - left) / step, (place.y - top) / step]
      const span = Math.ceil(reach / step)
      for (let y = Math.max(0, Math.floor(row - span)); y < Math.min(GLOW, row + span); y += 1) {
        for (let x = Math.max(0, Math.floor(column - span)); x < Math.min(GLOW, column + span); x += 1) {
          const far = Math.hypot(x + 0.5 - column, y + 0.5 - row) * step
          if (far > reach) continue
          const share = (1 - far / reach) ** 2 * strength
          for (let part = 0; part < 3; part += 1) data[(y * GLOW + x) * 4 + part]! += color[part]! * share
        }
      }
    }
    this.shared.glow.value?.dispose()
    const texture = new DataTexture(data, GLOW, GLOW, RGBAFormat, FloatType)
    texture.magFilter = LinearFilter
    texture.minFilter = LinearFilter
    texture.needsUpdate = true
    this.shared.glow.value = texture
    this.shared.frame.value.set(left, top, size, GLOW)
  }

  focus(focus: Focus | null) {
    this.hushed = focus ? (focus.firm ? 1 : 0.45) : 0
    const { model, houses, crystals } = this
    if (!model || !houses || !crystals) return
    this.shared.chosen.value = focus?.region ? model.regions.indexOf(focus.region) : -1
    const chosen = focus?.thing
    const levelOf = (place: Place) =>
      chosen?.kind === 'place' && chosen.place === place ? 2 : focus?.places.has(place) ? 1 : 0
    const lit = houses.geometry.getAttribute('lit')
    this.blocks.forEach(({ place, name }, index) => {
      if (name && chosen?.kind === 'name') {
        lit.setX(index, chosen.name === name ? 2 : focus?.names.has(name) ? 1 : 0)
      } else {
        lit.setX(index, place ? Math.min(levelOf(place), name ? 1 : 2) : 0)
      }
    })
    lit.needsUpdate = true
    const shining = crystals.geometry.getAttribute('lit')
    this.outside.forEach((place, index) => shining.setX(index, levelOf(place)))
    shining.needsUpdate = true

    this.focused = focus
    this.trace()
  }

  private focused: Focus | null = null
  /** The size of a pixel when the arcs were drawn. */
  private tracedAt = 0

  /** Arcs from roof to roof, and the column of light over what is chosen. */
  private trace() {
    const { focused: focus } = this
    const { mark, unit } = this.shared
    this.tracedAt = unit.value
    const chosen = focus?.thing
    const spotted = chosen?.kind === 'place' ? chosen.place : chosen?.kind === 'name' ? chosen.name : null
    const home = chosen?.kind === 'place' ? chosen.place : chosen?.kind === 'name' ? chosen.name.place : null
    const [spot, tint] = [this.beam.geometry.getAttribute('spot'), this.beam.geometry.getAttribute('tint')]
    const wide = chosen?.kind === 'name' ? 5 : 13
    spot.setXYZW(
      0,
      spotted?.x ?? 0,
      spotted?.y ?? 0,
      home && focus?.firm ? wide : 0,
      home ? heightOf(home) + 330 : 0,
    )
    tint.setXYZ(0, mark.value.r * 0.8, mark.value.g * 0.8, mark.value.b * 0.8)
    spot.needsUpdate = true
    tint.needsUpdate = true

    const own = (place: Place) => (chosen?.kind === 'region' ? place.area === focus?.region : place === home)
    const [away, back] = [light('oklch(0.72 0.26 352)'), light('oklch(0.86 0.15 202)')]
    // From name to name where both files are open, and otherwise between roofs.
    const end = (place: Place, name: Name | null) => {
      const open = this.opened(place)
      const at = name && open > 0.5 ? name : place
      return { x: at.x, y: at.y, rise: Math.max(this.top(place), open * 6) }
    }
    const arcs = (focus?.links ?? []).flatMap((link) =>
      chosen?.kind === 'name'
        ? link.details.map(({ from, to }) => ({ link, a: end(link.from, from), b: end(link.to, to) }))
        : [{ link, a: end(link.from, null), b: end(link.to, null) }],
    )
    this.arcs.set(
      arcs.map(({ link, a, b }) => ({
        ax: a.x,
        ay: a.y,
        bx: b.x,
        by: b.y,
        bend: 0.05,
        width: chosen?.kind === 'place' ? 8 + Math.min(6, link.details.length * 0.4) : 5,
        color: own(link.from) ? away : back,
        alpha: chosen?.kind === 'region' ? 0.2 : focus?.firm ? 0.95 : 0.55,
        rise: [a.rise, b.rise] as const,
      })),
    )
  }

  private top(place: Place) {
    return place.outside ? place.r * 2.1 : heightOf(place) * (1 - this.opened(place))
  }

  /** How far a file has opened up, as the shader sees it. */
  private opened(place: Place) {
    const part = Math.min(1, Math.max(0, (place.r / this.shared.unit.value - 54) / 30))
    return part * part * (3 - 2 * part)
  }

  height(place: Place): number {
    return place.outside
      ? place.r * 3.4
      : heightOf(place) * (place.lines > 260 ? 1.2 : 1) * (1 - this.opened(place))
  }

  /** The tower that is hit first, because they hide each other. */
  pick(camera: Camera, x: number, y: number): Place | null {
    const { origin, direction } = camera.ray(x, y)
    let nearest: Place | null = null
    let best = Number.POSITIVE_INFINITY
    for (const place of this.model?.places ?? []) {
      if (this.opened(place) > 0.5) continue
      const half = Math.max(widthOf(place) / 2, 5 / camera.scale)
      const tall = Math.max(this.height(place), 3)
      let [enter, leave] = [0, Number.POSITIVE_INFINITY]
      for (const [from, way, low, high] of [
        [origin.x, direction.x, place.x - half, place.x + half],
        [origin.y, direction.y, 0, tall],
        [origin.z, direction.z, place.y - half, place.y + half],
      ] as const) {
        const [a, b] = [(low - from) / way, (high - from) / way]
        enter = Math.max(enter, Math.min(a, b))
        leave = Math.min(leave, Math.max(a, b))
      }
      if (enter < leave && enter < best) [nearest, best] = [place, enter]
    }
    return nearest
  }

  draw(renderer: WebGLRenderer, { camera, time, delta, lively }: Frame): boolean {
    const { shared, cars, arcs } = this
    const composer = this.composer ?? this.compose(renderer, camera)
    const hush = shared.hush.value
    const rest = this.hushed - hush
    shared.hush.value = Math.abs(rest) < 0.008 ? this.hushed : hush + rest * Math.min(1, delta * 10)
    const growing = shared.grown.value < 1
    if (growing) {
      const part = Math.min(1, this.growth + delta / GROWING)
      this.growth = part
      shared.grown.value = lively ? 1 - (1 - part) ** 3 : 1
    }
    if (lively) shared.time.value = time
    const unit = 1 / camera.scale
    shared.unit.value = unit
    // Towers sink when they open, and the arcs have to come down with them.
    if (this.focused && Math.abs(Math.log(unit / this.tracedAt)) > 0.03) this.trace()
    shared.eye.value.set(camera.x, camera.y, Math.max(camera.width, camera.height) * unit)
    this.drops.visible = lively
    for (const ribbons of [cars, arcs]) {
      ribbons.uniforms.unit!.value = unit
      ribbons.uniforms.time!.value = shared.time.value
      ribbons.uniforms.flow!.value = lively ? 1 : 0
    }
    cars.uniforms.opacity!.value = 1 - shared.hush.value * 0.72
    this.lensPass!.uniforms.time!.value = shared.time.value
    this.lensPass!.uniforms.lively!.value = lively ? 1 : 0
    composer.render(delta)
    return lively || growing || shared.hush.value !== hush
  }

  private growth = 0

  private compose(renderer: WebGLRenderer, camera: Camera) {
    const { width, height, ratio } = this.size
    const target = new WebGLRenderTarget(width * ratio, height * ratio, { type: HalfFloatType, samples: 4 })
    const composer = new EffectComposer(renderer, target)
    composer.setPixelRatio(ratio)
    composer.setSize(width, height)
    this.bloom = new UnrealBloomPass(new Vector2(width, height), 0.34, 0.55, 0.3)
    this.lensPass = new ShaderPass(lens)
    this.lensPass.uniforms.screen!.value = new Vector2(width, height)
    composer.addPass(new RenderPass(this.scene, camera.lens))
    composer.addPass(this.bloom)
    composer.addPass(this.lensPass)
    this.composer = composer
    return composer
  }

  label(label: Label, context: CanvasRenderingContext2D) {
    const { kind, look, size, x, y } = label
    const base = context.globalAlpha
    if (look === 'hushed') context.globalAlpha = base * 0.36
    const { strong, ink } = toneAt(this.tones, label.tone)
    context.lineJoin = 'round'
    if (kind === 'region') {
      const large = size * 1.16
      const text = label.text.toUpperCase()
      context.font = `700 ${large}px 'Chakra Petch', sans-serif`
      context.letterSpacing = `${large * 0.09}px`
      context.strokeStyle = 'rgb(5 3 16 / 0.72)'
      context.lineWidth = large * 0.3
      context.strokeText(text, x, y)
      // A tube of light: a wide glow, a narrow one, and a bright middle.
      context.shadowColor = strong
      context.shadowBlur = 18
      context.fillStyle = strong
      context.fillText(text, x, y)
      context.shadowBlur = 5
      context.fillStyle = look === 'marked' ? '#ffffff' : ink
      context.fillText(text, x, y)
      context.shadowBlur = 0
      context.letterSpacing = '0px'
    } else {
      const marked = look === 'marked'
      context.font = `${marked || look === 'lit' ? 700 : 500} ${size * 0.98}px 'Chakra Petch', sans-serif`
      context.strokeStyle = 'rgb(5 3 16 / 0.86)'
      context.lineWidth = 4
      context.strokeText(label.text, x, y)
      if (marked) {
        context.shadowColor = '#ff2f92'
        context.shadowBlur = 10
      }
      context.fillStyle = marked ? '#ffb3d6' : kind === 'name' ? ink : '#dcf3ff'
      context.fillText(label.text, x, y)
      context.shadowBlur = 0
      if (label.more) {
        context.font = "460 10.5px 'JetBrains Mono Variable', monospace"
        context.lineWidth = 3.4
        context.strokeText(label.more, x, y + size * 0.5 + 8)
        context.fillStyle = '#7fb4cf'
        context.fillText(label.more, x, y + size * 0.5 + 8)
      }
    }
    context.globalAlpha = base
  }

  /** A warning sign of light. */
  flag(flag: Flag, x: number, y: number, size: number, context: CanvasRenderingContext2D) {
    const isUrgent = flag === 'fix'
    const high = size * 1.3
    context.beginPath()
    context.moveTo(x, y - high)
    context.lineTo(x + high * 1.08, y + high * 0.72)
    context.lineTo(x - high * 1.08, y + high * 0.72)
    context.closePath()
    context.lineJoin = 'round'
    context.shadowColor = '#ff2f92'
    context.shadowBlur = isUrgent ? 16 : 8
    context.fillStyle = isUrgent ? '#ff2f92' : 'rgb(12 5 24 / 0.9)'
    context.fill()
    context.lineWidth = 1.8
    context.strokeStyle = isUrgent ? '#ffd3e6' : '#ff2f92'
    context.stroke()
    context.shadowBlur = 0
    context.font = `700 ${size * 1.45}px 'Chakra Petch', sans-serif`
    context.letterSpacing = '0px'
    context.fillStyle = isUrgent ? '#1a0512' : '#ff7ab8'
    context.fillText('!', x, y + size * 0.24)
  }

  resize(width: number, height: number, ratio: number) {
    this.size = { width, height, ratio }
    this.composer?.setPixelRatio(ratio)
    this.composer?.setSize(width, height)
    ;(this.lensPass?.uniforms.screen?.value as Vector2 | undefined)?.set(width, height)
  }

  dispose() {
    for (const part of [...this.parts, ...this.fixed]) {
      part.geometry.dispose()
      part.material.dispose()
    }
    this.cars.dispose()
    this.arcs.dispose()
    this.shared.glow.value?.dispose()
    this.bloom?.dispose()
    this.lensPass?.dispose()
    this.composer?.renderTarget1.dispose()
    this.composer?.renderTarget2.dispose()
    this.composer?.dispose()
  }
}

/** The same shape many times, with values of its own for each. */
function many(shape: BufferGeometry, count: number, attributes: Record<string, Attribute>) {
  const geometry = new InstancedBufferGeometry()
  geometry.index = shape.index
  for (const name of ['position', 'normal']) geometry.setAttribute(name, shape.getAttribute(name))
  for (const [name, { size, of }] of Object.entries(attributes)) {
    const values = new Float32Array(count * size)
    for (let index = 0; index < count; index += 1) values.set(of(index), index * size)
    geometry.setAttribute(name, new InstancedBufferAttribute(values, size))
  }
  geometry.instanceCount = count
  return geometry
}

/** Squares that stand on their lower edge. */
const upright = (count: number, attributes: Record<string, Attribute>) =>
  many(new PlaneGeometry(2, 1).translate(0, 0.5, 0), count, attributes)

function towers(model: MapModel, tone: (place: Place) => readonly number[]): Block[] {
  const blocks: Block[] = []
  for (const place of model.places) {
    if (place.outside) continue
    const random = seeded(place.id * 2654435)
    const [wide, high] = [widthOf(place), heightOf(place)]
    const state = place.state === 'unknown' ? 0 : place.state === 'changed' ? 2 : 1
    const bright = place.test ? 0.45 : place.entry || place.standing === 0 ? 1.5 : 1
    const color = tone(place)
    const seed = random()
    const add = (dx: number, dy: number, base: number, size: [number, number, number], shine = bright) =>
      blocks.push({
        x: place.x + dx,
        y: place.y + dy,
        base,
        radius: place.r,
        size,
        color,
        traits: [0, state, (seed + blocks.length * 0.013) % 1, shine],
        place,
        name: null,
      })
    const style = random()
    const deep = wide * (0.72 + random() * 0.3)
    if (high < 34) {
      add(0, 0, 0, [wide, high, deep])
    } else if (style < 0.34) {
      // Steps, each narrower than the one below.
      add(0, 0, 0, [wide, high * 0.42, deep], bright * 0.6)
      add(0, 0, high * 0.42, [wide * 0.74, high * 0.34, deep * 0.74], bright * 0.8)
      add(0, 0, high * 0.76, [wide * 0.46, high * 0.3, deep * 0.46])
    } else if (style < 0.62) {
      // Two towers on one foot.
      add(0, 0, 0, [wide, high * 0.2, deep], bright * 0.5)
      add(-wide * 0.24, 0, high * 0.2, [wide * 0.42, high * 0.86, deep * 0.72])
      add(wide * 0.25, deep * 0.06, high * 0.2, [wide * 0.4, high * (0.42 + random() * 0.26), deep * 0.66])
    } else {
      add(0, 0, 0, [wide * 1.02, high * 0.12 + 3, deep * 1.02], bright * 0.5)
      add(0, 0, high * 0.12 + 3, [wide * 0.72, high * 0.9, deep * 0.72])
    }
    if (place.lines > 260 || place.entry) {
      add(wide * 0.06, 0, high, [Math.max(0.9, wide * 0.03), high * 0.34, Math.max(0.9, wide * 0.03)], 2)
    }
  }
  return blocks
}

/** Low, dark houses that make a city out of single towers. */
function fillers(model: MapModel, ways: ReturnType<typeof roads>): Block[] {
  const blocks: Block[] = []
  const random = seeded(31337)
  const STEP = 5
  const taken = new Set<number>()
  const spot = (x: number, y: number) => Math.round(y / STEP) * 8192 + Math.round(x / STEP)
  for (const { from, to } of ways) {
    const { ax, ay, bx, by, bend } = between(from, to, from.area === to.area ? 0.13 : 0.09, 2)
    const [cx, cy] = [(ax + bx) / 2 + (by - ay) * bend, (ay + by) / 2 - (bx - ax) * bend]
    const steps = Math.ceil(Math.hypot(bx - ax, by - ay) / 4)
    for (let step = 0; step <= steps; step += 1) {
      const t = step / steps
      const [u, v, w] = [(1 - t) ** 2, 2 * t * (1 - t), t ** 2]
      const [x, y] = [ax * u + cx * v + bx * w, ay * u + cy * v + by * w]
      for (const [dx, dy] of [
        [0, 0],
        [STEP, 0],
        [-STEP, 0],
        [0, STEP],
        [0, -STEP],
      ])
        taken.add(spot(x + dx!, y + dy!))
    }
  }
  const GRID = 12.5
  for (const region of model.regions) {
    const { x: middleX, y: middleY, r } = region
    for (let y = middleY - r; y < middleY + r; y += GRID) {
      for (let x = middleX - r; x < middleX + r; x += GRID) {
        const [px, py] = [x + (random() - 0.5) * 6, y + (random() - 0.5) * 6]
        const [luck, wide, deep, tall, seed] = [random(), random(), random(), random(), random()]
        let near = 400
        for (const place of region.places)
          near = Math.min(near, Math.hypot(place.x - px, place.y - py) - place.r)
        if (near < 6.5 || near > 19 || luck < 0.24 || taken.has(spot(px, py))) continue
        blocks.push({
          x: px,
          y: py,
          base: 0,
          radius: 0,
          size: [4.5 + wide * 4.5, 3.5 + tall ** 2 * 17, 4.5 + deep * 4.5],
          color: [0.2, 0.3, 0.5],
          traits: [1, 1, seed, 0.2],
          place: null,
          name: null,
        })
      }
    }
  }
  return blocks
}

/** What a file is made of, as small buildings that rise when it opens. */
function inner(model: MapModel, tone: (place: Place) => readonly number[]): Block[] {
  return model.names.map((name) => {
    const isPlate = shapeOf(name) === 1
    const onPlate = name.parent && shapeOf(name.parent) === 1
    const wide = name.r * (isPlate ? 1.62 : 1.24)
    return {
      x: name.x,
      y: name.y,
      base: onPlate ? 0.7 : 0,
      radius: name.place.r,
      size: [wide, isPlate ? 0.7 : 1.6 + 1.35 * Math.sqrt(Math.min(name.lines, 400)), wide],
      color: tone(name.place),
      traits: [isPlate ? 3 : 2, 1, (name.id * 0.618) % 1, +name.public],
      place: name.place,
      name,
    }
  })
}
