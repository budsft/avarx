import type { MapLink, MapName, MapPlace, MapRegion, MapView } from '~/api/types'

/** A name inside of a file, with where it is on the whole map. */
export type Name = {
  id: number
  place: Place
  /** The class it belongs to. */
  parent: Name | null
  name: string
  kind: string
  line: number
  lines: number
  public: boolean
  summary: string
  x: number
  y: number
  r: number
}

export type Place = MapPlace & {
  names: Name[]
  region: number
  area: Region
  /** Links to and from other places. */
  out: Link[]
  in: Link[]
  /** Decides which labels are shown where there is no room for all. */
  weight: number
  /** Its rank by weight in its region, from 0. */
  standing: number
}

export type Region = MapRegion & { places: Place[] }

/** Everything that joins two places, in one direction. */
export type Link = {
  from: Place
  to: Place
  details: Detail[]
  /** Whether an AI has seen it, and not the scanner. */
  told: boolean
}

export type Detail = { from: Name | null; to: Name | null; kind: string; why: string }

/** Two regions, and how much there is between them. */
export type Bond = { a: Region; b: Region; count: number }

export type Bounds = { left: number; top: number; right: number; bottom: number }

/** Something on the map that can be looked at. */
export type Thing =
  | { kind: 'region'; region: Region }
  | { kind: 'place'; place: Place }
  | { kind: 'name'; name: Name }

export class MapModel {
  readonly regions: Region[]
  readonly places: Place[]
  readonly names: Name[]
  readonly links: Link[]
  readonly bonds: Bond[]
  readonly bounds: Bounds
  private readonly byKey = new Map<string, Thing>()

  constructor(view: MapView) {
    const regions = new Map<number, Region>()
    for (const region of view.regions) regions.set(region.id, { ...region, places: [] })
    this.regions = [...regions.values()]

    const places = new Map<number, Place>()
    for (const row of view.places) {
      const area = regions.get(row.region)
      if (!area) continue
      const place: Place = { ...row, area, names: [], out: [], in: [], weight: 0, standing: 0 }
      area.places.push(place)
      places.set(row.id, place)
    }
    this.places = [...places.values()]

    this.names = readNames(view.names, places)
    this.links = readLinks(view.links, places, new Map(this.names.map((name) => [name.id, name])))
    this.bonds = readBonds(this.links)

    for (const place of this.places) {
      place.weight =
        2 * Math.log1p(place.in.length) +
        Math.log1p(place.out.length) +
        Math.sqrt(place.lines) / 12 +
        (place.entry ? 4 : 0) +
        (place.outside ? 2 : 0) -
        (place.test ? 3 : 0)
    }
    for (const region of this.regions) {
      const ranked = [...region.places].sort((a, b) => b.weight - a.weight)
      for (const [standing, place] of ranked.entries()) place.standing = standing
    }
    this.bounds = around(this.regions)

    for (const region of this.regions) this.byKey.set(`region:${region.key}`, { kind: 'region', region })
    for (const place of this.places) this.byKey.set(place.key, { kind: 'place', place })
    for (const name of this.names) {
      this.byKey.set(`${name.place.key}#${name.name}`, { kind: 'name', name })
    }
  }

  /** What an address such as `src/db.rs#Db::open` means here. */
  find(key: string): Thing | null {
    return this.byKey.get(key) ?? null
  }
}

/** The address of something, which stays the same from scan to scan. */
export function keyOf(thing: Thing): string {
  if (thing.kind === 'region') return `region:${thing.region.key}`
  if (thing.kind === 'place') return thing.place.key
  return `${thing.name.place.key}#${thing.name.name}`
}

/** What to call a place when talking about it. */
export const titleOf = (place: MapPlace) => place.title || place.name

/** `create` of `Tokens::create`, which is enough next to `Tokens`. */
export const shortName = (name: string) => name.split(/::|\./).at(-1) || name

function readNames(rows: MapName[], places: Map<number, Place>): Name[] {
  const names = new Map<number, Name>()
  const waiting = [] as MapName[]
  const add = (row: MapName, place: Place, parent: Name | null) => {
    const [id, , name, kind, line, lines, shared, summary, x, y, r] = row
    const entry: Name = {
      id,
      place,
      parent,
      name,
      kind,
      line,
      lines,
      public: shared,
      summary,
      x: place.x + x,
      y: place.y + y,
      r,
    }
    place.names.push(entry)
    names.set(id, entry)
  }
  for (const row of rows) {
    const place = places.get(row[1])
    if (place) add(row, place, null)
    else waiting.push(row)
  }
  for (const row of waiting) {
    const parent = names.get(row[1])
    if (parent) add(row, parent.place, parent)
  }
  for (const place of places.values()) place.names.sort((a, b) => a.line - b.line)
  return [...names.values()]
}

function readLinks(rows: MapLink[], places: Map<number, Place>, names: Map<number, Name>): Link[] {
  const links = new Map<string, Link>()
  for (const [from, to, kind, why, told] of rows) {
    const [fromName, toName] = [names.get(from) ?? null, names.get(to) ?? null]
    const a = fromName?.place ?? places.get(from)
    const b = toName?.place ?? places.get(to)
    if (!a || !b || a === b) continue
    const key = `${a.id}>${b.id}`
    let link = links.get(key)
    if (!link) {
      link = { from: a, to: b, details: [], told: false }
      links.set(key, link)
      a.out.push(link)
      b.in.push(link)
    }
    link.told ||= told
    link.details.push({ from: fromName, to: toName, kind, why })
  }
  return [...links.values()]
}

function readBonds(links: Link[]): Bond[] {
  const bonds = new Map<string, Bond>()
  for (const { from, to } of links) {
    if (from.area === to.area) continue
    const [a, b] = from.area.id < to.area.id ? [from.area, to.area] : [to.area, from.area]
    const key = `${a.id}-${b.id}`
    const bond = bonds.get(key)
    if (bond) bond.count += 1
    else bonds.set(key, { a, b, count: 1 })
  }
  return [...bonds.values()].sort((a, b) => b.count - a.count)
}

function around(regions: Region[]): Bounds {
  if (!regions.length) return { left: -200, top: -200, right: 200, bottom: 200 }
  return {
    left: Math.min(...regions.map(({ x, r }) => x - r)),
    top: Math.min(...regions.map(({ y, r }) => y - r)),
    right: Math.max(...regions.map(({ x, r }) => x + r)),
    bottom: Math.max(...regions.map(({ y, r }) => y + r)),
  }
}
