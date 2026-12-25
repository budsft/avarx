import type { JSX } from '@solidjs/web'

/** A link in a row of tabs. The open one is marked by the router. */
export const tab =
  'relative flex h-10 items-center gap-2 whitespace-nowrap text-sm font-medium text-muted transition-colors hover:text-foreground data-[status=active]:text-foreground after:absolute after:inset-x-0 after:bottom-0 after:h-0.5 after:bg-mark after:opacity-0 data-[status=active]:after:opacity-100'

export function Tabs(props: { label: string; children: JSX.Element }) {
  return (
    <nav aria-label={props.label} class="flex gap-6 overflow-x-auto [scrollbar-width:none]">
      {props.children}
    </nav>
  )
}
