import { createSignal, onSettled, Show } from 'solid-js'
import type { PieceCard, Stage } from '~/api/types'
import { cn } from '~/lib/cn'

/** How far from the screen a preview already runs. */
const NEAR = '300px'

const grounds: Record<Stage, string> = { light: 'bg-(--stage-light)', dark: 'bg-(--stage-dark)' }

const address = (piece: PieceCard, what: 'preview' | 'picture', query: Record<string, string> = {}) =>
  `/api/vardrobe/${piece.number}/${what}?${new URLSearchParams({ ...query, v: String(piece.updatedAt) })}`

/** A piece on its ground, small enough to see all of it. Nothing in it can be touched. */
export function Thumbnail(props: { piece: PieceCard; class?: string }) {
  let box!: HTMLDivElement
  const [isNear, setIsNear] = createSignal(false)
  // Many pieces at once would keep the browser busy, so only those in sight run.
  onSettled(() => {
    const observer = new IntersectionObserver(([entry]) => setIsNear(entry?.isIntersecting ?? false), {
      rootMargin: NEAR,
    })
    observer.observe(box)
    return () => observer.disconnect()
  })
  return (
    <div
      ref={(element) => (box = element)}
      class={cn(
        'pointer-events-none overflow-hidden',
        grounds[props.piece.stage],
        // A bright ground would outshine everything on a dark page.
        props.piece.stage === 'light' && 'dark:brightness-90',
        props.class,
      )}
      aria-hidden="true"
      inert
    >
      <Show when={isNear()}>
        <Show when={props.piece.runs} fallback={<Picture piece={props.piece} class="p-4" />}>
          <iframe
            src={address(props.piece, 'preview', { fit: 'true' })}
            sandbox="allow-scripts"
            title=""
            tabindex="-1"
            class="size-full border-0"
          />
        </Show>
      </Show>
    </div>
  )
}

function Picture(props: { piece: PieceCard; class?: string }) {
  return (
    <Show when={props.piece.hasPicture}>
      <img
        src={address(props.piece, 'picture')}
        alt={props.piece.name}
        class={cn('size-full object-contain', props.class)}
      />
    </Show>
  )
}

/** A piece that can be used, as wide as the page or as narrow as a phone. */
export function LivePreview(props: { piece: PieceCard; stage: Stage; narrow: boolean; run: number }) {
  let frame: HTMLIFrameElement | undefined
  const [height, setHeight] = createSignal(0)
  onSettled(() => {
    const listen = (event: MessageEvent) => {
      if (!frame || event.source !== frame.contentWindow) return
      const { avarxHeight } = (event.data ?? {}) as { avarxHeight?: unknown }
      if (typeof avarxHeight === 'number') setHeight(avarxHeight)
    }
    window.addEventListener('message', listen)
    return () => window.removeEventListener('message', listen)
  })
  return (
    <div class={cn('flex justify-center transition-colors duration-300', grounds[props.stage])}>
      <Show
        when={props.piece.runs}
        fallback={<Picture piece={props.piece} class="max-h-[36rem] min-h-72 p-8" />}
      >
        <iframe
          ref={(element) => (frame = element)}
          // Another number of the run makes it begin again.
          src={address(props.piece, 'preview', { stage: props.stage, run: String(props.run) })}
          sandbox="allow-scripts"
          title={`${props.piece.name}, running`}
          class={[
            'w-full border-0 transition-[max-width] duration-300',
            props.narrow ? 'max-w-[23.5rem]' : 'max-w-full',
          ]}
          style={{ height: `${Math.min(680, Math.max(300, height()))}px` }}
        />
      </Show>
    </div>
  )
}
