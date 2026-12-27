import { Link, Outlet } from '@tanstack/solid-router'
import { For, Loading } from 'solid-js'
import { Page } from '~/components/shell/page'
import { tab, Tabs } from '~/components/shell/tabs'
import { useTitle } from '~/lib/title'

const pages = [
  { to: '/settings/look', label: 'Look' },
  { to: '/settings/connect', label: 'Connected AIs' },
  { to: '/settings/people', label: 'People' },
  { to: '/settings/account', label: 'Account' },
] as const

export function SettingsLayout() {
  useTitle(() => ['Settings'])
  return (
    <Page class="max-w-[72rem]">
      <h1 class="display text-[1.75rem]">Settings</h1>
      <div class="mb-9 mt-4 border-b">
        <Tabs label="Settings">
          <For each={pages}>
            {(page) => (
              <Link to={page.to} class={tab}>
                {page.label}
              </Link>
            )}
          </For>
        </Tabs>
      </div>
      <Loading>
        <Outlet />
      </Loading>
    </Page>
  )
}
