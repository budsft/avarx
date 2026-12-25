import { createSignal, onCleanup } from 'solid-js'

/** Whether a media query matches, for what styles alone cannot decide. */
export function createMediaQuery(query: string) {
  const list = matchMedia(query)
  const [matches, setMatches] = createSignal(list.matches)
  const update = () => setMatches(list.matches)
  list.addEventListener('change', update)
  onCleanup(() => list.removeEventListener('change', update))
  return matches
}
