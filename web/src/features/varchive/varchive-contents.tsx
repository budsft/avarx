import { useQuery } from '@tanstack/solid-query'
import { Link, useParams } from '@tanstack/solid-router'
import { For, Show } from 'solid-js'
import { projectQuery, varchiveQuery } from '~/api/queries'
import { Empty } from '~/components/shell/page'
import { buttonVariants } from '~/components/ui/button'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { mayEdit } from '~/lib/session'
import { plural } from '~/lib/words'
import { Lock } from './varchive-layout'
import { useTitle } from '~/lib/title'

/** All pages with what happened to them last. */
export function VarchiveContents() {
  const params = useParams({ from: '/$project/varchive' })
  const query = useQuery(() => varchiveQuery(params().project))
  const project = useQuery(() => projectQuery(params().project))
  useTitle(() => ['Varchive', project.data.name])
  const newPage = () => (
    <Show when={mayEdit()}>
      <Link
        to="/$project/varchive/new"
        params={{ project: params().project }}
        class={buttonVariants({ variant: 'outline' })}
      >
        New page
      </Link>
    </Show>
  )
  return (
    <Show
      when={query.data.pages.length > 0}
      fallback={
        <Empty
          title="Nothing written yet"
          message="The Varchive is for what the code does not say: decisions, how it is deployed, who to ask. Say “vibescribe this project” to your AI, and it asks you what it cannot find out. Or begin yourself."
        >
          {newPage()}
        </Empty>
      }
    >
      <header class="mb-6 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h2 class="display text-2xl">Varchive</h2>
          <p class="mt-1 text-sm text-muted">What the code does not say.</p>
        </div>
        <div class="lg:hidden">{newPage()}</div>
      </header>
      <ul class="border-t">
        <For each={query.data.pages} keyed={(page) => page.slug}>
          {(page) => (
            <li class="relative border-b transition-colors hover:bg-wash">
              <div class="flex items-baseline justify-between gap-6 py-3.5">
                <h3 class="flex min-w-0 items-center gap-2 font-medium">
                  <Link
                    to="/$project/varchive/$page"
                    params={{ project: params().project, page: page().slug }}
                    class="truncate outline-none after:absolute after:inset-0"
                  >
                    {page().title}
                  </Link>
                  <Show when={page().sensitive}>
                    <Lock />
                  </Show>
                </h3>
                <p class="shrink-0 text-[0.8125rem] text-muted">
                  <span class="max-sm:hidden">{page().via || page().who}, </span>
                  {since(page().updatedAt, now())}
                </p>
              </div>
            </li>
          )}
        </For>
      </ul>
      <Show when={query.data.hidden > 0}>
        <p class="mt-4 text-sm text-muted">
          And {plural(query.data.hidden, 'sensitive page')} that you may not read.
        </p>
      </Show>
    </Show>
  )
}
