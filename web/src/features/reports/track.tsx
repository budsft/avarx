import { For } from 'solid-js'

/** From here on, single pieces would be too small to see. */
const MOST = 60

/** How far a run is, as a row of pieces with one for each project. */
export function Track(props: { done: number; all: number }) {
  const pieces = () => {
    const parts = [
      { isDone: true, count: props.done },
      { isDone: false, count: props.all - props.done },
    ]
    return parts.flatMap(({ isDone, count }) =>
      props.all > MOST
        ? count > 0
          ? [{ isDone, share: count }]
          : []
        : Array.from({ length: count }, () => ({ isDone, share: 1 })),
    )
  }
  return (
    <div class="track flex h-1.5 gap-[3px]" aria-hidden="true">
      <For each={pieces()} keyed={false}>
        {(piece) => (
          <span
            class={[
              'min-w-0 rounded-xs transition-colors duration-500',
              piece().isDone ? 'bg-good' : 'bg-wash-strong',
            ]}
            style={{ 'flex-grow': piece().share, 'flex-basis': 0 }}
          />
        )}
      </For>
    </div>
  )
}
