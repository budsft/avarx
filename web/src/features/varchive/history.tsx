import { useQuery } from '@tanstack/solid-query'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { errorMessage, put } from '~/api/client'
import { pageVersionsQuery, projectPath, queryClient } from '~/api/queries'
import type { PageVersion, VarchivePage } from '~/api/types'
import { Diff } from '~/components/diff'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Dialog, DialogContent } from '~/components/ui/dialog'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'

/** What a page said before, and the way back to it. */
export function History(props: {
  open: boolean
  onOpenChange: (open: boolean) => void
  project: string
  page: VarchivePage
}) {
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent class="max-w-3xl" title={`History of “${props.page.title}”`}>
        <div class="px-6 pb-6 pt-4">
          <Async problem="The history could not be loaded" fallback={<Skeleton class="h-40" />}>
            <Versions
              project={props.project}
              page={props.page}
              onRestored={() => props.onOpenChange(false)}
            />
          </Async>
        </div>
      </DialogContent>
    </Dialog>
  )
}

function Versions(props: { project: string; page: VarchivePage; onRestored: () => void }) {
  const query = useQuery(() => pageVersionsQuery(props.project, props.page.slug))
  const [chosen, setChosen] = createSignal<number | null>(null)
  /** Each change with the text it was made to. */
  const changes = createMemo(() => {
    const { page } = props
    const latest = {
      id: 0,
      title: page.title,
      body: page.body,
      at: page.updatedAt,
      who: page.who,
      via: page.via,
    }
    const all: PageVersion[] = [latest, ...query.data]
    return all.map((version, index) => ({ version, before: all[index + 1]?.body ?? '' }))
  })
  const restore = async ({ title, body }: PageVersion) => {
    const { slug, sensitive, updatedAt } = props.page
    try {
      await put(projectPath(props.project, 'varchive', slug), { title, body, sensitive, updatedAt })
      await queryClient.invalidateQueries({ queryKey: ['varchive', props.project] })
      props.onRestored()
      notify('The earlier text is back')
    } catch (error) {
      notifyError(errorMessage(error))
    }
  }
  return (
    <ol class="divide-y">
      <For each={changes()} keyed={({ version }) => version.id}>
        {(change, index) => {
          const isOpen = () => (chosen() ?? 0) === change().version.id
          return (
            <li class="py-1">
              <button
                type="button"
                aria-expanded={isOpen() ? 'true' : 'false'}
                class="flex w-full items-center justify-between gap-4 rounded-md px-2 py-2 text-left text-sm hover:bg-wash"
                onClick={() => setChosen(isOpen() ? -1 : change().version.id)}
              >
                <span>
                  <span class="font-medium">{change().version.via || change().version.who}</span>{' '}
                  <span class="text-muted">
                    {index() === changes().length - 1 ? 'wrote it' : 'changed it'}{' '}
                    {since(change().version.at, now())}
                  </span>
                </span>
                <i
                  class={[
                    'icon-[lucide--chevron-down] size-4 text-faint transition-transform',
                    { 'rotate-180': isOpen() },
                  ]}
                  aria-hidden="true"
                />
              </button>
              <Show when={isOpen()}>
                <div class="px-2 pb-3 pt-1">
                  <Diff before={change().before} after={change().version.body} class="max-h-80" />
                  <Show when={mayEdit() && index() > 0}>
                    <Button
                      variant="outline"
                      size="sm"
                      class="mt-3"
                      onClick={() => void restore(change().version)}
                    >
                      Go back to this
                    </Button>
                  </Show>
                </div>
              </Show>
            </li>
          )
        }}
      </For>
    </ol>
  )
}
