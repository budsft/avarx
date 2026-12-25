import type { ComponentProps, JSX } from '@solidjs/web'
import * as Primitive from '@ui-sdk/solid/dialog'
import { omit, Show } from 'solid-js'
import { cn } from '~/lib/cn'
import { Button } from './button'

export const Dialog = Primitive.Dialog

type ContentProps = Omit<ComponentProps<typeof Primitive.DialogContent>, 'class' | 'children'> & {
  class?: string
  children?: JSX.Element
  /** A centred window, or one near the top that grows downwards. */
  variant?: 'window' | 'top'
  title: string
  description?: string
  /** Names the dialog for screen readers only, when the content shows its own title. */
  hideTitle?: boolean
}

const moving = 'transition duration-200 ease-out'

const shapes = {
  window: `left-1/2 top-1/2 max-h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 data-starting-style:scale-[0.97] data-starting-style:opacity-0 data-ending-style:scale-[0.98] data-ending-style:opacity-0 ${moving}`,
  top: `left-1/2 top-[min(12vh,7rem)] max-h-[min(38rem,calc(100dvh-8rem))] w-[calc(100vw-2rem)] max-w-2xl -translate-x-1/2 data-starting-style:-translate-y-2 data-starting-style:opacity-0 data-ending-style:opacity-0 ${moving}`,
}

export function DialogContent(props: ContentProps) {
  const rest = omit(props, 'class', 'children', 'variant', 'title', 'description', 'hideTitle')
  return (
    <>
      <Primitive.DialogBackdrop class="fixed inset-0 z-50 bg-black/40 transition-opacity duration-200 data-starting-style:opacity-0 data-ending-style:opacity-0 dark:bg-black/60" />
      <Primitive.DialogContent
        {...rest}
        class={cn(
          'panel fixed! z-50 overflow-y-auto overscroll-contain text-foreground shadow-float outline-none',
          shapes[props.variant ?? 'window'],
          props.class,
        )}
      >
        <Show
          when={!props.hideTitle}
          fallback={<Primitive.DialogTitle class="sr-only">{props.title}</Primitive.DialogTitle>}
        >
          <header class="flex items-start justify-between gap-6 px-6 pt-5">
            <div>
              <Primitive.DialogTitle class="display text-xl">{props.title}</Primitive.DialogTitle>
              <Show when={props.description}>
                <Primitive.DialogDescription class="mt-1.5 max-w-prose text-sm text-muted">
                  {props.description}
                </Primitive.DialogDescription>
              </Show>
            </div>
            <CloseButton class="-mr-2 -mt-1" />
          </header>
        </Show>
        {props.children}
      </Primitive.DialogContent>
    </>
  )
}

export function CloseButton(props: { class?: string }) {
  return (
    <Primitive.DialogClose
      aria-label="Close"
      class={props.class}
      render={(part) => (
        <Button {...part} variant="ghost" size="icon">
          <i class="icon-[lucide--x] size-4.5" aria-hidden="true" />
        </Button>
      )}
    />
  )
}
