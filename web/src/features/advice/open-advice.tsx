import { useQuery } from '@tanstack/solid-query'
import { Show } from 'solid-js'
import { adviceQuery } from '~/api/queries'
import { isToDo } from './weights'

/** How much advice is open. Quiet, because none of it is in a hurry. */
export function OpenAdvice(props: { project: string }) {
  const query = useQuery(() => adviceQuery(props.project))
  const count = () => query.data.filter(isToDo).length
  return (
    <Show when={count()}>
      <span class="figures font-normal text-faint">
        {count()}
        <span class="sr-only"> open</span>
      </span>
    </Show>
  )
}
