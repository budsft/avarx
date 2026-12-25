import { For } from 'solid-js'
import type { StepState } from '~/api/types'
import { cn } from '~/lib/cn'

const looks: Record<StepState, string> = {
  done: 'bg-good',
  doing: 'bg-mark motion-safe:animate-pulse',
  blocked: 'bg-danger',
  todo: 'bg-wash-strong',
}

/** From here on, single pieces would be too small to see. */
const MOST = 60

/** How far a plan is, as a row of pieces with one for each step. */
export function Track(props: { parts: { state: StepState; count: number }[]; class?: string }) {
  const pieces = () => {
    const all = props.parts.reduce((sum, { count }) => sum + count, 0)
    return props.parts.flatMap(({ state, count }) =>
      all > MOST
        ? count > 0
          ? [{ state, share: count }]
          : []
        : Array.from({ length: count }, () => ({ state, share: 1 })),
    )
  }
  return (
    <div class={cn('track flex h-1.5 gap-[3px]', props.class)} aria-hidden="true">
      <For each={pieces()} keyed={false}>
        {(piece) => (
          <span
            class={['min-w-0 rounded-xs transition-colors duration-500', looks[piece().state]]}
            style={{ 'flex-grow': piece().share, 'flex-basis': 0 }}
          />
        )}
      </For>
    </div>
  )
}
