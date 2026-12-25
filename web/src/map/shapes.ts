import {
  BufferAttribute,
  BufferGeometry,
  InstancedBufferAttribute,
  InstancedBufferGeometry,
  type IUniform,
  Mesh,
  ShaderMaterial,
  type ShaderMaterialParameters,
  ShapeUtils,
  Vector2,
} from 'three'
import type { Loop } from './outline'

/** One value for each instance, with so many numbers. */
export type Attribute = { size: number; of: (index: number) => readonly number[] }

/** The same square many times, each with values of its own. */
export function squares(count: number, attributes: Record<string, Attribute>): InstancedBufferGeometry {
  const geometry = new InstancedBufferGeometry()
  geometry.setAttribute(
    'position',
    new BufferAttribute(new Float32Array([-1, 0, -1, 1, 0, -1, 1, 0, 1, -1, 0, 1]), 3),
  )
  geometry.setIndex([0, 2, 1, 0, 3, 2])
  for (const [name, { size, of }] of Object.entries(attributes)) {
    const values = new Float32Array(count * size)
    for (let index = 0; index < count; index += 1) values.set(of(index), index * size)
    geometry.setAttribute(name, new InstancedBufferAttribute(values, size))
  }
  geometry.instanceCount = count
  return geometry
}

/** A mesh that is always drawn, in a fixed order, with its own shaders. */
export function painted(
  geometry: BufferGeometry,
  order: number,
  parameters: ShaderMaterialParameters & { uniforms: Record<string, IUniform> },
): Mesh<BufferGeometry, ShaderMaterial> {
  const material = new ShaderMaterial({
    transparent: true,
    depthTest: false,
    depthWrite: false,
    ...parameters,
  })
  const mesh = new Mesh(geometry, material)
  mesh.frustumCulled = false
  mesh.renderOrder = order
  return mesh
}

/** Areas with a colour each, flat on the ground. */
export function areas(parts: { loops: Loop[]; color: readonly number[] }[]): BufferGeometry {
  const position: number[] = []
  const color: number[] = []
  const part: number[] = []
  const index: number[] = []
  parts.forEach(({ loops, color: tint }, number) => {
    for (const loop of loops) {
      const start = position.length / 3
      for (const { x, y } of loop) {
        position.push(x, 0, y)
        color.push(tint[0]!, tint[1]!, tint[2]!)
        part.push(number)
      }
      const contour = loop.map(({ x, y }) => new Vector2(x, y))
      for (const [a, b, c] of ShapeUtils.triangulateShape(contour, [])) {
        index.push(start + a!, start + b!, start + c!)
      }
    }
  })
  const geometry = new BufferGeometry()
  geometry.setAttribute('position', new BufferAttribute(new Float32Array(position), 3))
  geometry.setAttribute('tint', new BufferAttribute(new Float32Array(color), 3))
  geometry.setAttribute('part', new BufferAttribute(new Float32Array(part), 1))
  geometry.setIndex(index)
  return geometry
}

/** Closed lines. Their width is up to the shader, which gets the way outwards. */
export function borders(parts: { loops: Loop[]; color: readonly number[] }[]): BufferGeometry {
  const position: number[] = []
  const color: number[] = []
  const outward: number[] = []
  const part: number[] = []
  const index: number[] = []
  parts.forEach(({ loops, color: tint }, number) => {
    for (const loop of loops) {
      const start = position.length / 3
      let length = 0
      loop.forEach((point, at) => {
        const before = loop[(at + loop.length - 1) % loop.length]!
        const after = loop[(at + 1) % loop.length]!
        const [dx, dy] = [after.x - before.x, after.y - before.y]
        const far = Math.hypot(dx, dy) || 1
        length += Math.hypot(point.x - before.x, point.y - before.y)
        for (const side of [-1, 1]) {
          position.push(point.x, 0, point.y)
          outward.push(dy / far, -dx / far, side, length)
          color.push(tint[0]!, tint[1]!, tint[2]!)
          part.push(number)
        }
        const [a, b] = [start + at * 2, start + ((at + 1) % loop.length) * 2]
        index.push(a, a + 1, b, a + 1, b + 1, b)
      })
    }
  })
  const geometry = new BufferGeometry()
  geometry.setAttribute('position', new BufferAttribute(new Float32Array(position), 3))
  geometry.setAttribute('outward', new BufferAttribute(new Float32Array(outward), 4))
  geometry.setAttribute('tint', new BufferAttribute(new Float32Array(color), 3))
  geometry.setAttribute('part', new BufferAttribute(new Float32Array(part), 1))
  geometry.setIndex(index)
  return geometry
}
