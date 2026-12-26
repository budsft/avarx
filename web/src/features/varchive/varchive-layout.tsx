import { useQuery } from '@tanstack/solid-query'
import { Link, Outlet, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Loading, Show } from 'solid-js'
import { varchiveQuery } from '~/api/queries'
import { Async, Page } from '~/components/shell/page'
import { buttonVariants } from '~/components/ui/button'
import { Input } from '~/components/ui/field'
import { mayEdit } from '~/lib/session'

/** The pages at the side, and the open one next to them. */
export function VarchiveLayout() {
  const params = useParams({ from: '/$project/varchive' })
  return (
    <Async problem="The Varchive could not be loaded" fallback={<Page />}>
      <Sides project={params().project} />
    </Async>
  )
}

function Sides(props: { project: string }) {
  const query = useQuery(() => varchiveQuery(props.project))
  const isEmpty = () => query.data.pages.length === 0
  return (
    <Page class={isEmpty() ? 'max-w-[60rem]' : 'grid max-w-[78rem] gap-x-14 lg:grid-cols-[15rem_1fr]'}>
      <Show when={!isEmpty()}>
        {/* On smaller screens, the contents are a page of their own. */}
        <aside aria-label="Pages" class="max-lg:hidden">
          <div class="sticky top-8">
            <PageList project={props.project} />
          </div>
        </aside>
      </Show>
      <div class="min-w-0">
        <Loading>
          <Outlet />
        </Loading>
      </div>
    </Page>
  )
}

function PageList(props: { project: string }) {
  const query = useQuery(() => varchiveQuery(props.project))
  const [wanted, setWanted] = createSignal('')
  const pages = createMemo(() => {
    const text = wanted().trim().toLowerCase()
    return query.data.pages.filter(({ title }) => title.toLowerCase().includes(text))
  })
  return (
    <>
      <Show when={query.data.pages.length > 8}>
        <Input
          type="search"
          aria-label="Find a page"
          placeholder="Find a page"
          class="mb-3 h-9"
          value={wanted()}
          onInput={(event) => setWanted(event.currentTarget.value)}
        />
      </Show>
      <ul class="-mx-2.5 max-h-[calc(100dvh-var(--head)-9rem)] overflow-y-auto">
        <For each={pages()} keyed={(page) => page.slug}>
          {(page) => (
            <li>
              <Link
                to="/$project/varchive/$page"
                params={{ project: props.project, page: page().slug }}
                class="flex items-center gap-2 rounded-md px-2.5 py-1.5 text-sm text-muted transition-colors hover:bg-wash hover:text-foreground data-[status=active]:bg-wash-strong data-[status=active]:font-medium data-[status=active]:text-foreground"
              >
                <span class="min-w-0 truncate">{page().title}</span>
                <Show when={page().sensitive}>
                  <Lock class="ml-auto" />
                </Show>
              </Link>
            </li>
          )}
        </For>
      </ul>
      <Show when={mayEdit()}>
        <Link
          to="/$project/varchive/new"
          params={{ project: props.project }}
          class={buttonVariants({ variant: 'outline', size: 'sm', class: 'mt-4' })}
        >
          New page
        </Link>
      </Show>
    </>
  )
}

/** Marks a page that only people see, and the AIs that may. */
export function Lock(props: { class?: string }) {
  return (
    <i
      class={['icon-[lucide--lock] size-3.5 shrink-0 text-faint', props.class]}
      role="img"
      aria-label="Sensitive"
    />
  )
}
