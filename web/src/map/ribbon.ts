import {
  type Blending,
  BufferAttribute,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  type IUniform,
  Mesh,
  NormalBlending,
  ShaderMaterial,
  Vector3,
} from 'three'

/** A curved line between two points of the map. */
export type Ribbon = {
  ax: number
  ay: number
  bx: number
  by: number
  /** How far the middle is pulled aside, as a part of the length. */
  bend: number
  /** In pixels. */
  width: number
  color: readonly [number, number, number]
  alpha: number
  /** How high it begins and ends, if not on the ground. */
  rise?: readonly [number, number]
}

const SEGMENTS = 22

const vertex = /* glsl */ `
  attribute vec4 ends;
  attribute vec3 curve; // control point, width in pixels
  attribute vec4 tint;
  attribute vec2 rise;
  uniform float unit; // of the map, for one pixel
  uniform float height;
  uniform float arch;
  varying vec4 vTint;
  varying float vAcross;
  varying float vAlong;
  varying float vLength;
  varying float vWidth;

  void main() {
    float t = position.x;
    vec2 a = ends.xy, b = ends.zw, c = curve.xy;
    vec2 p = mix(mix(a, c, t), mix(c, b, t), t);
    vec2 ahead = normalize(mix(c - a, b - c, t) + 1e-5);
    // One more pixel at each side, in which the line fades out.
    float reach = (curve.z * 0.5 + 1.0);
    p += vec2(-ahead.y, ahead.x) * position.y * reach * unit;
    vLength = length(b - a);
    vTint = tint;
    vAcross = position.y * reach;
    vWidth = curve.z;
    vAlong = t;
    float up = height + mix(rise.x, rise.y, t) + arch * vLength * 4.0 * t * (1.0 - t);
    gl_Position = projectionMatrix * viewMatrix * vec4(p.x, up, p.y, 1.0);
  }
`

const plain = /* glsl */ `
  uniform float opacity;
  uniform float time;
  uniform float flow;
  uniform float unit;
  varying vec4 vTint;
  varying float vAcross;
  varying float vAlong;
  varying float vLength;
  varying float vWidth;

  void main() {
    float edge = clamp(vWidth * 0.5 + 0.5 - abs(vAcross), 0.0, 1.0);
    // Lighter where it comes from and full where it leads to.
    float run = vAlong * vLength / unit;
    float beat = smoothstep(0.35, 0.0, abs(fract(run / 46.0 - time * 1.1) - 0.5) - 0.12);
    float alpha = mix(1.0, mix(0.45, 1.0, vAlong) * mix(0.62, 1.0, beat), flow);
    gl_FragColor = vec4(vTint.rgb, vTint.a * edge * opacity * alpha);
  }
`

/** Draws thousands of curved lines at once, with a width in pixels. */
export class Ribbons {
  readonly mesh: Mesh<InstancedBufferGeometry, ShaderMaterial>
  readonly uniforms: Record<string, IUniform>

  constructor(options: {
    order: number
    height?: number
    fragment?: string
    blending?: Blending
    uniforms?: Record<string, IUniform>
    /** Whether things that stand in front hide it. */
    solid?: boolean
  }) {
    this.uniforms = {
      unit: { value: 1 },
      time: { value: 0 },
      flow: { value: 0 },
      opacity: { value: 1 },
      arch: { value: 0 },
      height: { value: options.height ?? 0 },
      eye: { value: new Vector3() },
      ...options.uniforms,
    }
    const material = new ShaderMaterial({
      vertexShader: vertex,
      fragmentShader: options.fragment ?? plain,
      uniforms: this.uniforms,
      transparent: true,
      depthTest: options.solid ?? false,
      depthWrite: false,
      blending: options.blending ?? NormalBlending,
    })
    this.mesh = new Mesh(new InstancedBufferGeometry(), material)
    this.mesh.frustumCulled = false
    this.mesh.renderOrder = options.order
  }

  set(ribbons: Ribbon[]) {
    const strip = new Float32Array((SEGMENTS + 1) * 6)
    const index: number[] = []
    for (let step = 0; step <= SEGMENTS; step += 1) {
      strip.set([step / SEGMENTS, -1, 0, step / SEGMENTS, 1, 0], step * 6)
      if (step < SEGMENTS) {
        const at = step * 2
        index.push(at, at + 1, at + 2, at + 1, at + 3, at + 2)
      }
    }
    const count = ribbons.length
    const ends = new Float32Array(count * 4)
    const curve = new Float32Array(count * 3)
    const tint = new Float32Array(count * 4)
    const heights = new Float32Array(count * 2)
    ribbons.forEach(({ ax, ay, bx, by, bend, width, color, alpha, rise }, at) => {
      ends.set([ax, ay, bx, by], at * 4)
      curve.set([(ax + bx) / 2 + (by - ay) * bend, (ay + by) / 2 - (bx - ax) * bend, width], at * 3)
      tint.set([...color, alpha], at * 4)
      if (rise) heights.set(rise, at * 2)
    })
    const geometry = new InstancedBufferGeometry()
    geometry.setAttribute('position', new BufferAttribute(strip, 3))
    geometry.setIndex(index)
    geometry.setAttribute('ends', new InstancedBufferAttribute(ends, 4))
    geometry.setAttribute('curve', new InstancedBufferAttribute(curve, 3))
    geometry.setAttribute('tint', new InstancedBufferAttribute(tint, 4))
    geometry.setAttribute('rise', new InstancedBufferAttribute(heights, 2))
    geometry.instanceCount = count
    this.mesh.geometry.dispose()
    this.mesh.geometry = geometry
    this.mesh.visible = count > 0
  }

  dispose() {
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}

type Circle = { x: number; y: number; r: number }

/** The part of a line between two circles that is outside of both. */
export function between(a: Circle, b: Circle, bend: number, gap = 1.5) {
  const [dx, dy] = [b.x - a.x, b.y - a.y]
  const length = Math.hypot(dx, dy) || 1
  // It leaves and arrives in the direction of its bend.
  const [cx, cy] = [(a.x + b.x) / 2 + dy * bend, (a.y + b.y) / 2 - dx * bend]
  const towards = (from: Circle) => {
    const [x, y] = [cx - from.x, cy - from.y]
    const far = Math.hypot(x, y) || 1
    const reach = Math.min(from.r + gap, length * 0.45)
    return [from.x + (x / far) * reach, from.y + (y / far) * reach] as const
  }
  const [ax, ay] = towards(a)
  const [bx, by] = towards(b)
  return { ax, ay, bx, by, bend }
}
