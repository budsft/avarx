import { useQuery } from '@tanstack/solid-query'
import { Link } from '@tanstack/solid-router'
import { For, Show } from 'solid-js'
import { openTasksQuery } from '~/api/queries'

/** More of them would push away what happened lately. */
const MOST = 8

/** The open tasks of all projects, because nobody remembers which one had them. */
export function ForLater() {
  const query = useQuery(() => openTasksQuery())
  return (
    <Show when={query.data.length > 0}>
      <section aria-labelledby="for-later">
        <h2 id="for-later" class="flex items-baseline gap-2 font-medium">
          In the Varkeep
          <span class="figures text-sm font-normal text-faint">{query.data.length}</span>
        </h2>
        <ul class="mt-4 grid gap-3.5 text-sm">
          <For each={query.data.slice(0, MOST)} keyed={({ project, number }) => `${project[0]}/${number}`}>
            {(task) => (
              <li class="flex gap-3">
                <span class="flex h-5 w-4 shrink-0 items-center justify-center" aria-hidden="true">
                  <span
                    class={[
                      'size-2 rounded-full',
                      task().state === 'doing'
                        ? 'bg-mark motion-safe:animate-pulse'
                        : 'border border-line-strong',
                    ]}
                  />
                </span>
                <p class="min-w-0">
                  <Link
                    to="/$project/varkeep"
                    params={{ project: task().project[0] }}
                    hash={`task-${task().number}`}
                    class="underline decoration-transparent underline-offset-2 hover:decoration-line-strong"
                  >
                    {task().title}
                  </Link>
                  <span class="block text-[0.8125rem] text-faint">
                    {task().project[1]}, task {task().number}
                    {task().state === 'doing' ? ', being worked on' : ''}
                  </span>
                </p>
              </li>
            )}
          </For>
        </ul>
        <Show when={query.data.length > MOST}>
          <p class="mt-3.5 pl-7 text-[0.8125rem] text-faint">
            And {query.data.length - MOST} more in your projects
          </p>
        </Show>
      </section>
    </Show>
  )
}
