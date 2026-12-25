import type { Name } from '../model'

/** Pixels around a spot in which rings, shadows and light are drawn. */
export const RIM = 12

/** Files and names lie flat on the ground, with everything measured in pixels. */
export const spotVertex = /* glsl */ `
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

/** How a name is drawn: 0 a dot, 1 a ring around others, 2 a square, 3 a diamond. */
export function shapeOf({ kind, r }: Name) {
  if (['class', 'struct', 'trait', 'interface', 'enum'].includes(kind) && r > 6.5) return 1
  if (kind === 'component') return 2
  return ['type', 'constant', 'enum', 'interface', 'trait'].includes(kind) ? 3 : 0
}
