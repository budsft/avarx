import { expect, test } from 'vitest'
import { outline } from './outline'

const area = (loop: { x: number; y: number }[]) =>
  Math.abs(
    loop.reduce((sum, a, index) => {
      const b = loop[(index + 1) % loop.length]!
      return sum + a.x * b.y - b.x * a.y
    }, 0) / 2,
  )

test('one circle gets a round border at the right distance', () => {
  const [loop, ...more] = outline([{ x: 100, y: -40, r: 30 }], 20)
  expect(more).toEqual([])
  for (const { x, y } of loop!) expect(Math.abs(Math.hypot(x - 100, y + 40) - 50)).toBeLessThan(2.5)
  expect(area(loop!)).toBeCloseTo(Math.PI * 50 ** 2, -3)
})

test('neighbours share a border, and what is far away has its own', () => {
  const near = [
    { x: 0, y: 0, r: 20 },
    { x: 55, y: 0, r: 20 },
  ]
  expect(outline(near, 20)).toHaveLength(1)
  expect(outline([...near, { x: 400, y: 0, r: 20 }], 20)).toHaveLength(2)
  expect(outline([], 20)).toEqual([])
})
