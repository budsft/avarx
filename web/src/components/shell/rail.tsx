import { useQuery } from '@tanstack/solid-query'
import { Link, useLocation } from '@tanstack/solid-router'
import { For, Loading, Show } from 'solid-js'
import { waitingQuery } from '~/api/queries'
import type { Waiting } from '~/api/types'
import { Logo } from '~/components/logo'
import { Count } from './count'

type Place = {
  to: '/' | '/vardrobe' | '/reports' | '/rules' | '/settings'
  label: string
  icon: string
  /** Other addresses that belong to it. */
  also?: string[]
  waiting?: (waiting: Waiting) => number
}

const places: Place[] = [
  { to: '/', label: 'Projects', icon: 'icon-[lucide--map]' },
  { to: '/vardrobe', label: 'Vardrobe', icon: 'icon-[lucide--shirt]' },
  {
    to: '/reports',
    label: 'Reports',
    icon: 'icon-[lucide--clipboard-check]',
    also: ['/routines'],
    waiting: ({ attention }) => attention.length,
  },
  {
    to: '/rules',
    label: 'Rules',
    icon: 'icon-[lucide--scroll-text]',
    also: ['/skills', '/suggestions'],
    waiting: ({ suggestions }) => suggestions,
  },
  { to: '/settings', label: 'Settings', icon: 'icon-[lucide--settings-2]' },
]

/** The way to every part of the app: at the left, and at the bottom on phones. */
export function Rail() {
  const location = useLocation()
  const isBeside = (place: Place) => place.also?.some((path) => location().pathname.startsWith(path))
  return (
    <nav
      aria-label="Main"
      class="rail z-40 flex border-line bg-surface max-md:fixed max-md:inset-x-0 max-md:bottom-0 max-md:border-t max-md:pb-[env(safe-area-inset-bottom)] md:sticky md:top-0 md:h-dvh md:w-(--rail) md:flex-col md:border-r"
    >
      <Link to="/" aria-label="Avarx" class="flex justify-center py-4 max-md:hidden">
        <Logo class="size-8" />
      </Link>
      <ul class="flex flex-1 max-md:justify-around md:flex-col md:gap-1 md:px-2 md:pt-2">
        <For each={places}>
          {(place) => (
            <li class="max-md:flex-1 md:last:mt-auto md:last:pb-3">
              <Link
                to={place.to}
                activeOptions={{ exact: place.to === '/' }}
                data-beside={isBeside(place) ? '' : undefined}
                class="relative flex flex-col items-center gap-1 rounded-md px-1 py-2 text-[0.6875rem] font-medium leading-tight text-muted transition-colors hover:bg-wash hover:text-foreground data-beside:text-foreground data-[status=active]:text-foreground md:data-beside:bg-wash-strong md:data-[status=active]:bg-wash-strong"
              >
                <i class={[place.icon, 'size-5']} aria-hidden="true" />
                {place.label}
                <Show when={place.waiting}>
                  {(count) => (
                    <Loading>
                      <Mark count={count()} />
                    </Loading>
                  )}
                </Show>
              </Link>
            </li>
          )}
        </For>
      </ul>
    </nav>
  )
}

/** How many things behind a link need a person. */
function Mark(props: { count: (waiting: Waiting) => number }) {
  const query = useQuery(() => waitingQuery())
  return (
    <Show when={props.count(query.data)}>
      {(count) => <Count of={count()} class="absolute left-[calc(50%+0.25rem)] top-1 ring-2 ring-surface" />}
    </Show>
  )
}
