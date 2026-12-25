import { PerspectiveCamera, Vector3 } from 'three'
import type { Bounds } from './model'

export type View = { x: number; y: number; /** Pixels for one unit of the map. */ scale: number }
/** Room at the edges that something else covers, in pixels. */
export type Padding = { left: number; top: number; right: number; bottom: number }

const FIELD = (28 * Math.PI) / 180
/** How fast the view follows the wheel, and slows down after a drag. */
const FOLLOW = 14
const FRICTION = 4.2

/**
 * Looks down on the map, or at an angle. The map lies on the ground: its x is
 * the x of the scene, and its y is z.
 */
export class Camera {
  readonly lens = new PerspectiveCamera(28, 1, 1, 100_000)
  x = 0
  y = 0
  scale = 1
  width = 1
  height = 1
  padding: Padding = { left: 0, top: 0, right: 0, bottom: 0 }
  /** From straight above, in radians. */
  tilt = 0
  minScale = 0.05
  maxScale = 12

  private bounds: Bounds = { left: 0, top: 0, right: 0, bottom: 0 }
  private wanted: { scale: number; atX: number; atY: number } | null = null
  private speed = { x: 0, y: 0 }
  private flight: { path: (part: number) => View; started: number; lasts: number } | null = null
  private readonly point = new Vector3()

  resize(width: number, height: number) {
    this.width = width
    this.height = height
    this.apply()
  }

  /** The map that is looked at. The view stays, but its limits change. */
  limit(bounds: Bounds) {
    this.bounds = bounds
    const fit = this.fitting(bounds)
    this.minScale = fit.scale * 0.55
    this.maxScale = Math.max(9, fit.scale * 4)
  }

  /** The view that shows all of something, in the part that nothing covers. */
  fitting(bounds: Bounds, margin = 28): View {
    const { left, top, right, bottom } = this.padding
    const wide = Math.max(80, this.width - left - right - 2 * margin)
    const high = Math.max(80, this.height - top - bottom - 2 * margin)
    // Seen at an angle, what is farther away needs less height.
    const squeeze = Math.cos(this.tilt) * 0.92 + 0.08
    const scale = Math.min(
      wide / Math.max(1, bounds.right - bounds.left),
      high / Math.max(1, (bounds.bottom - bounds.top) * squeeze),
    )
    return this.centred((bounds.left + bounds.right) / 2, (bounds.top + bounds.bottom) / 2, scale)
  }

  /** The view with a point in the middle of the part that nothing covers. */
  centred(x: number, y: number, scale: number): View {
    const { left, top, right, bottom } = this.padding
    return {
      x: x + (right - left) / 2 / scale,
      y: y + (bottom - top) / 2 / scale / Math.max(0.35, Math.cos(this.tilt)),
      scale,
    }
  }

  jump(view: View) {
    this.stop()
    this.x = view.x
    this.y = view.y
    this.scale = view.scale
    this.apply()
  }

  /** Flies to a view, a long way by rising first. */
  fly(view: View, now: number, instantly: boolean) {
    this.stop()
    if (instantly) return this.jump(view)
    const { path, length } = flightPath(this.view(), view, Math.max(this.width, this.height))
    this.flight = { path, started: now, lasts: Math.min(1500, 380 + 330 * length) }
  }

  view(): View {
    return { x: this.x, y: this.y, scale: this.scale }
  }

  stop() {
    this.flight = null
    this.wanted = null
    this.speed = { x: 0, y: 0 }
  }

  /** Moves so that what was at one point of the screen is at another. */
  drag(fromX: number, fromY: number, toX: number, toY: number) {
    this.flight = null
    this.wanted = null
    const from = this.ground(fromX, fromY)
    const to = this.ground(toX, toY)
    if (!from || !to) return
    this.x += from.x - to.x
    this.y += from.y - to.y
    this.hold()
    this.apply()
  }

  /** Lets go of a drag, in units of the map for each second. */
  release(speedX: number, speedY: number) {
    this.speed = { x: speedX, y: speedY }
  }

  /** Zooms around a point of the screen. */
  zoom(by: number, atX = this.width / 2, atY = this.height / 2) {
    this.flight = null
    this.speed = { x: 0, y: 0 }
    const from = this.wanted?.scale ?? this.scale
    this.wanted = { scale: clamp(from * by, this.minScale, this.maxScale), atX, atY }
  }

  /** Whether the view is still moving. */
  step(now: number, seconds: number): boolean {
    if (this.flight) {
      const part = Math.min(1, (now - this.flight.started) / this.flight.lasts)
      const view = this.flight.path(ease(part))
      this.x = view.x
      this.y = view.y
      this.scale = view.scale
      if (part >= 1) this.flight = null
    } else if (this.wanted) {
      const { scale, atX, atY } = this.wanted
      const before = this.ground(atX, atY)
      const rest = Math.log(scale / this.scale)
      this.scale =
        Math.abs(rest) < 0.002 ? scale : this.scale * Math.exp(rest * (1 - Math.exp(-FOLLOW * seconds)))
      this.apply()
      const after = this.ground(atX, atY)
      if (before && after) {
        this.x += before.x - after.x
        this.y += before.y - after.y
      }
      if (this.scale === scale) this.wanted = null
      this.hold()
    } else if (Math.hypot(this.speed.x, this.speed.y) * this.scale > 6) {
      this.x += this.speed.x * seconds
      this.y += this.speed.y * seconds
      const slower = Math.exp(-FRICTION * seconds)
      this.speed = { x: this.speed.x * slower, y: this.speed.y * slower }
      this.hold()
    } else {
      return false
    }
    this.apply()
    return true
  }

  /** The point of the map under a point of the screen. */
  ground(screenX: number, screenY: number, height = 0): { x: number; y: number } | null {
    const { direction, origin } = this.ray(screenX, screenY)
    if (direction.y > -1e-4) return null
    const distance = (height - origin.y) / direction.y
    return { x: origin.x + direction.x * distance, y: origin.z + direction.z * distance }
  }

  ray(screenX: number, screenY: number) {
    const origin = this.lens.position
    const direction = new Vector3((screenX / this.width) * 2 - 1, 1 - (screenY / this.height) * 2, 0.5)
      .unproject(this.lens)
      .sub(origin)
      .normalize()
    return { origin, direction }
  }

  /** Where a point of the map is on the screen, and how large a unit is there. */
  screen(x: number, y: number, height = 0): { x: number; y: number; scale: number } {
    const point = this.point.set(x, height, y).applyMatrix4(this.lens.matrixWorldInverse)
    const away = Math.max(1, -point.z)
    point.applyMatrix4(this.lens.projectionMatrix)
    return {
      x: ((point.x + 1) / 2) * this.width,
      y: ((1 - point.y) / 2) * this.height,
      scale: this.height / (2 * Math.tan(FIELD / 2) * away),
    }
  }

  private hold() {
    const { left, right, top, bottom } = this.bounds
    this.x = clamp(this.x, left, right)
    this.y = clamp(this.y, top, bottom)
  }

  apply() {
    const distance = this.height / (2 * Math.tan(FIELD / 2) * this.scale)
    const { lens, tilt } = this
    lens.aspect = this.width / this.height
    lens.near = distance * 0.05
    lens.far = distance * 12
    lens.position.set(this.x, Math.cos(tilt) * distance, this.y + Math.sin(tilt) * distance)
    lens.up.set(0, Math.sin(tilt), -Math.cos(tilt))
    lens.lookAt(this.x, 0, this.y)
    lens.updateProjectionMatrix()
    lens.updateMatrixWorld()
  }
}

export const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value))

const ease = (part: number) => (part < 0.5 ? 4 * part ** 3 : 1 - (-2 * part + 2) ** 3 / 2)

/**
 * The way from one view to another that feels shortest, after van Wijk and
 * Nuij, "Smooth and efficient zooming and panning".
 */
export function flightPath(from: View, to: View, size: number) {
  const RHO = 1.35
  const [w0, w1] = [size / from.scale, size / to.scale]
  const [dx, dy] = [to.x - from.x, to.y - from.y]
  const distance = Math.hypot(dx, dy)
  if (distance < 1e-3 * w0) {
    const length = Math.abs(Math.log(w1 / w0)) / RHO
    const path = (part: number): View => ({
      x: from.x + dx * part,
      y: from.y + dy * part,
      scale: from.scale * (to.scale / from.scale) ** part,
    })
    return { path, length }
  }
  const b = (i: 0 | 1) => {
    const [w, sign] = i === 0 ? [w0, 1] : [w1, -1]
    return (w1 ** 2 - w0 ** 2 + sign * RHO ** 4 * distance ** 2) / (2 * w * RHO ** 2 * distance)
  }
  const r = (i: 0 | 1) => Math.log(-b(i) + Math.sqrt(b(i) ** 2 + 1))
  const [r0, r1] = [r(0), r(1)]
  const length = (r1 - r0) / RHO
  const path = (part: number): View => {
    if (part >= 1) return to
    const s = part * length
    const u = (w0 / RHO ** 2) * (Math.cosh(r0) * Math.tanh(RHO * s + r0) - Math.sinh(r0))
    const w = (w0 * Math.cosh(r0)) / Math.cosh(RHO * s + r0)
    return { x: from.x + (dx * u) / distance, y: from.y + (dy * u) / distance, scale: size / w }
  }
  return { path, length }
}
