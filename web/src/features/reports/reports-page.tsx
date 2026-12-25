import { useQuery } from '@tanstack/solid-query'
import { Link } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { queryClient, reportsQuery, waitingQuery } from '~/api/queries'
import type { Attention, Report, ReportLink, RunResult } from '~/api/types'
import { Async, Empty, Page, PageHead, Skeleton } from '~/components/shell/page'
import { Button, buttonVariants } from '~/components/ui/button'
import { Track } from '~/features/plans/track'
import { now } from '~/lib/clock'
import { formatInstant, since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { everyWords, StateMark, states } from './states'
import { type Row, rowsOf } from './summary'
import { useTitle } from '~/lib/title'

export function ReportsPage() {
  useTitle(() => ['Reports'])
  return (
    <Page class="max-w-[80rem]">
      <PageHead title="Reports">
        <Show when={mayEdit()}>
          <Link to="/routines/new" class={buttonVariants({ variant: 'outline' })}>
            New routine
          </Link>
        </Show>
      </PageHead>
      <Async problem="The reports could not be loaded" fallback={<Skeleton class="h-80" />}>
        <Reports />
      </Async>
    </Page>
  )
}

function Reports() {
  const waiting = useQuery(() => waitingQuery())
  const query = useQuery(() => reportsQuery())
  return (
    <Show
      when={query.data.length > 0}
      fallback={
        <Empty
          title="No routines yet"
          message="A routine is the same work in many projects, such as a daily look at security alerts. You write once what should happen, ask your AI for it, and read here what came out in each project."
        >
          <Show when={mayEdit()}>
            <Link to="/routines/new" class={buttonVariants({ variant: 'outline' })}>
              Write a routine
            </Link>
          </Show>
        </Empty>
      }
    >
      <Show when={waiting.data.attention.length > 0}>
        <section aria-labelledby="needs-you" class="panel mb-10 overflow-hidden">
          <h2 id="needs-you" class="flex items-center gap-2.5 px-5 pb-3 pt-4 font-medium">
            <span class="size-2 rounded-full bg-mark" aria-hidden="true" />
            Needs you
          </h2>
          <ul class="divide-y border-t">
            <For each={waiting.data.attention} keyed={({ result }) => result.id}>
              {(entry) => <Question entry={entry()} />}
            </For>
          </ul>
        </section>
      </Show>
      <ul class="grid gap-6">
        <For each={query.data} keyed={({ routine }) => routine.slug}>
          {(report) => (
            <li>
              <RoutineReport report={report()} />
            </li>
          )}
        </For>
      </ul>
    </Show>
  )
}

/** Something that an AI has left to a person. */
function Question(props: { entry: Attention }) {
  const settle = async () => {
    const { id } = props.entry.result
    const send = (settled: boolean) => post(`/results/${id}/settle`, { settled })
    try {
      await send(true)
      notify('Dealt with', () => {
        void send(false).then(() => queryClient.invalidateQueries({ queryKey: ['waiting'] }))
      })
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await queryClient.invalidateQueries({ queryKey: ['waiting'] })
  }
  return (
    <li class="flex flex-wrap items-start justify-between gap-x-8 gap-y-3 px-5 py-4">
      <div class="min-w-0 max-w-3xl flex-1 basis-80">
        <p>{props.entry.result.summary}</p>
        <p class="mt-1 flex flex-wrap gap-x-4 text-[0.8125rem] text-muted">
          <span>
            {props.entry.result.project[1]}, {props.entry.routine[1]},{' '}
            {since(props.entry.result.at ?? 0, now())}
          </span>
          <Links links={props.entry.result.links} />
        </p>
      </div>
      <Show when={mayEdit()}>
        <Button variant="outline" size="sm" onClick={() => void settle()}>
          Dealt with
        </Button>
      </Show>
    </li>
  )
}

export function Links(props: { links: ReportLink[] }) {
  return (
    <For each={props.links} keyed={({ url }) => url}>
      {(link) => (
        <a
          href={link().url}
          target="_blank"
          rel="noreferrer"
          class="text-foreground underline decoration-line-strong underline-offset-4 hover:decoration-foreground"
        >
          {link().title}
        </a>
      )}
    </For>
  )
}

/** How long an AI may take for one project. */
const PATIENCE = 45 * 60_000

/** A routine as a table: a line for each project, and a mark for each run. */
function RoutineReport(props: { report: Report }) {
  const rows = createMemo(() => rowsOf(props.report))
  const last = () => props.report.runs.at(-1)
  const ofLast = createMemo(() => props.report.results.filter(({ run }) => run === last()?.id))
  const done = () => ofLast().filter(({ state }) => state !== 'waiting').length
  /** Nothing has come in for so long that nobody is at it any more. */
  const isBrokenOff = () =>
    now() - Math.max(last()?.startedAt ?? 0, ...ofLast().map(({ at }) => at ?? 0)) > PATIENCE
  return (
    <section aria-label={props.report.routine.name} class="panel overflow-hidden">
      <header class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1 px-5 pb-4 pt-4.5">
        <h2 class="display text-lg">
          <Link
            to="/routines/$routine"
            params={{ routine: props.report.routine.slug }}
            class="hover:underline hover:decoration-line-strong hover:underline-offset-4"
          >
            {props.report.routine.name}
          </Link>
        </h2>
        <p class="text-[0.8125rem] text-muted">
          <Show when={props.report.routine.enabled} fallback="Switched off">
            {everyWords(props.report.routine.every)}
          </Show>
          <Show when={last()}>
            {(run) => (
              <>
                , last {since(run().startedAt, now())}
                {run().via || run().who ? ` by ${run().via || run().who}` : ''}
              </>
            )}
          </Show>
          <Show when={props.report.routine.isDue}>
            <span class="ml-2.5 font-medium text-warn">Due</span>
          </Show>
        </p>
      </header>
      <Show when={last() && last()!.finishedAt === null}>
        <div class="px-5 pb-4">
          <Track
            parts={[
              { state: 'done', count: done() },
              { state: 'todo', count: ofLast().length - done() },
            ]}
          />
          <p class="figures mt-2 text-[0.8125rem] text-muted">
            {isBrokenOff() ? 'Broken off after' : 'Under way:'} {done()} of {ofLast().length} projects
            {isBrokenOff() ? '. It goes on when you ask for it again.' : ''}
          </p>
        </div>
      </Show>
      <Show
        when={rows().length > 0}
        fallback={
          <p class="border-t px-5 py-4 text-sm text-muted">
            It has not run yet. Say “do the routine {props.report.routine.name}” to your AI.
          </p>
        }
      >
        <ul class="divide-y border-t">
          <For each={rows()} keyed={({ slug }) => slug}>
            {(row) => <ProjectLine row={row()} />}
          </For>
        </ul>
      </Show>
    </section>
  )
}

function ProjectLine(props: { row: Row }) {
  /** An older run that somebody has pressed. */
  const [chosen, setChosen] = createSignal<number | null>(null)
  const shown = () =>
    props.row.cells.find(({ result }) => result && result.id === chosen())?.result ?? props.row.latest
  const title = (result: RunResult, at: number) =>
    `${formatInstant(at)}: ${states[result.state].label}${result.summary ? `. ${result.summary}` : ''}`
  return (
    <li class="grid items-start gap-x-6 gap-y-2 px-5 py-3 text-sm md:grid-cols-[10rem_auto_minmax(0,1fr)]">
      <Link
        to="/$project"
        params={{ project: props.row.slug }}
        class="truncate font-medium leading-5.5 hover:underline hover:decoration-line-strong hover:underline-offset-4"
      >
        {props.row.name}
      </Link>
      <div class="flex gap-[3px] overflow-x-auto [scrollbar-width:none]">
        <For each={props.row.cells} keyed={({ run }) => run.id}>
          {(cell) => (
            <Show
              when={cell().result}
              fallback={<span class="size-5.5 shrink-0" title={formatInstant(cell().run.startedAt)} />}
            >
              {(result) => (
                <button
                  type="button"
                  aria-pressed={shown() === result() ? 'true' : 'false'}
                  title={title(result(), cell().run.startedAt)}
                  class="rounded-xs outline-offset-1 transition-opacity hover:opacity-100 aria-[pressed=false]:opacity-55"
                  onClick={() => setChosen(result().id)}
                >
                  <StateMark state={result().state} />
                </button>
              )}
            </Show>
          )}
        </For>
      </div>
      <Show when={shown()} fallback={<p class="text-muted">Not looked at yet.</p>}>
        {(result) => (
          <p class="leading-5.5">
            <Show when={result() !== props.row.latest && result().at}>
              {(at) => <span class="text-faint">{since(at(), now())}: </span>}
            </Show>
            <span class={result().state === 'attention' ? '' : 'text-muted'}>{result().summary}</span>{' '}
            <span class="inline-flex flex-wrap gap-x-3 text-[0.8125rem]">
              <Links links={result().links} />
            </span>
          </p>
        )}
      </Show>
    </li>
  )
}
