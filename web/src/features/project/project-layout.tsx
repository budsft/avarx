import { useQuery } from '@tanstack/solid-query'
import { Link, Outlet, useParams } from '@tanstack/solid-router'
import { createSignal, Loading, Show } from 'solid-js'
import { projectQuery } from '~/api/queries'
import { Async } from '~/components/shell/page'
import { tab, Tabs } from '~/components/shell/tabs'
import { Button } from '~/components/ui/button'
import { OpenAdvice } from '~/features/advice/open-advice'
import { OpenTasks } from '~/features/varkeep/open-tasks'
import { mayEdit } from '~/lib/session'
import { ProjectDialog } from './project-dialog'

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
  const [editing, setEditing] = createSignal(false)
  return (
    <header class="relative flex h-(--head) items-end gap-x-8 border-b bg-surface px-5 max-md:flex-col max-md:items-start max-md:justify-between sm:px-6">
      <h1 class="display max-w-full truncate py-2.5 text-lg max-md:pr-10">{query.data.name}</h1>
      <Tabs label={query.data.name}>
        <Link to="/$project" params={{ project: props.slug }} activeOptions={{ exact: true }} class={tab}>
          Map
        </Link>
        <Link to="/$project/varchive" params={{ project: props.slug }} class={tab}>
          Varchive
        </Link>
        <Link to="/$project/advice" params={{ project: props.slug }} class={tab}>
          Advice
          <Loading>
            <OpenAdvice project={props.slug} />
          </Loading>
        </Link>
        <Link to="/$project/varkeep" params={{ project: props.slug }} class={tab}>
          Varkeep
          <Loading>
            <OpenTasks project={props.slug} />
          </Loading>
        </Link>
        <Link to="/$project/rules" params={{ project: props.slug }} class={tab}>
          Rules
        </Link>
      </Tabs>
      <Show when={mayEdit()}>
        <Button
          variant="ghost"
          size="icon-sm"
          class="absolute right-3 top-2.5"
          aria-label="Edit project"
          title="Edit project"
          onClick={() => setEditing(true)}
        >
          <i class="icon-[lucide--pencil] size-4" aria-hidden="true" />
        </Button>
        <ProjectDialog project={query.data} open={editing()} onOpenChange={setEditing} />
      </Show>
    </header>
  )
}
