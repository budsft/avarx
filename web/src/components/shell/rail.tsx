import { Link } from '@tanstack/solid-router'
import { For } from 'solid-js'
import { Logo } from '~/components/logo'

const places = [
  { to: '/', label: 'Projects', icon: 'icon-[lucide--map]' },
  { to: '/settings', label: 'Settings', icon: 'icon-[lucide--settings-2]' },
] as const

/** The way to every part of the app: at the left, and at the bottom on phones. */
export function Rail() {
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
                class="group flex flex-col items-center gap-1 rounded-md px-1 py-2 text-[0.6875rem] font-medium leading-tight text-muted transition-colors hover:bg-wash hover:text-foreground data-[status=active]:text-foreground md:data-[status=active]:bg-wash-strong"
              >
                <i class={[place.icon, 'size-5']} aria-hidden="true" />
                {place.label}
              </Link>
            </li>
          )}
        </For>
      </ul>
    </nav>
  )
}
