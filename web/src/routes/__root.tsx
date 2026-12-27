import { createRootRoute, Outlet, useLocation } from '@tanstack/solid-router'
import { bindPersistentLayer } from '@ui-sdk/core'
import { createEffect, Loading, Match, onSettled, Switch } from 'solid-js'
import { Toaster } from 'solid-sonner'
import { followEvents } from '~/api/live'
import { queryClient } from '~/api/queries'
import { Rail } from '~/components/shell/rail'
import { Welcome } from '~/features/account/welcome'
import { keepTime } from '~/lib/clock'
import { bootstrap, look } from '~/lib/session'

export const Route = createRootRoute({ component: Root })

function Root() {
  createEffect(
    () => [look().theme, look().mode] as const,
    ([theme, mode]) => {
      document.documentElement.dataset.theme = theme
      document.documentElement.dataset.mode = mode
    },
  )
  const state = () => bootstrap()?.account.state
  const location = useLocation()
  // Messages stay above an open dialog, and pressing one does not close it.
  let messages!: HTMLDivElement
  onSettled(() => {
    messages.showPopover()
    return bindPersistentLayer(messages)
  })
  return (
    <>
      <Switch>
        {/* The only page that is the same for everybody, signed in or not. */}
        <Match when={location().pathname === '/join'}>
          <Loading>
            <Outlet />
          </Loading>
        </Match>
        <Match when={state() === 'signed-in'}>
          <SignedIn />
        </Match>
        <Match when={state() === 'setup' || state() === 'signed-out'}>
          <Welcome firstRun={state() === 'setup'} />
        </Match>
      </Switch>
      <div
        ref={(element) => (messages = element)}
        popover="manual"
        class="pointer-events-none fixed inset-0 m-0 size-auto max-h-none max-w-none overflow-visible border-0 bg-transparent p-0 *:pointer-events-auto"
      >
        <Toaster
          position="bottom-center"
          offset={{ bottom: '1.5rem' }}
          mobileOffset={{ bottom: '5rem' }}
          toastOptions={{
            unstyled: true,
            classNames: {
              toast:
                'flex w-(--width) max-w-[calc(100vw-2rem)] items-center gap-4 rounded-md bg-foreground px-4 py-3 text-sm text-background shadow-float',
              title: 'font-medium',
              actionButton:
                'ml-auto shrink-0 underline decoration-background/40 underline-offset-4 hover:decoration-background',
              icon: 'hidden',
            },
          }}
        />
      </div>
    </>
  )
}

function SignedIn() {
  onSettled(() => {
    const stopEvents = followEvents(bootstrap()?.events ?? 0)
    const stopTime = keepTime()
    return () => {
      stopEvents()
      stopTime()
      queryClient.clear()
    }
  })
  return (
    <div class="flex min-h-dvh [--head:3.25rem] [--rail:5.25rem] max-md:[--head:5.5rem]">
      <a
        href="#content"
        class="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-md focus:bg-primary focus:px-4 focus:py-2.5 focus:text-on-primary"
      >
        Skip to content
      </a>
      <Rail />
      <main id="content" tabindex="-1" class="min-w-0 flex-1 outline-none max-md:pb-16">
        <Loading>
          <Outlet />
        </Loading>
      </main>
    </div>
  )
}
