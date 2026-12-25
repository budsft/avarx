import { expect, test } from 'vitest'
import { Camera, flightPath } from './camera'

function camera(tilt = 0) {
  const camera = new Camera()
  camera.tilt = tilt
  camera.resize(1200, 800)
  camera.limit({ left: -1000, top: -800, right: 1000, bottom: 800 })
  camera.jump({ x: 100, y: 50, scale: 0.7 })
  return camera
}

test('the screen and the map lead to each other, also at an angle', () => {
  for (const tilt of [0, 0.5, 0.95]) {
    const view = camera(tilt)
    expect(view.screen(100, 50)).toMatchObject({ x: expect.closeTo(600), y: expect.closeTo(400) })
    expect(view.screen(100, 50).scale).toBeCloseTo(0.7)
    const point = view.ground(300, 620)!
    const back = view.screen(point.x, point.y)
    expect([back.x, back.y]).toEqual([expect.closeTo(300), expect.closeTo(620)])
  }
})

test('zooming keeps what is under the pointer', () => {
  const view = camera(0.6)
  const before = view.ground(900, 300)!
  view.zoom(2.5, 900, 300)
  for (let frame = 0; frame < 200 && view.step(frame * 16, 0.016); frame += 1);
  expect(view.scale).toBeCloseTo(1.75)
  const after = view.ground(900, 300)!
  expect(after.x).toBeCloseTo(before.x, 0)
  expect(after.y).toBeCloseTo(before.y, 0)
})

test('a map is fitted into the part that nothing covers', () => {
  const view = camera()
  view.padding = { left: 0, top: 60, right: 400, bottom: 0 }
  view.jump(view.fitting({ left: -500, top: -200, right: 500, bottom: 200 }, 20))
  const [left, right] = [view.screen(-500, 0), view.screen(500, 0)]
  expect(left.x).toBeCloseTo(20)
  expect(right.x).toBeCloseTo(780)
  expect(view.screen(0, 0).y).toBeCloseTo(430)
})

test('a flight begins and ends where it should', () => {
  const [from, to] = [
    { x: 0, y: 0, scale: 2 },
    { x: 3000, y: 500, scale: 3 },
  ]
  const { path, length } = flightPath(from, to, 1000)
  expect(path(0)).toEqual({ x: expect.closeTo(0), y: expect.closeTo(0), scale: expect.closeTo(2) })
  expect(path(0.99999).x).toBeCloseTo(3000, 0)
  expect(path(1)).toEqual(to)
  // It rises on the way, to show both ends.
  expect(path(0.5).scale).toBeLessThan(1)
  expect(length).toBeGreaterThan(1)
})
