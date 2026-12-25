import type { JSX } from '@solidjs/web'
import { useQuery } from '@tanstack/solid-query'
import { Link } from '@tanstack/solid-router'
import { For, Show } from 'solid-js'
import { waitingQuery } from '~/api/queries'
import { Phrase } from '~/components/prose'
import { plural } from '~/lib/words'

const link = 'font-medium outline-none after:absolute after:inset-0'

/** What stands still until a person says something. */
export function NeedsYou() {
  const query = useQuery(() => waitingQuery())
  const count = () => query.data.suggestions + query.data.blocked.length + query.data.attention.length
  return (
    <Show when={count() > 0}>
      <section aria-labelledby="needs-you" class="panel mb-10 overflow-hidden">
        <h2 id="needs-you" class="flex items-center gap-2.5 px-5 pb-3 pt-4 font-medium">
          <span class="size-2 rounded-full bg-mark" aria-hidden="true" />
          Needs you
        </h2>
        <ul class="divide-y border-t text-sm">
          <Show when={query.data.suggestions > 0}>
            <Line icon="icon-[lucide--message-square-diff]">
              <Link to="/suggestions" class={link}>
                {plural(query.data.suggestions, 'suggestion')} to decide on
              </Link>
              <span class="block text-muted">An AI would like to change what every AI is told.</span>
            </Line>
          </Show>
          <For each={query.data.attention} keyed={({ result }) => result.id}>
            {(entry) => (
              <Line icon="icon-[lucide--hand]">
                <Link to="/reports" class={link}>
                  {entry().result.summary}
                </Link>
                <span class="block text-muted">
                  {entry().routine[1]} <span class="text-faint">{entry().result.project[1]}</span>
                </span>
              </Line>
            )}
          </For>
          <For each={query.data.blocked} keyed={(step) => step.id}>
            {(step) => (
              <Line icon="icon-[lucide--octagon-pause]">
                <Link
                  to="/$project/plans/$plan"
                  params={{ project: step().project[0], plan: String(step().plan) }}
                  class={link}
                >
                  {step().text}
                </Link>
                <span class="block text-muted">
                  <Phrase text={step().note} /> <span class="text-faint">{step().project[1]}</span>
                </span>
              </Line>
            )}
          </For>
        </ul>
      </section>
    </Show>
  )
}

const Line = (props: { icon: string; children: JSX.Element }) => (
  <li class="relative flex gap-3.5 px-5 py-3 transition-colors focus-within:bg-wash hover:bg-wash">
    <i class={[props.icon, 'mt-0.5 size-4 shrink-0 text-faint']} aria-hidden="true" />
    <p class="min-w-0">{props.children}</p>
  </li>
)
