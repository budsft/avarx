import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { get, put, remove } from '~/api/client'
import { projectPath, projectQuery, queryClient, varchivePageQuery, varchiveQuery } from '~/api/queries'
import type { VarchivePage } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Prose } from '~/components/prose'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { now } from '~/lib/clock'
import { formatInstant, since } from '~/lib/dates'
import { createDraft } from '~/lib/drafts'
import { notify } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { History } from './history'
import { type PageDraft, PageEditor } from './page-editor'
import { Lock } from './varchive-layout'
import { useTitle } from '~/lib/title'

export function VarchivePageView() {
  const params = useParams({ from: '/$project/varchive/$page' })
  return (
    <>
      <Link
        to="/$project/varchive"
        params={{ project: params().project }}
        class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted hover:text-foreground lg:hidden"
      >
        <i class="icon-[lucide--arrow-left] size-4" aria-hidden="true" />
        All pages
      </Link>
      <Async problem="This page could not be opened" fallback={<Skeleton class="h-80" />}>
        <Opened project={params().project} page={params().page} />
      </Async>
    </>
  )
}

const written = ({ title, body, sensitive, updatedAt }: VarchivePage) => ({
  text: { title, body, sensitive },
  at: updatedAt,
})

function Opened(props: { project: string; page: string }) {
  const query = useQuery(() => varchivePageQuery(props.project, props.page))
  const project = useQuery(() => projectQuery(props.project))
  useTitle(() => [query.data.title, project.data.name])
  const navigate = useNavigate()
  const [showing, setShowing] = createSignal<'nothing' | 'history' | 'delete'>('nothing')
  const path = () => projectPath(props.project, 'varchive', props.page)
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['varchive', props.project] })
  const drafting = createDraft<PageDraft>({
    save: async (text, updatedAt) => {
      await put(path(), { ...text, updatedAt })
      await refresh()
    },
    stored: async () => written(await get<VarchivePage>(path())),
  })
  const deletePage = async () => {
    const { title } = query.data
    await remove(path())
    await navigate({ to: '/$project/varchive', params: { project: props.project } })
    await refresh()
    notify(`“${title}” is deleted`)
  }
  return (
    <Show
      when={drafting.draft()}
      fallback={
        <article class="max-w-[44rem]">
          <header class="mb-7">
            <h2 class="display text-[1.75rem]">{query.data.title}</h2>
            <div class="mt-2 flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
              <p class="flex items-center gap-1.5 text-[0.8125rem] text-muted">
                <Show when={query.data.sensitive}>
                  <Lock />
                </Show>
                <span title={formatInstant(query.data.updatedAt)}>
                  Changed {since(query.data.updatedAt, now())} by {query.data.via || query.data.who}
                </span>
              </p>
              <div class="-mx-2 flex gap-0.5">
                <Show when={mayEdit()}>
                  <Button variant="ghost" size="sm" onClick={() => drafting.begin(written(query.data))}>
                    Edit
                  </Button>
                </Show>
                <Button variant="ghost" size="sm" onClick={() => setShowing('history')}>
                  History
                </Button>
                <Show when={mayEdit()}>
                  <Button variant="ghost" size="sm" onClick={() => setShowing('delete')}>
                    Delete
                  </Button>
                </Show>
              </div>
            </div>
          </header>
          <Prose chapter text={query.data.body} project={props.project} mentions={query.data.mentions} />
          <LinkedFrom project={props.project} page={query.data.slug} />
          <History
            open={showing() === 'history'}
            onOpenChange={(open) => setShowing(open ? 'history' : 'nothing')}
            project={props.project}
            page={query.data}
          />
          <Confirm
            open={showing() === 'delete'}
            onOpenChange={(open) => setShowing(open ? 'delete' : 'nothing')}
            title="Delete this page?"
            message={`“${query.data.title}” and everything it said before will be gone for good.`}
            action="Delete page"
            onConfirm={deletePage}
          />
        </article>
      }
    >
      {(draft) => <PageEditor project={props.project} drafting={drafting} text={draft().now} />}
    </Show>
  )
}

function LinkedFrom(props: { project: string; page: string }) {
  const query = useQuery(() => varchiveQuery(props.project))
  const pages = createMemo(() =>
    query.data.pages.filter(
      ({ slug, mentions }) => slug !== props.page && mentions.pages.some(([, page]) => page === props.page),
    ),
  )
  return (
    <Show when={pages().length > 0}>
      <section class="mt-12 border-t pt-4 text-sm">
        <h3 class="text-muted">Linked from</h3>
        <ul class="mt-1.5 flex flex-wrap gap-x-5 gap-y-1">
          <For each={pages()} keyed={(page) => page.slug}>
            {(page) => (
              <li>
                <Link
                  to="/$project/varchive/$page"
                  params={{ project: props.project, page: page().slug }}
                  class="underline decoration-line-strong underline-offset-4 hover:decoration-foreground"
                >
                  {page().title}
                </Link>
              </li>
            )}
          </For>
        </ul>
      </section>
    </Show>
  )
}
