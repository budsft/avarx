import {
  type BufferGeometry,
  Color,
  type Mesh,
  PlaneGeometry,
  Scene,
  type ShaderMaterial,
  SRGBColorSpace,
  type WebGLRenderer,
} from 'three'
import type { Label } from '../labels'
import type { MapModel, Name, Place } from '../model'
import { outline } from '../outline'
import { rgb, token, type Tone, toneAt } from '../palette'
import { between, type Ribbon, Ribbons } from '../ribbon'
import { areas, borders, painted, squares } from '../shapes'
import type { Focus, Frame, Skin } from '../skin'

type Painted = Mesh<BufferGeometry, ShaderMaterial>

/** Pixels around a place in which its rings are drawn. */
const RIM = 9

const paper = /* glsl */ `
  uniform vec3 line;
  uniform float unit;
  varying vec2 vGround;

  float lines(float step) {
    vec2 away = abs(fract(vGround / step + 0.5) - 0.5) * step / unit;
    // Fades out before the lines come too close to each other.
    return max(1.0 - away.x, 1.0 - away.y) * smoothstep(34.0, 110.0, step / unit);
  }

  void main() {
    float strength = max(lines(100.0) * 0.5, lines(500.0));
    gl_FragColor = vec4(line, clamp(strength, 0.0, 1.0) * 0.55);
  }
`

const ground = /* glsl */ `
  varying vec2 vGround;
  void main() {
    vGround = position.xy;
    gl_Position = projectionMatrix * viewMatrix * vec4(position.x, 0.0, position.y, 1.0);
  }
`

const landVertex = /* glsl */ `
  attribute vec3 tint;
  attribute float part;
  uniform float chosen;
  uniform float hush;
  varying vec3 vTint;
  varying float vShown;
  void main() {
    vTint = tint;
    vShown = 1.0 - hush * 0.6 * step(0.5, abs(part - chosen));
    gl_Position = projectionMatrix * viewMatrix * vec4(position, 1.0);
  }
`

const borderVertex = /* glsl */ `
  attribute vec3 tint;
  attribute vec4 outward;
  attribute float part;
  uniform float unit;
  uniform float chosen;
  uniform float hush;
  varying vec3 vTint;
  varying float vAcross;
  varying float vShown;
  void main() {
    vTint = tint;
    vShown = 1.0 - hush * 0.6 * step(0.5, abs(part - chosen));
    vAcross = outward.z * 1.75;
    vec2 p = position.xz + outward.xy * vAcross * unit;
    gl_Position = projectionMatrix * viewMatrix * vec4(p.x, 0.0, p.y, 1.0);
  }
`

const spotVertex = /* glsl */ `
  attribute vec3 spot;
  attribute vec3 strong;
  attribute vec3 soft;
  attribute vec4 traits;
  attribute float lit;
  uniform float unit;
  varying vec2 vAt;
  varying float vRadius;
  varying vec3 vStrong;
  varying vec3 vSoft;
  varying vec4 vTraits;
  varying float vLit;
  void main() {
    vRadius = spot.z / unit;
    vAt = position.xz * (vRadius + ${RIM}.0);
    vStrong = strong;
    vSoft = soft;
    vTraits = traits;
    vLit = lit;
    vec2 p = spot.xy + vAt * unit;
    gl_Position = projectionMatrix * viewMatrix * vec4(p.x, 0.0, p.y, 1.0);
  }
`

const shapes = /* glsl */ `
  float box(vec2 p, vec2 half_, float round_) {
    vec2 q = abs(p) - half_ + round_;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - round_;
  }
  float cover(float distance_) { return clamp(0.5 - distance_, 0.0, 1.0); }
`

const placeFragment = /* glsl */ `
  uniform vec3 paper;
  uniform vec3 ink;
  uniform vec3 mark;
  uniform vec3 onMark;
  uniform float hush;
  varying vec2 vAt;
  varying float vRadius;
  varying vec3 vStrong;
  varying vec3 vSoft;
  varying vec4 vTraits; // state, outside, entry, test
  varying float vLit;   // 0, 1 linked, 2 chosen
  ${shapes}

  void main() {
    float r = vRadius;
    float outside = vTraits.y;
    float edge = mix(length(vAt) - r, box(vAt, vec2(r * 0.92), r * 0.34), outside);
    // What is outside of the code is an empty box.
    float open = smoothstep(mix(26.0, 5.0, outside), mix(46.0, 9.0, outside), r);
    float chosen = step(1.5, vLit);
    vec3 full = mix(vStrong, ink, outside * 0.82);
    full = mix(full, mix(paper, full, 0.52), vTraits.w); // tests step back
    vec3 body = mix(full, mix(paper, vSoft, 0.55 * (1.0 - outside)), open);
    float line = mix(0.0, 1.6, open);
    vec3 rim = mix(body, full, clamp(line, 0.0, 1.0));

    // Not described yet: only its edge, in dashes.
    float unknown = step(vTraits.x, 0.5);
    float turn = atan(vAt.y, vAt.x) * max(4.0, floor(r * 0.55)) / 3.14159;
    float dashes = smoothstep(0.32, 0.42, abs(fract(turn) - 0.5) + 0.12);
    body = mix(body, paper, unknown);
    rim = mix(rim, full, unknown);
    line = max(line, unknown * 1.5);

    body = mix(body, mark, chosen * (1.0 - open));
    rim = mix(rim, mark, chosen);

    vec3 color = mix(rim, body, cover(edge + line));
    float alpha = cover(edge) * mix(1.0, mix(1.0, dashes, 1.0 - cover(edge + line)), unknown);

    // The X on the map.
    vec2 q = abs(vec2(vAt.x + vAt.y, vAt.x - vAt.y)) * 0.7071;
    float arm = clamp(r * 0.46, 2.6, 12.0);
    float cross_ = min(box(q, vec2(arm, max(1.0, arm * 0.2)), 0.8), box(q, vec2(max(1.0, arm * 0.2), arm), 0.8));
    color = mix(color, onMark, cover(cross_) * chosen * (1.0 - open));

    // Rings: where the program begins, and what is chosen.
    float ring = cover(abs(edge - 3.6) - 0.8);
    float ringed = max(vTraits.z, chosen);
    color = mix(color, mix(ink, mark, chosen), ring * ringed);
    alpha = max(alpha, ring * ringed);

    // Something has changed since it was described.
    float changed = step(1.5, vTraits.x);
    float dot_ = length(vAt - vec2(0.7071, -0.7071) * (r + 1.0)) - 3.4;
    alpha = max(alpha, cover(dot_ - 1.5) * changed);
    color = mix(color, paper, cover(dot_ - 1.5) * changed);
    color = mix(color, mark, cover(dot_) * changed);

    float shown = mix(1.0, 0.2, hush * (1.0 - min(vLit, 1.0)));
    gl_FragColor = vec4(color, alpha * shown);
  }
`

const nameFragment = /* glsl */ `
  uniform vec3 paper;
  uniform vec3 mark;
  uniform float hush;
  uniform float unit;
  varying vec2 vAt;
  varying float vRadius;
  varying vec3 vStrong;
  varying vec3 vSoft;
  varying vec4 vTraits; // shape, shared, radius of the file, -
  varying float vLit;
  ${shapes}

  void main() {
    float open = smoothstep(30.0, 50.0, vTraits.z / unit);
    if (open <= 0.0) discard;
    float r = vRadius;
    float shape = vTraits.x;
    float edge = length(vAt) - r;
    if (shape > 2.5) edge = (abs(vAt.x) + abs(vAt.y)) * 0.7071 - r * 0.72; // type, constant
    else if (shape > 1.5) edge = box(vAt, vec2(r * 0.86), r * 0.36);       // component
    float hollow = step(0.5, shape) * step(shape, 1.5);                    // class
    float chosen = step(1.5, vLit);
    vec3 full = mix(mix(paper, vStrong, 0.62), vStrong, vTraits.y);
    full = mix(full, mark, chosen);
    vec3 color = mix(full, mix(paper, vSoft, 0.92), hollow * cover(edge + 1.3));
    float shown = mix(1.0, 0.22, hush * (1.0 - min(vLit, 1.0)));
    gl_FragColor = vec4(color, cover(edge) * open * shown);
  }
`

const shapeOf = ({ kind, r }: Name) => {
  if (['class', 'struct', 'trait', 'interface', 'enum'].includes(kind) && r > 6.5) return 1
  if (kind === 'component') return 2
  return ['type', 'constant', 'enum', 'interface', 'trait'].includes(kind) ? 3 : 0
}

/** The default look: a clean diagram, flat and quiet. */
export class DiagramSkin implements Skin {
  readonly tilt = 0
  readonly fonts = ["600 16px 'Hanken Grotesk Variable'", "500 12px 'JetBrains Mono Variable'"]
  private readonly scene = new Scene()
  private readonly shared = {
    unit: { value: 1 },
    hush: { value: 0 },
    chosen: { value: -1 },
    paper: { value: new Color() },
    ink: { value: new Color() },
    mark: { value: new Color() },
    onMark: { value: new Color() },
    line: { value: new Color() },
  }
  private readonly bonds = new Ribbons({ order: 1 })
  private readonly links = new Ribbons({ order: 4 })
  private readonly traces = new Ribbons({ order: 7 })
  private readonly grid: Painted
  private parts: Painted[] = []
  private placeMesh: Painted | null = null
  private nameMesh: Painted | null = null
  private model: MapModel | null = null
  private tones: Tone[] = []
  private hushed = 0

  constructor() {
    this.grid = painted(new PlaneGeometry(40_000, 40_000), 0, {
      vertexShader: ground,
      fragmentShader: paper,
      uniforms: this.shared,
      side: 2,
    })
    this.scene.add(this.grid, this.bonds.mesh, this.links.mesh, this.traces.mesh)
  }

  private paint(name: keyof typeof this.shared, css: string) {
    ;(this.shared[name].value as Color).setRGB(...rgb(css))
  }

  build(model: MapModel, tones: Tone[]) {
    this.model = model
    this.tones = tones
    this.paint('paper', token('--background'))
    this.paint('ink', token('--foreground'))
    this.paint('mark', token('--mark'))
    this.paint('onMark', token('--on-mark'))
    this.paint('line', mixed(token('--foreground'), token('--background'), 0.12))
    // Unlike the shaders here, three.js expects light and turns it into a colour.
    this.scene.background = new Color().setRGB(...rgb(token('--background')), SRGBColorSpace)

    for (const part of this.parts) {
      this.scene.remove(part)
      part.geometry.dispose()
      part.material.dispose()
    }
    const shape = model.regions.map((region) => outline(region.places, 21))
    const land = areas(
      model.regions.map((region, index) => ({
        loops: shape[index]!,
        color: rgb(toneAt(tones, region.tone).soft),
      })),
    )
    const edge = borders(
      model.regions.map((region, index) => ({
        loops: shape[index]!,
        color: rgb(toneAt(tones, region.tone).edge),
      })),
    )
    const landMesh = painted(land, 2, {
      vertexShader: landVertex,
      fragmentShader: `varying vec3 vTint; varying float vShown;
        void main() { gl_FragColor = vec4(vTint, vShown); }`,
      uniforms: this.shared,
      side: 2,
    })
    const edgeMesh = painted(edge, 3, {
      vertexShader: borderVertex,
      fragmentShader: `varying vec3 vTint; varying float vAcross; varying float vShown;
        void main() { gl_FragColor = vec4(vTint, vShown * clamp(1.25 - abs(vAcross), 0.0, 1.0)); }`,
      uniforms: this.shared,
      side: 2,
    })

    const { places, names } = model
    this.placeMesh = painted(
      squares(places.length, {
        spot: { size: 3, of: (index) => [places[index]!.x, places[index]!.y, places[index]!.r] },
        strong: { size: 3, of: (index) => rgb(toneAt(tones, places[index]!.area.tone).strong) },
        soft: { size: 3, of: (index) => rgb(toneAt(tones, places[index]!.area.tone).soft) },
        traits: {
          size: 4,
          of: (index) => {
            const { state, outside, entry, test } = places[index]!
            return [state === 'unknown' ? 0 : state === 'changed' ? 2 : 1, +outside, +entry, +test]
          },
        },
        lit: { size: 1, of: () => [0] },
      }),
      5,
      { vertexShader: spotVertex, fragmentShader: placeFragment, uniforms: this.shared },
    )
    // A class lies below its methods.
    const inOrder = [...names].sort((a, b) => b.r - a.r)
    this.nameOrder = inOrder
    this.nameMesh = painted(
      squares(inOrder.length, {
        spot: { size: 3, of: (index) => [inOrder[index]!.x, inOrder[index]!.y, inOrder[index]!.r] },
        strong: { size: 3, of: (index) => rgb(toneAt(tones, inOrder[index]!.place.area.tone).strong) },
        soft: { size: 3, of: (index) => rgb(toneAt(tones, inOrder[index]!.place.area.tone).soft) },
        traits: {
          size: 4,
          of: (index) => [shapeOf(inOrder[index]!), +inOrder[index]!.public, inOrder[index]!.place.r, 0],
        },
        lit: { size: 1, of: () => [0] },
      }),
      6,
      { vertexShader: spotVertex, fragmentShader: nameFragment, uniforms: this.shared },
    )
    this.parts = [landMesh, edgeMesh, this.placeMesh, this.nameMesh]
    this.scene.add(...this.parts)
    this.buildLinks(model)
  }

  private nameOrder: Name[] = []

  private buildLinks(model: MapModel) {
    const ink = rgb(token('--foreground'))
    this.bonds.set(
      model.bonds.map(({ a, b, count }) => ({
        ax: a.x,
        ay: a.y,
        bx: b.x,
        by: b.y,
        bend: 0.1,
        width: 1.5 + Math.min(12, 2.1 * Math.log2(1 + count)),
        color: ink,
        alpha: 0.1,
      })),
    )
    // What everything uses would cover the rest, so its links are fainter.
    const faint = (place: Place) => 1 / Math.sqrt(1 + place.in.length / 12)
    this.links.set(
      model.links.map(({ from, to, told, details }) => ({
        ...between(from, to, from.area === to.area ? 0.12 : 0.07),
        width: 0.9 + Math.min(1.6, details.length * 0.12),
        color: ink,
        alpha: (from.area === to.area ? 0.26 : 0.11) * faint(to) * (told ? 1.9 : 1),
      })),
    )
  }

  focus(focus: Focus | null) {
    this.hushed = focus ? (focus.firm ? 1 : 0.5) : 0
    const { model, placeMesh, nameMesh } = this
    if (!model || !placeMesh || !nameMesh) return
    this.shared.chosen.value = focus?.region ? model.regions.indexOf(focus.region) : -1
    const chosen = focus?.thing
    const light = (mesh: Painted, count: number, of: (index: number) => number) => {
      const attribute = mesh.geometry.getAttribute('lit')
      for (let index = 0; index < count; index += 1) attribute.setX(index, of(index))
      attribute.needsUpdate = true
    }
    light(placeMesh, model.places.length, (index) => {
      const place = model.places[index]!
      if (chosen?.kind === 'place' && chosen.place === place) return 2
      return focus?.places.has(place) ? 1 : 0
    })
    light(nameMesh, this.nameOrder.length, (index) => {
      const name = this.nameOrder[index]!
      if (chosen?.kind === 'name') return chosen.name === name ? 2 : focus?.names.has(name) ? 1 : 0
      return focus?.places.has(name.place) ? 1 : 0
    })
    this.traces.set(focus ? this.trace(focus) : [])
  }

  /** The links of what is looked at. Those that lead away are red. */
  private trace(focus: Focus): Ribbon[] {
    const [mark, ink] = [rgb(token('--mark')), rgb(token('--foreground'))]
    const { thing } = focus
    if (thing.kind === 'name') {
      return focus.links.flatMap((link) =>
        link.details.map(({ from, to }) => {
          const out = from !== null && focus.names.has(from) && from.place === thing.name.place
          const line = between(from ?? link.from, to ?? link.to, 0.08, 1)
          return { ...line, width: 1.7, color: out ? mark : ink, alpha: out ? 0.95 : 0.6 }
        }),
      )
    }
    const isOut = (from: Place) =>
      thing.kind === 'place' ? from === thing.place : from.area === focus.region
    return focus.links.map(({ from, to, details }) => {
      const out = isOut(from)
      const strength = thing.kind === 'region' ? 0.4 : 0.9
      return {
        ...between(from, to, from.area === to.area ? 0.12 : 0.07, 4 / 1.2),
        width: 1.5 + Math.min(2, details.length * 0.15),
        color: out ? mark : ink,
        alpha: (out ? 1 : 0.62) * strength,
      }
    })
  }

  draw(renderer: WebGLRenderer, { camera, time, delta, lively }: Frame): boolean {
    const { shared, bonds, links, traces } = this
    const step = this.hushed - shared.hush.value
    shared.hush.value += Math.abs(step) < 0.01 ? step : step * Math.min(1, delta * 12)
    const unit = 1 / camera.scale
    shared.unit.value = unit
    // From afar, what is between two regions counts. From close up, the files.
    const near = Math.min(1, Math.max(0, (camera.scale - 0.55) / 0.75))
    const rest = 1 - shared.hush.value * 0.85
    bonds.uniforms.opacity!.value = (1 - near) * rest
    links.uniforms.opacity!.value = (0.55 + near * 0.6) * rest
    for (const ribbons of [bonds, links, traces]) ribbons.uniforms.unit!.value = unit
    traces.uniforms.flow!.value = lively ? 1 : 0.35
    traces.uniforms.time!.value = lively ? time : 0
    renderer.render(this.scene, camera.lens)
    return step !== 0 || (lively && traces.mesh.visible)
  }

  label(label: Label, context: CanvasRenderingContext2D) {
    const tone = toneAt(this.tones, label.tone)
    const { kind, look, size, x, y } = label
    const marked = look === 'marked'
    const base = context.globalAlpha
    if (look === 'hushed') context.globalAlpha = base * (kind === 'region' ? 0.3 : 0.35)
    const family = "'Hanken Grotesk Variable', sans-serif"
    const weight = kind === 'region' ? 660 : marked || look === 'lit' ? 640 : kind === 'place' ? 560 : 500
    context.font = `${weight} ${size}px ${family}`
    context.letterSpacing = kind === 'region' ? '-0.01em' : '0px'
    context.lineJoin = 'round'
    const halo = kind === 'region' ? tone.soft : this.halo()
    context.strokeStyle = halo
    context.lineWidth = kind === 'region' ? size * 0.34 : 3.6
    context.strokeText(label.text, x, y)
    context.fillStyle = marked ? this.css('--mark') : kind === 'region' ? tone.ink : this.css('--foreground')
    context.fillText(label.text, x, y)
    if (label.more) {
      context.font = "480 10.5px 'JetBrains Mono Variable', monospace"
      context.lineWidth = 3
      context.strokeText(label.more, x, y + size * 0.5 + 7)
      context.fillStyle = this.css('--muted-foreground')
      context.fillText(label.more, x, y + size * 0.5 + 7)
    }
    context.globalAlpha = base
  }

  private readonly cached = new Map<string, string>()

  private css(name: string) {
    let value = this.cached.get(name)
    if (!value) {
      value = token(name)
      this.cached.set(name, value)
    }
    return value
  }

  private halo() {
    return this.css('--background')
  }

  resize() {}

  dispose() {
    for (const part of [...this.parts, this.grid]) {
      part.geometry.dispose()
      part.material.dispose()
    }
    for (const ribbons of [this.bonds, this.links, this.traces]) ribbons.dispose()
  }
}

/** A colour with a share of another one, for lines on a ground. */
function mixed(color: string, ground: string, share: number) {
  const [a, b] = [rgb(color), rgb(ground)]
  const part = (index: 0 | 1 | 2) => Math.round((a[index] * share + b[index] * (1 - share)) * 255)
  return `rgb(${part(0)} ${part(1)} ${part(2)})`
}
