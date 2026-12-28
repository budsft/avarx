import { useQuery } from '@tanstack/solid-query'
import { Show } from 'solid-js'
import { varkeepQuery } from '~/api/queries'

/** How many tasks are not done. Quiet, because they can wait. */
export function OpenTasks(props: { project: string }) {
  const query = useQuery(() => varkeepQuery(props.project))
  const count = () => query.data.filter(({ state }) => state !== 'done').length
  return (
    <Show when={count()}>
      <span class="figures font-normal text-faint">
        {count()}
        <span class="sr-only"> open</span>
      </span>
    </Show>
  )
}
