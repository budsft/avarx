import { useQuery } from '@tanstack/solid-query'
import { Link } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { activityQuery, projectsQuery } from '~/api/queries'
import type { ProjectCard } from '~/api/types'
import { Async, Page, PageHead, Skeleton } from '~/components/shell/page'
import { Sketch } from '~/components/sketch'
import { Button, buttonVariants } from '~/components/ui/button'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { mayEdit } from '~/lib/session'
import { plural } from '~/lib/words'
import { ActivityLine } from './activity-line'
import { AddProject } from './add-project'
import { ForLater } from './for-later'
import { NeedsYou } from './needs-you'
import { useTitle } from '~/lib/title'

export function HomePage() {
  const [adding, setAdding] = createSignal(false)
  useTitle(() => ['Projects'])
  return (
    <Page>
      <PageHead title="Projects">
        <Show when={mayEdit()}>
          <Button variant="outline" onClick={() => setAdding(true)}>
            Add a project
          </Button>
        </Show>
      </PageHead>
      <AddProject open={adding()} onOpenChange={setAdding} />
      <div class="grid gap-x-12 gap-y-14 xl:grid-cols-[1fr_20rem]">
        <div class="min-w-0">
          <Async problem="What needs you could not be loaded">
            <NeedsYou />
          </Async>
          <Async problem="The projects could not be loaded" fallback={<Placeholder />}>
            <Projects />
          </Async>
        </div>
        <div class="grid min-w-0 content-start gap-12">
          <Async problem="The tasks could not be loaded">
            <ForLater />
          </Async>
          <Async problem="The latest changes could not be loaded">
            <Lately />
          </Async>
        </div>
      </div>
    </Page>
  )
}

const grid = 'grid gap-5 sm:grid-cols-2 2xl:grid-cols-3'

const Placeholder = () => (
  <div class={grid}>
    <Skeleton class="h-72" />
    <Skeleton class="h-72" />
  </div>
)

function Projects() {
  const query = useQuery(() => projectsQuery())
  const latestFirst = createMemo(() =>
    [...query.data].sort((a, b) => (b.lastActivityAt ?? 0) - (a.lastActivityAt ?? 0)),
  )
  return (
    <Show when={query.data.length > 0} fallback={<FirstSteps />}>
      <ul class={grid}>
        <For each={latestFirst()} keyed={(card) => card.slug}>
          {(card) => <Card card={card()} />}
        </For>
      </ul>
    </Show>
  )
}

function Card(props: { card: ProjectCard }) {
  return (
    <li class="panel group overflow-hidden transition-colors focus-within:border-line-strong hover:border-line-strong">
      <div class="aspect-[16/10] border-b bg-background">
        <Show
          when={props.card.sketch.length > 0}
          fallback={
            <p class="flex size-full items-center justify-center px-8 text-center text-sm text-faint">
              Not mapped yet. Say “vibemap this” in its folder.
            </p>
          }
        >
          <Sketch files={props.card.sketch} class="size-full" />
        </Show>
      </div>
      <div class="px-4.5 pb-4 pt-3.5">
        <h2 class="display text-lg">
          <Link
            to="/$project"
            params={{ project: props.card.slug }}
            class="outline-none after:absolute after:inset-0"
          >
            {props.card.name}
          </Link>
        </h2>
        <Show when={props.card.summary}>
          <p class="mt-1 line-clamp-2 text-sm text-muted">{props.card.summary}</p>
        </Show>
        <p class="figures mt-3 text-[0.8125rem] text-muted">{stateOf(props.card)}</p>
      </div>
    </li>
  )
}

/** `237 files, 14 changed since the map was drawn`. */
function stateOf(card: ProjectCard) {
  const at = card.lastActivityAt === null ? '' : since(card.lastActivityAt, now())
  if (!card.files) return at && `Added ${at}`
  const parts = [plural(card.files, 'file')]
  if (card.described < card.files) parts.push(`${card.files - card.described} not described yet`)
  else if (card.stale > 0) parts.push(`${card.stale} changed since the map was drawn`)
  else if (at) parts.push(`last worked on ${at}`)
  return parts.join(', ')
}

/** What to do on a new Avarx. */
function FirstSteps() {
  return (
    <section class="panel px-7 py-8 sm:px-10 sm:py-10">
      <h2 class="display text-2xl">Let your AI draw the first map</h2>
      <ol class="mt-6 grid gap-5 text-muted sm:grid-cols-3">
        <For
          each={[
            ['Connect it', 'Create a token and paste one command. It takes a minute.'],
            ['Ask for a map', 'Open a project with your AI and say “vibemap this”.'],
            ['Watch it here', 'The project appears on this page while your AI describes it.'],
          ]}
        >
          {([title, text], index) => (
            <li class="border-t border-line-strong pt-4">
              <p class="font-medium text-foreground">
                {index() + 1}. {title}
              </p>
              <p class="mt-1 text-sm">{text}</p>
            </li>
          )}
        </For>
      </ol>
      <Link to="/settings/connect" class={buttonVariants({ class: 'mt-8' })}>
        Connect an AI
      </Link>
    </section>
  )
}

function Lately() {
  const query = useQuery(() => activityQuery())
  return (
    <Show when={query.data.length > 0}>
      <section aria-labelledby="lately">
        <h2 id="lately" class="font-medium">
          Lately
        </h2>
        <ul class="mt-4 grid gap-4 text-sm">
          <For each={query.data.slice(0, 12)} keyed={(entry) => entry.id}>
            {(entry) => <ActivityLine entry={entry()} />}
          </For>
        </ul>
      </section>
    </Show>
  )
}
