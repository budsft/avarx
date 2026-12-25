import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { get, put, remove } from '~/api/client'
import { projectsQuery, queryClient, reportQuery, routineQuery } from '~/api/queries'
import type { Report, RoutineText, Run } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Prose } from '~/components/prose'
import { Async, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Copyable } from '~/components/ui/copyable'
import { now } from '~/lib/clock'
import { formatInstant, since } from '~/lib/dates'
import { createDraft } from '~/lib/drafts'
import { notify } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { listed } from '~/lib/words'
import { Links } from './reports-page'
import { type RoutineDraft, RoutineEditor } from './routine-editor'
import { everyWords, StateMark, states } from './states'
import { countStates } from './summary'
import { useTitle } from '~/lib/title'

export function RoutinePage() {
  const params = useParams({ from: '/routines/$routine' })
  return (
    <Page class="max-w-[74rem]">
      <Link
        to="/reports"
        class="mb-5 inline-flex items-center gap-1.5 text-sm text-muted hover:text-foreground"
      >
        <i class="icon-[lucide--arrow-left] size-4" aria-hidden="true" />
        Reports
      </Link>
      <Async problem="This routine could not be opened" fallback={<Skeleton class="h-80" />}>
        <Opened slug={params().routine} />
      </Async>
    </Page>
  )
}

const written = ({ updatedAt, ...text }: RoutineText) => ({ text, at: updatedAt })

function Opened(props: { slug: string }) {
  const query = useQuery(() => routineQuery(props.slug))
  useTitle(() => [query.data.name, 'Reports'])
  const report = useQuery(() => reportQuery(props.slug))
  const projects = useQuery(() => projectsQuery())
  const navigate = useNavigate()
  const [deleting, setDeleting] = createSignal(false)
  const path = () => `/routines/${encodeURIComponent(props.slug)}`
  const refresh = () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: ['routines'] }),
      queryClient.invalidateQueries({ queryKey: ['reports'] }),
    ])
  const drafting = createDraft<RoutineDraft>({
    save: async (text, updatedAt) => {
      await put(path(), { ...text, updatedAt })
      await refresh()
    },
    stored: async () => written(await get<RoutineText>(path())),
  })
  const names = () => {
    const slugs = query.data.projects
    if (!slugs) return 'All projects'
    return listed(slugs.map((slug) => projects.data.find((project) => project.slug === slug)?.name ?? slug))
  }
  const deleteRoutine = async () => {
    const { name } = query.data
    await remove(path())
    await navigate({ to: '/reports' })
    await refresh()
    notify(`“${name}” is deleted`)
  }
  return (
    <Show
      when={drafting.draft()}
      fallback={
        <div class="grid gap-x-14 gap-y-9 lg:grid-cols-[minmax(0,1fr)_17.5rem] lg:grid-rows-[auto_1fr]">
          <header>
            <h1 class="display text-[1.75rem]">{query.data.name}</h1>
            <div class="mt-2 flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
              <p class="text-[0.8125rem] text-muted">
                {query.data.enabled ? everyWords(query.data.every) : 'Switched off'}. {names()}.
              </p>
              <Show when={mayEdit()}>
                <div class="-mx-2 flex gap-0.5">
                  <Button variant="ghost" size="sm" onClick={() => drafting.begin(written(query.data))}>
                    Edit
                  </Button>
                  <Button variant="ghost" size="sm" onClick={() => setDeleting(true)}>
                    Delete
                  </Button>
                </div>
              </Show>
            </div>
          </header>
          <aside class="text-sm lg:row-span-2" aria-label="How to run it">
            <h2 class="mb-2 font-medium">Run it</h2>
            <Copyable text={`Do the routine “${query.data.name}” from Avarx.`} label="what to say" />
            <p class="mt-2 text-[0.8125rem] text-muted">
              Say this to your AI on a computer that has your projects. To have it done without asking,
              schedule the sentence there, for example in Claude Code.
            </p>
          </aside>
          <div class="min-w-0">
            <section aria-label="What to do" class="max-w-[46rem]">
              <Prose text={query.data.body} />
            </section>
            <section class="mt-12">
              <h2 class="display mb-3 text-xl">Runs</h2>
              <Runs report={report.data} />
            </section>
          </div>
          <Confirm
            open={deleting()}
            onOpenChange={setDeleting}
            title="Delete this routine?"
            message={`“${query.data.name}” and all of its reports will be gone for good.`}
            action="Delete routine"
            onConfirm={deleteRoutine}
          />
        </div>
      }
    >
      {(draft) => (
        <div class="max-w-[52rem]">
          <RoutineEditor drafting={drafting} text={draft().now} />
        </div>
      )}
    </Show>
  )
}

function Runs(props: { report: Report }) {
  const newestFirst = createMemo(() => [...props.report.runs].reverse())
  return (
    <Show when={newestFirst().length > 0} fallback={<p class="text-muted">It has not run yet.</p>}>
      <ul class="border-t">
        <For each={newestFirst()} keyed={(run) => run.id}>
          {(run, index) => <RunLine run={run()} report={props.report} isLatest={index() === 0} />}
        </For>
      </ul>
    </Show>
  )
}

function RunLine(props: { run: Run; report: Report; isLatest: boolean }) {
  const [opened, setOpened] = createSignal<boolean | null>(null)
  const isOpen = () => opened() ?? props.isLatest
  const results = createMemo(() => props.report.results.filter(({ run }) => run === props.run.id))
  const counts = () =>
    countStates(results())
      .map(({ state, count }) => `${count} ${states[state].label.toLowerCase()}`)
      .join(', ')
  return (
    <li class="border-b">
      <button
        type="button"
        aria-expanded={isOpen() ? 'true' : 'false'}
        class="flex w-full items-center justify-between gap-4 py-3 text-left text-sm hover:bg-wash"
        onClick={() => setOpened(!isOpen())}
      >
        <span>
          <span
            class="inline-block font-medium first-letter:uppercase"
            title={formatInstant(props.run.startedAt)}
          >
            {since(props.run.startedAt, now())}
          </span>
          <span class="text-muted">
            , {props.run.via || props.run.who}: {counts()}
          </span>
        </span>
        <i
          class={[
            'icon-[lucide--chevron-down] size-4 shrink-0 text-faint transition-transform',
            { 'rotate-180': isOpen() },
          ]}
          aria-hidden="true"
        />
      </button>
      <Show when={isOpen()}>
        <ul class="grid gap-3 pb-5 pt-1">
          <For each={results()} keyed={(result) => result.id}>
            {(result) => (
              <li class="flex gap-3 text-sm">
                <StateMark state={result().state} />
                <p class="min-w-0 leading-5.5">
                  <span class="font-medium">{result().project[1]}</span>{' '}
                  <span class="text-muted">{result().summary || 'Not looked at yet.'}</span>{' '}
                  <span class="inline-flex flex-wrap gap-x-3 text-[0.8125rem]">
                    <Links links={result().links} />
                  </span>
                </p>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </li>
  )
}
