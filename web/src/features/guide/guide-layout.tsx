import { useQuery } from '@tanstack/solid-query'
import { Link, Outlet } from '@tanstack/solid-router'
import { Loading, Show } from 'solid-js'
import { waitingQuery } from '~/api/queries'
import { Count } from '~/components/shell/count'
import { Page } from '~/components/shell/page'
import { tab, Tabs } from '~/components/shell/tabs'

/** Everything that tells an AI what to do, whatever it works on. */
export function GuideLayout() {
  return (
    <Page class="max-w-[72rem]">
      <h1 class="display text-[1.75rem]">Rules and skills</h1>
      <div class="mb-9 mt-4 border-b">
        <Tabs label="Rules and skills">
          <Link to="/rules" class={tab}>
            Rules
          </Link>
          <Link to="/skills" class={tab}>
            Skills
          </Link>
          <Link to="/suggestions" class={tab}>
            Suggestions
            <Loading>
              <Waiting />
            </Loading>
          </Link>
        </Tabs>
      </div>
      <Loading>
        <Outlet />
      </Loading>
    </Page>
  )
}

function Waiting() {
  const query = useQuery(() => waitingQuery())
  return (
    <Show when={query.data.suggestions > 0}>
      <Count of={query.data.suggestions} />
    </Show>
  )
}
