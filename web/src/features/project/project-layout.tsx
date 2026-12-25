import { useQuery } from '@tanstack/solid-query'
import { Link, Outlet, useParams } from '@tanstack/solid-router'
import { Loading } from 'solid-js'
import { projectQuery } from '~/api/queries'
import { Async } from '~/components/shell/page'
import { tab, Tabs } from '~/components/shell/tabs'

/** One project: its name, and the ways to its parts. */
export function ProjectLayout() {
  const params = useParams({ from: '/$project' })
  return (
    <Async problem="This project could not be opened">
      <Head slug={params().project} />
      <Loading>
        <Outlet />
      </Loading>
    </Async>
  )
}

function Head(props: { slug: string }) {
  const query = useQuery(() => projectQuery(props.slug))
  return (
    <header class="flex h-(--head) items-end gap-x-8 border-b bg-surface px-5 sm:px-6">
      <h1 class="display truncate py-2.5 text-lg">{query.data.name}</h1>
      <Tabs label={query.data.name}>
        <Link to="/$project" params={{ project: props.slug }} activeOptions={{ exact: true }} class={tab}>
          Map
        </Link>
      </Tabs>
    </header>
  )
}
