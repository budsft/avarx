import type { JSX } from '@solidjs/web'
import { createUniqueId, Show } from 'solid-js'

/** A topic: its name on the left, its settings on the right. */
export function Group(props: {
  /** For links that lead right here. */
  id?: string
  title: string
  description?: string
  children: JSX.Element
}) {
  const title = createUniqueId()
  return (
    <section
      id={props.id}
      aria-labelledby={title}
      class="grid scroll-mt-8 gap-x-14 gap-y-5 border-t py-9 first-of-type:border-t-0 first-of-type:pt-0 lg:grid-cols-[15rem_1fr]"
    >
      <header>
        <h2 id={title} class="font-medium">
          {props.title}
        </h2>
        <Show when={props.description}>
          <p class="mt-1.5 text-sm text-muted">{props.description}</p>
        </Show>
      </header>
      <div class="min-w-0">{props.children}</div>
    </section>
  )
}
