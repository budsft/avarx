import { useLocation } from '@tanstack/solid-router'
import { onSettled } from 'solid-js'

/**
 * Whether the address ends with this name, such as `#advice-3`. Whoever
 * follows such a link wants to see that one, wherever it is on the page.
 */
export function createWanted(name: () => string, item: () => HTMLElement) {
  const location = useLocation()
  const isWanted = () => location().hash === name()
  onSettled(() => {
    if (isWanted()) item().scrollIntoView({ block: 'center' })
  })
  return isWanted
}
