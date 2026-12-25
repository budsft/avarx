import type { JSX } from '@solidjs/web'
import { Errored, Loading, Show } from 'solid-js'
import { errorMessage } from '~/api/client'
import { Button } from '~/components/ui/button'
import { cn } from '~/lib/cn'

/** The shared measure of every page that is not a map. */
export function Page(props: { class?: string; children?: JSX.Element }) {
  return (
    <div class={cn('mx-auto w-full max-w-[84rem] px-5 pb-20 pt-8 sm:px-8 lg:px-12', props.class)}>
      {props.children}
    </div>
  )
}

/** The name of a page, what it is for, and what can be done on it. */
export function PageHead(props: { title: string; lead?: string; children?: JSX.Element }) {
  return (
    <header class="mb-8 flex flex-wrap items-end justify-between gap-x-10 gap-y-4">
      <div class="min-w-0">
        <h1 class="display text-[1.75rem]">{props.title}</h1>
        <Show when={props.lead}>
          <p class="mt-2 max-w-2xl text-muted">{props.lead}</p>
        </Show>
      </div>
      <div class="flex flex-wrap gap-2.5">{props.children}</div>
    </header>
  )
}

function Problem(props: { title: string; message: string; onRetry?: () => void }) {
  return (
    <div role="alert" class="panel px-6 py-6">
      <h2 class="display text-lg">{props.title}</h2>
      <p class="mt-2 max-w-prose text-muted">{props.message}</p>
      <Show when={props.onRetry}>
        <Button variant="outline" class="mt-5" onClick={() => props.onRetry?.()}>
          Try again
        </Button>
      </Show>
    </div>
  )
}

/** Nothing here yet, and how that changes. */
export function Empty(props: { title: string; message?: string; class?: string; children?: JSX.Element }) {
  return (
    <div class={cn('rounded-lg border border-dashed border-line-strong px-6 py-10', props.class)}>
      <h2 class="display text-lg">{props.title}</h2>
      <Show when={props.message}>
        <p class="mt-2 max-w-xl text-muted">{props.message}</p>
      </Show>
      <Show when={props.children}>
        <div class="mt-5 flex flex-wrap gap-3">{props.children}</div>
      </Show>
    </div>
  )
}

/** Shows a placeholder while data loads and a retry when it cannot. */
export function Async(props: { fallback?: JSX.Element; problem: string; children: JSX.Element }) {
  return (
    <Errored
      fallback={(error, reset) => (
        <Problem title={props.problem} message={errorMessage(error())} onRetry={reset} />
      )}
    >
      <Loading fallback={props.fallback}>{props.children}</Loading>
    </Errored>
  )
}

export function Skeleton(props: { class?: string }) {
  return <div class={cn('animate-pulse rounded-md bg-wash-strong', props.class)} aria-hidden="true" />
}
