import { WebGLRenderer } from 'three'
import { Camera, clamp, type Padding } from './camera'
import { type Flag, Labels } from './labels'
import {
  type Bounds,
  keyOf,
  type Link,
  MapModel,
  type Name,
  type Place,
  type Region,
  type Thing,
} from './model'
import type { Tone } from './palette'
import type { Focus, Skin } from './skin'

export type Callbacks = {
  /** What was pressed, or nothing for the empty ground. */
  onSelect: (thing: Thing | null) => void
  /** What the pointer is at, and where it is. */
  onHover: (thing: Thing | null, x: number, y: number) => void
}

/** Pointer movements below this are a press and not a drag. */
const STILL = 5
/** Sharper than this costs a lot and nobody sees it. */
const MAX_RATIO = 2

/** Draws a map and lets people move through it. The look comes from a skin. */
export class MapEngine {
  readonly camera = new Camera()
  private readonly renderer: WebGLRenderer
  private readonly labels = new Labels()
  private readonly observer: ResizeObserver
  private readonly pointers = new Map<number, { x: number; y: number }>()
  private skin: Skin | null = null
  private tones: Tone[] = []
  private model = new MapModel({ regions: [], places: [], names: [], links: [] })
  private selected: Thing | null = null
  private hovered: Thing | null = null
  private request = 0
  private last = 0
  private started = performance.now()
  private drag: { x: number; y: number; moved: number; at: number; speedX: number; speedY: number } | null =
    null
  private pinch = 0
  private lively = true
  private placed = false

  constructor(
    private readonly host: HTMLElement,
    private readonly callbacks: Callbacks,
    private readonly calm: () => boolean,
  ) {
    this.renderer = new WebGLRenderer({ antialias: true, alpha: false, powerPreference: 'high-performance' })
    const { domElement } = this.renderer
    domElement.className = 'absolute inset-0 size-full touch-none outline-none'
    host.append(domElement, this.labels.canvas)
    this.observer = new ResizeObserver(() => this.resize())
    this.observer.observe(host)
    this.listen(host)
    this.resize()
  }

  /** Changes the look. The view and what is selected stay. */
  setSkin(skin: Skin, tones: Tone[]) {
    const before = this.skin
    this.skin = skin
    this.tones = tones
    skin.resize(this.camera.width, this.camera.height, this.ratio())
    skin.build(this.model, tones)
    const leaned = this.camera.tilt !== skin.tilt
    this.camera.tilt = skin.tilt
    this.camera.limit(this.model.bounds)
    // The first skin decides how the camera leans, and so what fits.
    if (leaned && !before) {
      if (this.selected) this.show(this.selected, true)
      else this.fit(true)
    }
    this.camera.apply()
    this.applyFocus()
    before?.dispose()
    void Promise.all(skin.fonts.map((font) => document.fonts.load(font))).then(() => {
      this.labels.remeasure()
      this.wake()
    })
    this.labels.remeasure()
    this.wake()
  }

  /** Shows another map, or a new state of the same one. */
  setModel(model: MapModel, isSame: boolean) {
    this.model = model
    this.labels.build(model)
    this.camera.limit(model.bounds)
    this.skin?.build(model, this.tones)
    // What was selected is another object now, if it is still there.
    this.selected = this.selected && model.find(keyOf(this.selected))
    this.hovered = null
    this.applyFocus()
    if (!isSame || !this.placed) {
      if (this.selected) this.show(this.selected, true)
      else this.fit(true)
    }
    this.placed = model.places.length > 0
    this.wake()
  }

  /** Marks files that there is advice on, by their path. */
  setFlags(flags: ReadonlyMap<string, Flag>) {
    this.labels.setFlags(flags)
    this.wake()
  }

  setLively(lively: boolean) {
    this.lively = lively
    this.wake()
  }

  setPadding(padding: Padding) {
    this.camera.padding = padding
  }

  select(thing: Thing | null) {
    this.selected = thing
    this.hovered = null
    this.applyFocus()
    this.wake()
  }

  /** Brings something into view, with what it is linked to. */
  show(thing: Thing, instantly = false) {
    const { camera } = this
    if (thing.kind === 'region') return this.flyTo(camera.fitting(boundsOf([thing.region]), 40), instantly)
    if (thing.kind === 'name') {
      const { x, y, r, place } = thing.name
      const opens = this.skin?.opens ?? 60
      if (place.r * camera.scale > opens && this.sees(x, y)) return
      return this.flyTo(
        camera.centred(x, y, clamp(13 / r, (opens * 1.7) / place.r, camera.maxScale)),
        instantly,
      )
    }
    const { place } = thing
    const linked = [place, ...place.out.map(({ to }) => to), ...place.in.map(({ from }) => from)]
    if (this.sees(place.x, place.y) && linked.every(({ x, y }) => this.sees(x, y, 0))) return
    const view = camera.fitting(boundsOf(linked), 70)
    this.flyTo(view.scale > 2.4 ? camera.centred(place.x, place.y, 2.4) : view, instantly)
  }

  /** Whether a point of the map is where nothing covers it. */
  private sees(x: number, y: number, margin = 40) {
    const { camera } = this
    const at = camera.screen(x, y)
    const { left, right, top, bottom } = camera.padding
    return (
      at.x > left + margin &&
      at.x < camera.width - right - margin &&
      at.y > top + margin &&
      at.y < camera.height - bottom - margin
    )
  }

  fit(instantly = false) {
    const { left, top, right, bottom } = this.model.bounds
    const reach = this.skin?.reach ?? 0
    const all = { left: left - reach, top: top - reach, right: right + reach, bottom: bottom + reach }
    this.flyTo(this.camera.fitting(all), instantly)
  }

  zoom(by: number) {
    const { left, right, top, bottom } = this.camera.padding
    const [width, height] = [this.camera.width, this.camera.height]
    this.camera.zoom(by, (width + left - right) / 2, (height + top - bottom) / 2)
    this.wake()
  }

  private flyTo(view: { x: number; y: number; scale: number }, instantly = false) {
    this.camera.fly(view, performance.now(), instantly || this.calm())
    this.wake()
  }

  dispose() {
    cancelAnimationFrame(this.request)
    this.observer.disconnect()
    this.skin?.dispose()
    this.renderer.dispose()
    this.renderer.domElement.remove()
    this.labels.canvas.remove()
  }

  // Drawing ------------------------------------------------------------------

  private wake() {
    if (!this.request) this.request = requestAnimationFrame(this.frame)
  }

  private readonly frame = (now: number) => {
    this.request = 0
    const { skin, camera } = this
    if (!skin) return
    // After a pause, time goes on from where it was.
    const delta = Math.min(0.05, (now - this.last) / 1000)
    this.last = now
    const travelling = camera.step(now, delta)
    const time = (now - this.started) / 1000
    const lively = this.lively && !this.calm()
    const alive = skin.draw(this.renderer, { camera, time, delta, lively })
    const writing = this.labels.draw(camera, skin, this.focus, delta)
    if (travelling || alive || writing || this.pointers.size) this.wake()
  }

  private resize() {
    const { clientWidth: width, clientHeight: height } = this.host
    if (!width || !height) return
    const ratio = this.ratio()
    this.renderer.setPixelRatio(ratio)
    this.renderer.setSize(width, height, false)
    this.labels.resize(width, height, ratio)
    const first = this.camera.width <= 1
    this.camera.resize(width, height)
    this.camera.limit(this.model.bounds)
    this.skin?.resize(width, height, ratio)
    if (first && this.placed) this.fit(true)
    this.wake()
  }

  private ratio() {
    return Math.min(MAX_RATIO, window.devicePixelRatio || 1)
  }

  // Focus --------------------------------------------------------------------

  private focus: Focus | null = null

  private applyFocus() {
    const thing = this.selected ?? this.hovered
    this.focus = thing && focusOn(thing, this.selected !== null)
    this.skin?.focus(this.focus)
  }

  /** What is at a point of the screen. */
  private at(x: number, y: number): Thing | null {
    const { camera, skin, model } = this
    const picked = skin?.pick?.(camera, x, y)
    if (picked) return { kind: 'place', place: picked }
    const ground = camera.ground(x, y)
    if (!ground) return null
    const reach = 6 / camera.scale
    let nearest: Place | null = null
    let best = reach
    for (const place of model.places) {
      const distance = Math.hypot(place.x - ground.x, place.y - ground.y) - place.r
      if (distance < best) [nearest, best] = [place, distance]
    }
    if (nearest) {
      if (skin && nearest.r * camera.scale > skin.opens) {
        let inner: Name | null = null
        let smallest = Number.POSITIVE_INFINITY
        for (const name of nearest.names) {
          const inside = Math.hypot(name.x - ground.x, name.y - ground.y) < name.r + reach * 0.4
          if (inside && name.r < smallest) [inner, smallest] = [name, name.r]
        }
        if (inner) return { kind: 'name', name: inner }
      }
      return { kind: 'place', place: nearest }
    }
    let region: Region | null = null
    let closest = 27
    for (const place of model.places) {
      const distance = Math.hypot(place.x - ground.x, place.y - ground.y) - place.r
      if (distance < closest) [region, closest] = [place.area, distance]
    }
    return region && { kind: 'region', region }
  }

  // Input --------------------------------------------------------------------

  private listen(host: HTMLElement) {
    const point = (event: PointerEvent | WheelEvent | MouseEvent) => {
      const box = host.getBoundingClientRect()
      return { x: event.clientX - box.left, y: event.clientY - box.top }
    }
    host.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return
      host.setPointerCapture(event.pointerId)
      const at = point(event)
      this.pointers.set(event.pointerId, at)
      this.camera.stop()
      this.pinch = this.spread()
      this.drag = { ...at, moved: 0, at: event.timeStamp, speedX: 0, speedY: 0 }
      this.wake()
    })
    host.addEventListener('pointermove', (event) => {
      const at = point(event)
      if (!this.pointers.has(event.pointerId)) {
        if (event.pointerType === 'mouse') this.hover(at.x, at.y)
        return
      }
      const before = this.middle()
      this.pointers.set(event.pointerId, at)
      const after = this.middle()
      const { drag } = this
      if (!drag) return
      drag.moved += Math.hypot(after.x - before.x, after.y - before.y)
      if (this.pointers.size > 1) {
        const spread = this.spread()
        if (this.pinch > 0) {
          this.camera.zoom(spread / this.pinch, after.x, after.y)
          // Fingers expect the map to stick to them.
          this.camera.step(0, 1)
        }
        this.pinch = spread
      }
      if (drag.moved < STILL) return
      if (host.dataset.dragging !== 'true') {
        host.dataset.dragging = 'true'
        this.hover(-1, -1)
      }
      const passed = Math.max(1, event.timeStamp - drag.at) / 1000
      const [x, y] = [this.camera.x, this.camera.y]
      this.camera.drag(before.x, before.y, after.x, after.y)
      drag.speedX += ((this.camera.x - x) / passed - drag.speedX) * 0.35
      drag.speedY += ((this.camera.y - y) / passed - drag.speedY) * 0.35
      drag.at = event.timeStamp
      this.wake()
    })
    const release = (event: PointerEvent) => {
      if (!this.pointers.delete(event.pointerId)) return
      this.pinch = this.spread()
      const { drag } = this
      if (this.pointers.size || !drag) return
      this.drag = null
      delete host.dataset.dragging
      if (drag.moved >= STILL) {
        // A pause before letting go means that this is where it should stay.
        if (event.timeStamp - drag.at < 60) this.camera.release(drag.speedX, drag.speedY)
      } else if (event.type === 'pointerup') {
        const at = point(event)
        const thing = this.at(at.x, at.y)
        const same = thing && this.selected && keyOf(thing) === keyOf(this.selected)
        this.callbacks.onSelect(same ? null : thing)
      }
      this.wake()
    }
    host.addEventListener('pointerup', release)
    host.addEventListener('pointercancel', release)
    host.addEventListener('pointerleave', () => this.hover(-1, -1))
    host.addEventListener(
      'wheel',
      (event) => {
        event.preventDefault()
        const at = point(event)
        // Lines in Firefox, pixels elsewhere. A pinch on a trackpad comes with
        // the control key and small numbers.
        const pixels = event.deltaMode === 1 ? event.deltaY * 32 : event.deltaY
        const strength = event.ctrlKey ? 0.011 : 0.0017
        this.camera.zoom(Math.exp(-clamp(pixels, -400, 400) * strength), at.x, at.y)
        this.wake()
      },
      { passive: false },
    )
    host.addEventListener('dblclick', (event) => {
      const at = point(event)
      this.camera.zoom(2.2, at.x, at.y)
      this.wake()
    })
    host.addEventListener('keydown', (event) => {
      const step = 90 / this.camera.scale
      const moves: Record<string, () => void> = {
        ArrowLeft: () => this.nudge(-step, 0),
        ArrowRight: () => this.nudge(step, 0),
        ArrowUp: () => this.nudge(0, -step),
        ArrowDown: () => this.nudge(0, step),
        '+': () => this.zoom(1.5),
        '=': () => this.zoom(1.5),
        '-': () => this.zoom(1 / 1.5),
        '0': () => this.fit(),
        Escape: () => this.callbacks.onSelect(null),
      }
      const move = event.ctrlKey || event.metaKey || event.altKey ? undefined : moves[event.key]
      if (!move) return
      event.preventDefault()
      move()
    })
  }

  private nudge(x: number, y: number) {
    const view = this.camera.view()
    this.flyTo({ ...view, x: view.x + x, y: view.y + y })
  }

  private hover(x: number, y: number) {
    const thing = x < 0 ? null : this.at(x, y)
    const [before, after] = [this.hovered && keyOf(this.hovered), thing && keyOf(thing)]
    this.hovered = thing
    this.host.dataset.pointing = thing && thing.kind !== 'region' ? 'true' : 'false'
    this.callbacks.onHover(thing, x, y)
    if (this.skin?.point) {
      this.skin.point(x < 0 ? null : this.camera.ground(x, y))
      this.wake()
    }
    if (before === after || this.selected) return
    this.applyFocus()
    this.wake()
  }

  private middle() {
    const all = [...this.pointers.values()]
    const count = Math.max(1, all.length)
    return {
      x: all.reduce((sum, { x }) => sum + x, 0) / count,
      y: all.reduce((sum, { y }) => sum + y, 0) / count,
    }
  }

  private spread() {
    const [a, b] = this.pointers.values()
    return a && b ? Math.hypot(a.x - b.x, a.y - b.y) : 0
  }
}

const boundsOf = (circles: { x: number; y: number; r: number }[]): Bounds => ({
  left: Math.min(...circles.map(({ x, r }) => x - r)),
  top: Math.min(...circles.map(({ y, r }) => y - r)),
  right: Math.max(...circles.map(({ x, r }) => x + r)),
  bottom: Math.max(...circles.map(({ y, r }) => y + r)),
})

/** Everything that belongs to something: its links and what is at their ends. */
export function focusOn(thing: Thing, firm: boolean): Focus {
  const places = new Set<Place>()
  const names = new Set<Name>()
  let links: Link[] = []
  if (thing.kind === 'region') {
    for (const place of thing.region.places) places.add(place)
    links = thing.region.places.flatMap((place) =>
      [...place.out, ...place.in].filter(({ from, to }) => from.area !== to.area),
    )
    return { thing, firm, region: thing.region, places, names, links }
  }
  if (thing.kind === 'place') {
    const { place } = thing
    links = [...place.out, ...place.in]
  } else {
    const { name } = thing
    names.add(name)
    // The methods of a class are part of it.
    for (const other of name.place.names) if (other.parent === name) names.add(other)
    const own = new Set(names)
    for (const link of [...name.place.out, ...name.place.in]) {
      const details = link.details.filter(({ from, to }) => (from && own.has(from)) || (to && own.has(to)))
      if (!details.length) continue
      links.push({ ...link, details })
      for (const { from, to } of details) {
        if (from) names.add(from)
        if (to) names.add(to)
      }
    }
    places.add(name.place)
  }
  if (thing.kind === 'place') places.add(thing.place)
  for (const { from, to } of links) places.add(from).add(to)
  return { thing, firm, region: null, places, names, links }
}
