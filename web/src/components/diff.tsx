import { createMemo, For, Show } from 'solid-js'
import { cn } from '~/lib/cn'
import { diffLines, shortened } from '~/lib/diff'
import { plural } from '~/lib/words'

const looks = {
  same: 'text-muted',
  old: 'bg-danger/12 decoration-danger/50',
  new: 'bg-good/14 no-underline',
}

/** What changes from one text to another. */
export function Diff(props: { before: string; after: string; class?: string }) {
  const parts = createMemo(() => shortened(diffLines(props.before, props.after)))
  return (
    <div class={cn('code overflow-x-auto rounded-md border bg-surface py-2 leading-relaxed', props.class)}>
      <For each={parts()}>
        {(part) =>
          part.kind === 'gap' ? (
            <p class="my-1 border-y border-dashed px-4 py-1 text-faint">
              {plural(part.count, 'line')} without a change
            </p>
          ) : (
            <p class={['flex gap-3 whitespace-pre-wrap break-words px-4', looks[part.kind]]}>
              <span class="w-[1ch] shrink-0 select-none text-faint" aria-hidden="true">
                {{ same: '', old: '−', new: '+' }[part.kind]}
              </span>
              <span class="min-w-0">
                <Show when={part.kind !== 'same'}>
                  <span class="sr-only">{part.kind === 'old' ? 'Taken out: ' : 'Put in: '}</span>
                </Show>
                {part.text || ' '}
              </span>
            </p>
          )
        }
      </For>
    </div>
  )
}
