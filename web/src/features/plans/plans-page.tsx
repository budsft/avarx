import { useQuery } from '@tanstack/solid-query'
import { Link, useParams } from '@tanstack/solid-router'
import { createMemo, For, Show } from 'solid-js'
import { plansQuery, projectQuery } from '~/api/queries'
import type { PlanCard, PlanState } from '~/api/types'
import { Async, Empty, Page, Skeleton } from '~/components/shell/page'
import { buttonVariants } from '~/components/ui/button'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { mayEdit } from '~/lib/session'
import { plural } from '~/lib/words'
import { Track } from './track'
import { useTitle } from '~/lib/title'

export function PlansPage() {
  const params = useParams({ from: '/$project' })
  return (
    <Page class="max-w-[60rem]">
      <Async problem="The plans could not be loaded" fallback={<Skeleton class="h-64" />}>
        <Plans project={params().project} />
      </Async>
    </Page>
  )
}

const groups: { state: PlanState; title: string }[] = [
  { state: 'doing', title: 'In progress' },
  { state: 'ready', title: 'Ready' },
  { state: 'draft', title: 'Drafts' },
  { state: 'done', title: 'Done' },
]

function Plans(props: { project: string }) {
  const query = useQuery(() => plansQuery(props.project))
  const project = useQuery(() => projectQuery(props.project))
  useTitle(() => ['Plans', project.data.name])
  const filled = createMemo(() =>
    groups
      .map((group) => ({ ...group, plans: query.data.filter(({ state }) => state === group.state) }))
      .filter(({ plans }) => plans.length > 0),
  )
  const newPlan = () => (
    <Show when={mayEdit()}>
      <Link
        to="/$project/plans/new"
        params={{ project: props.project }}
        class={buttonVariants({ variant: 'outline' })}
      >
        New plan
      </Link>
    </Show>
  )
  return (
    <Show
      when={query.data.length > 0}
      fallback={
        <Empty
          title="No plans yet"
          message="Say “vibeplan that” to your AI about something you have just talked about, and it drafts the steps here. Or write them yourself. Then say “do the plan”, and watch them get ticked off."
        >
          {newPlan()}
        </Empty>
      }
    >
      <header class="mb-8 flex flex-wrap items-end justify-between gap-4">
        <h2 class="display text-2xl">Plans</h2>
        {newPlan()}
      </header>
      <div class="grid gap-9">
        <For each={filled()} keyed={(group) => group.state}>
          {(group) => (
            <section aria-label={group().title}>
              <h3 class="mb-3 flex items-baseline gap-2 text-sm font-medium">
                {group().title}
                <span class="figures font-normal text-faint">{group().plans.length}</span>
              </h3>
              <ul class="grid gap-3">
                <For each={group().plans} keyed={(plan) => plan.id}>
                  {(plan) => <PlanLine project={props.project} plan={plan()} />}
                </For>
              </ul>
            </section>
          )}
        </For>
      </div>
    </Show>
  )
}

function PlanLine(props: { project: string; plan: PlanCard }) {
  const parts = () => {
    const { steps, done, blocked, doing } = props.plan
    const active = doing === null ? 0 : 1
    return [
      { state: 'done', count: done },
      { state: 'doing', count: active },
      { state: 'blocked', count: blocked },
      { state: 'todo', count: steps - done - blocked - active },
    ] as const
  }
  return (
    <li class="panel px-5 py-4 transition-colors focus-within:border-line-strong hover:border-line-strong">
      <div class="flex items-baseline justify-between gap-6">
        <h4 class="min-w-0 font-medium">
          <Link
            to="/$project/plans/$plan"
            params={{ project: props.project, plan: String(props.plan.id) }}
            class="outline-none after:absolute after:inset-0"
          >
            {props.plan.title}
          </Link>
        </h4>
        <p class="shrink-0 text-[0.8125rem] text-muted">{since(props.plan.touchedAt, now())}</p>
      </div>
      <Show when={props.plan.draftedVia}>
        {(ai) => <p class="mt-1 text-[0.8125rem] text-muted">Drafted by {ai()}, for you to read</p>}
      </Show>
      <Show when={props.plan.steps > 0}>
        <Track parts={[...parts()]} class="mt-3.5" />
        <p class="figures mt-2.5 flex flex-wrap gap-x-4 text-[0.8125rem] text-muted">
          <span>
            {props.plan.done} of {plural(props.plan.steps, 'step')} done
          </span>
          <Show when={props.plan.blocked > 0}>
            <span class="text-danger">{props.plan.blocked} blocked</span>
          </Show>
          <Show when={props.plan.doing}>{(step) => <span class="min-w-0 truncate">Now: {step()}</span>}</Show>
        </p>
      </Show>
    </li>
  )
}
