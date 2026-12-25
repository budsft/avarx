import type { Camera } from './camera'
import { type MapModel, type Name, type Place, type Region, shortName, titleOf } from './model'
import type { Focus, Skin } from './skin'

export type Label = {
  kind: 'region' | 'place' | 'name'
  text: string
  /** A second line: the path of a file that is seen from close up. */
  more: string
  tone: number
  /** Where it is on the screen: the middle of the line of text. */
  x: number
  y: number
  /** Height of the text in pixels. */
  size: number
  look: 'plain' | 'hushed' | 'lit' | 'marked'
  /** From 0 to 1, for coming and going. */
  shown: number
  source: Region | Place | Name
}

/** Whether something should be fixed, or could be better. */
export type Flag = 'fix' | 'improve'

type Entry = Label & {
  priority: number
  wanted: boolean
  wide: number
  measured: string
  /** The file of a region that lies highest. */
  top?: Place
}

/** How fast labels come and go, in shares of a second. */
const FADE = 7

/**
 * Writes on the map, on a canvas of its own above it. What matters more is
 * written first, and what would cover it is left out.
 */
export class Labels {
  readonly canvas = document.createElement('canvas')
  private readonly context = this.canvas.getContext('2d')!
  private regions: Entry[] = []
  private places: Entry[] = []
  private names = new Map<Place, Entry[]>()
  /** Files that there is advice on, by their path. */
  private flags: ReadonlyMap<string, Flag> = new Map()
  private ratio = 1
  private taken: number[] = []

  constructor() {
    this.canvas.className = 'pointer-events-none absolute inset-0 size-full'
    this.canvas.setAttribute('aria-hidden', 'true')
  }

  resize(width: number, height: number, ratio: number) {
    this.ratio = ratio
    this.canvas.width = Math.round(width * ratio)
    this.canvas.height = Math.round(height * ratio)
  }

  build(model: MapModel) {
    const entry = (
      source: Entry['source'],
      kind: Label['kind'],
      text: string,
      tone: number,
      priority: number,
    ) => ({
      kind,
      text,
      more: '',
      tone,
      x: 0,
      y: 0,
      size: 12,
      look: 'plain' as const,
      shown: 0,
      source,
      priority,
      wanted: false,
      wide: 0,
      measured: '',
    })
    this.regions = model.regions
      .map((region) => ({
        ...entry(region, 'region', region.name, region.tone, 1000 + region.places.length),
        top: region.places.reduce<Place | undefined>(
          (top, place) => (top && top.y - top.r <= place.y - place.r ? top : place),
          undefined,
        ),
      }))
      .sort((a, b) => b.priority - a.priority)
    this.places = model.places
      .map((place) => entry(place, 'place', titleOf(place), place.area.tone, place.weight))
      .sort((a, b) => b.priority - a.priority)
    this.names = new Map(
      model.places.map((place) => [
        place,
        place.names
          .map((name) =>
            entry(name, 'name', shortName(name.name), place.area.tone, name.r + (name.public ? 2 : 0)),
          )
          .sort((a, b) => b.priority - a.priority),
      ]),
    )
  }

  setFlags(flags: ReadonlyMap<string, Flag>) {
    this.flags = flags
  }

  /** Texts have to be measured again, as when the fonts have changed. */
  remeasure() {
    for (const list of [this.regions, this.places, ...this.names.values()]) {
      for (const entry of list) entry.measured = ''
    }
  }

  /** Whether labels are still coming or going. */
  draw(camera: Camera, skin: Skin, focus: Focus | null, seconds: number): boolean {
    const { context, ratio } = this
    context.setTransform(ratio, 0, 0, ratio, 0, 0)
    context.clearRect(0, 0, camera.width, camera.height)
    context.textAlign = 'center'
    context.textBaseline = 'middle'
    this.taken = []

    const chosen = focus?.thing
    const near: Entry[] = []
    const all: Entry[] = []
    // What is looked at is written before anything else.
    const placeFirst = (entry: Entry) => {
      const place = entry.source as Place
      return chosen?.kind === 'place' && chosen.place === place ? 2 : focus?.places.has(place) ? 1 : 0
    }
    const places = focus
      ? [...this.places].sort((a, b) => placeFirst(b) - placeFirst(a) || b.priority - a.priority)
      : this.places

    for (const entry of this.regions) {
      this.region(entry, camera, skin, focus)
      all.push(entry)
    }
    for (const entry of places) {
      const place = entry.source as Place
      const at = camera.screen(place.x, place.y, skin.height?.(place) ?? 0)
      const radius = place.r * at.scale
      const visible = at.x > -160 && at.x < camera.width + 160 && at.y > -60 && at.y < camera.height + 60
      const rank = placeFirst(entry)
      entry.look = rank === 2 && focus?.firm ? 'marked' : rank > 0 ? 'lit' : focus?.firm ? 'hushed' : 'plain'
      const open = radius > (skin.height ? skin.opens : 34)
      entry.size = rank === 2 ? 14 : open ? 13.5 : Math.min(13, 10.5 + radius / 9)
      entry.more = (radius > 62 || rank === 2) && !place.outside ? place.key : ''
      entry.x = at.x
      if (skin.height && !open) entry.y = at.y - entry.size * 0.5 - 7
      else entry.y = open ? at.y - radius - (entry.more ? 23 : 13) : at.y + radius + entry.size * 0.5 + 4
      // From afar only the most important files of a region have room.
      const room = (place.area.r * at.scale) / 26
      const wanted = rank > 0 || (place.standing < room && radius > 5 && !(focus?.firm && radius < 9))
      entry.wanted = visible && wanted && this.fits(entry, 5)
      all.push(entry)
      if (visible && radius > skin.opens) near.push(...(this.names.get(place) ?? []))
      else for (const name of this.names.get(place) ?? []) if (name.shown > 0) near.push(name)
    }
    for (const entry of near) {
      const name = entry.source as Name
      const at = camera.screen(name.x, name.y, skin.height?.(name.place) ?? 0)
      const radius = name.r * at.scale
      const isChosen = chosen?.kind === 'name' && chosen.name === name
      const lit = focus?.names.has(name) ?? false
      const quiet = focus?.names.size || (focus?.firm && !focus.places.has(name.place))
      entry.look = isChosen && focus?.firm ? 'marked' : lit ? 'lit' : quiet ? 'hushed' : 'plain'
      entry.size = Math.min(12.5, 9.5 + radius / 12)
      entry.x = at.x
      // A class is named at its top, with its methods below.
      entry.y = name.r > 11 ? at.y - radius + 9 : at.y + radius + entry.size * 0.5 + 1.5
      entry.wanted = (radius > 7 || isChosen) && name.place.r * at.scale > skin.opens && this.fits(entry, 2)
      all.push(entry)
    }

    let moving = false
    for (const entry of all) {
      const goal = entry.wanted ? 1 : 0
      if (entry.shown !== goal) {
        const step = Math.min(1, seconds * FADE)
        entry.shown = Math.abs(goal - entry.shown) < 0.03 ? goal : entry.shown + (goal - entry.shown) * step
        moving ||= entry.shown !== goal
      }
    }
    // The most important ones last, so that they lie on top.
    for (let index = all.length - 1; index >= 0; index -= 1) {
      const entry = all[index]!
      if (entry.shown <= 0) continue
      context.globalAlpha = entry.shown
      skin.label(entry, context)
    }
    context.globalAlpha = 1
    this.flag(camera, skin, focus)
    return moving
  }

  /** Marks files at a corner where nothing is written. */
  private flag(camera: Camera, skin: Skin, focus: Focus | null) {
    if (!this.flags.size) return
    for (const { source } of this.places) {
      const place = source as Place
      const flag = this.flags.get(place.key)
      if (!flag) continue
      const at = camera.screen(place.x, place.y, skin.height?.(place) ?? 0)
      const radius = place.r * at.scale
      const size = Math.min(9.5, 5.5 + radius / 8)
      const away = Math.max(size, radius * 0.76)
      const corners = [
        [away, -away],
        [-away, -away],
        [away, away],
        [-away, away],
      ].map(([x, y]) => [at.x + x!, at.y + y!] as const)
      const [x, y] = corners.find(([x, y]) => !this.isWritten(x, y, size)) ?? corners[0]!
      this.context.globalAlpha = focus?.firm && !focus.places.has(place) ? 0.35 : 1
      skin.flag(flag, x, y, size, this.context)
    }
    this.context.globalAlpha = 1
  }

  private region(entry: Entry, camera: Camera, skin: Skin, focus: Focus | null) {
    const region = entry.source as Region
    const at = camera.screen(region.x, region.y)
    const radius = region.r * at.scale
    entry.x = at.x
    entry.y = at.y
    entry.size = Math.min(27, Math.max(13, 7 + radius * 0.105))
    // From afar, the name lies across the region. Closer, there is room for it
    // above the files, and it would only cover them.
    const from = region.places.length > 4 ? 150 : 40
    const rise = Math.min(1, Math.max(0, (radius - from) / 50))
    if (entry.top && rise > 0) {
      const { top } = entry
      const above = camera.screen(top.x, top.y - (skin.height ? 0 : top.r), skin.height?.(top) ?? 0)
      const smooth = rise * rise * (3 - 2 * rise)
      entry.x += (above.x - at.x) * smooth
      // The file may have its own name there.
      const isNamedAbove = skin.height !== undefined || top.r * above.scale > 34
      entry.y += (above.y - (isNamedAbove ? 26 : 8) - entry.size * 0.7 - at.y) * smooth
    }
    const isChosen = focus?.thing.kind === 'region' && focus.thing.region === region
    entry.look = isChosen ? (focus?.firm ? 'marked' : 'lit') : focus?.firm ? 'hushed' : 'plain'
    // From close up, the files speak for themselves.
    const farthest = focus?.firm ? 190 : 340
    const spot = focus?.firm && focus.thing.kind === 'place' ? focus.thing.place : null
    const hidden = spot
      ? Math.hypot(spot.x - region.x, spot.y - region.y) * at.scale < spot.r * at.scale + entry.size * 2.4
      : false
    entry.wanted = radius > 16 && radius < farthest && !hidden && this.fits(entry, 6, skin.titles)
  }

  private isWritten(x: number, y: number, size: number) {
    const { taken } = this
    for (let at = 0; at < taken.length; at += 4) {
      const [left, top, right, bottom] = [taken[at]!, taken[at + 1]!, taken[at + 2]!, taken[at + 3]!]
      if (x + size > left && x - size < right && y + size > top && y - size < bottom) return true
    }
    return false
  }

  /** Whether there is room, and takes it. */
  private fits(entry: Entry, gap: number, stretch = 1): boolean {
    if (entry.measured !== entry.text) {
      // Measured once at a round size; widths grow with it.
      this.context.font = `600 100px ${getComputedStyle(this.canvas).fontFamily}`
      entry.wide = this.context.measureText(entry.text).width / 100
      entry.measured = entry.text
    }
    const wide = entry.wide * entry.size * stretch + gap * 2
    const high = entry.size * 1.15 + (entry.more ? 12 : 0) + gap
    const [left, top] = [entry.x - wide / 2, entry.y - high / 2]
    const { taken } = this
    for (let at = 0; at < taken.length; at += 4) {
      if (
        left < taken[at + 2]! &&
        left + wide > taken[at]! &&
        top < taken[at + 3]! &&
        top + high > taken[at + 1]!
      )
        return false
    }
    taken.push(left, top, left + wide, top + high)
    return true
  }
}
