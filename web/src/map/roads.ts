import type { Link, MapModel, Place } from './model'

/**
 * As few links as are needed to join everything that is linked at all, and the
 * strongest and shortest ones for it. Every road is a link that is really
 * there, but without the thicket of all of them.
 */
export function roads(model: MapModel): Link[] {
  const root = new Map<Place, Place>()
  const find = (place: Place): Place => {
    let at = place
    while (root.has(at)) at = root.get(at)!
    return at
  }
  const worth = ({ from, to, details, told }: Link) =>
    (Math.log1p(details.length) + (told ? 1.5 : 0) + (from.area === to.area ? 2.5 : 0)) /
    (1 + Math.hypot(from.x - to.x, from.y - to.y) / 90)
  const chosen: Link[] = []
  for (const link of [...model.links].sort((a, b) => worth(b) - worth(a))) {
    const [a, b] = [find(link.from), find(link.to)]
    if (a === b) continue
    root.set(a, b)
    chosen.push(link)
  }
  return chosen
}
