import { createEffect } from 'solid-js'

/** What the tab of the browser says, from the closest thing to the farthest. */
export function useTitle(parts: () => (string | undefined)[]) {
  createEffect(
    () => [...parts(), 'Avarx'].filter(Boolean).join(' – '),
    (title) => {
      document.title = title
    },
  )
}
