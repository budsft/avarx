import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { errorMessage, get, post, put, remove } from '~/api/client'
import { planQuery, projectPath, projectQuery, queryClient } from '~/api/queries'
import type { PlanState, PlanView, StateChange, Step } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Phrase, Prose } from '~/components/prose'
import { Async, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Choice } from '~/components/ui/choice'
import { Copyable } from '~/components/ui/copyable'
import { Textarea } from '~/components/ui/field'
import { now } from '~/lib/clock'
import { formatInstant, since } from '~/lib/dates'
import { createDraft } from '~/lib/drafts'
import { withSteps } from '~/lib/markdown'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { plural } from '~/lib/words'
import { type PlanDraft, PlanEditor } from './plan-editor'
import { StepLine } from './step-line'
import { Track } from './track'
import { useTitle } from '~/lib/title'

export function PlanPage() {
  const params = useParams({ from: '/$project/plans/$plan' })
  return (
    <Page class="max-w-[74rem]">
      <Link
        to="/$project/plans"
        params={{ project: params().project }}
        class="mb-5 inline-flex items-center gap-1.5 text-sm text-muted hover:text-foreground"
      >
        <i class="icon-[lucide--arrow-left] size-4" aria-hidden="true" />
        All plans
      </Link>
      <Async problem="This plan could not be opened" fallback={<Skeleton class="h-80" />}>
        <Opened project={params().project} id={Number(params().plan)} />
      </Async>
    </Page>
  )
}

const written = ({ title, body, updatedAt }: PlanView) => ({
  text: { title, body, draft: false },
  at: updatedAt,
})

function Opened(props: { project: string; id: number }) {
  const query = useQuery(() => planQuery(props.project, props.id))
  const project = useQuery(() => projectQuery(props.project))
  useTitle(() => [query.data.title, project.data.name])
  const navigate = useNavigate()
  const [deleting, setDeleting] = createSignal(false)
  const path = (...parts: string[]) => projectPath(props.project, 'plans', props.id, ...parts)
  const refresh = () => queryClient.invalidateQueries({ queryKey: ['plans', props.project] })
  const change = async (action: () => Promise<void>) => {
    try {
      await action()
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await refresh()
  }
  const drafting = createDraft<PlanDraft>({
    save: async (text, updatedAt) => {
      await put(path(), { ...text, updatedAt })
      await refresh()
    },
    stored: async () => written(await get<PlanView>(path())),
  })
  const writer = () => query.data.draftedVia || query.data.who
  const steps = createMemo(() => new Map(query.data.steps.map((step) => [step.id, step])))
  const text = createMemo(() => withSteps(query.data.body, query.data.steps))
  const toggle = ({ id, state }: Step) =>
    void change(() => post(path('progress'), { step: [id, state === 'done' ? 'todo' : 'done'] }))
  const setState = (state: PlanState) => {
    const seen: StateChange = { state, updatedAt: query.data.updatedAt }
    void change(() => put(path('state'), seen))
  }
  const deletePlan = async () => {
    const { title } = query.data
    await remove(path())
    await navigate({ to: '/$project/plans', params: { project: props.project } })
    await refresh()
    notify(`“${title}” is deleted`)
  }
  return (
    <Show
      when={drafting.draft()}
      fallback={
        <div class="grid gap-x-14 gap-y-9 lg:grid-cols-[minmax(0,1fr)_17.5rem] lg:grid-rows-[auto_auto_1fr]">
          <header class="lg:col-span-2">
            <h2 class="display text-[1.75rem]">{query.data.title}</h2>
            <div class="mt-2 flex flex-wrap items-center justify-between gap-x-6 gap-y-2 lg:max-w-[46rem]">
              <p class="text-[0.8125rem] text-muted" title={formatInstant(query.data.updatedAt)}>
                {query.data.draftedVia ? 'Drafted' : 'Written'} {since(query.data.updatedAt, now())}
                {writer() ? ` by ${writer()}` : ''}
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
          <div class="lg:col-start-2">
            <State plan={query.data} onChange={setState} />
          </div>
          <article class="max-w-[46rem] lg:col-start-1 lg:row-span-2 lg:row-start-2">
            <Show
              when={query.data.body}
              fallback={<p class="text-muted">There is only a title. Say what should be done with “Edit”.</p>}
            >
              <Prose
                chapter
                text={text()}
                project={props.project}
                mentions={query.data.mentions}
                step={(id, text, below) => (
                  <Show when={steps().get(id)}>
                    {(step) => (
                      <StepLine step={step()} text={text} below={below} onToggle={() => toggle(step())} />
                    )}
                  </Show>
                )}
              />
            </Show>
          </article>
          <div class="lg:col-start-2">
            <Notes
              project={props.project}
              plan={query.data}
              onAdd={(note) => change(() => post(path('progress'), { note }))}
            />
          </div>
          <Confirm
            open={deleting()}
            onOpenChange={setDeleting}
            title="Delete this plan?"
            message={`“${query.data.title}”, its steps and notes will be gone for good.`}
            action="Delete plan"
            onConfirm={deletePlan}
          />
        </div>
      }
    >
      {(draft) => (
        <div class="max-w-[52rem]">
          <PlanEditor project={props.project} drafting={drafting} text={draft().now} />
        </div>
      )}
    </Show>
  )
}

const states: { value: PlanState; label: string; means: string }[] = [
  { value: 'draft', label: 'Draft', means: 'Your AI leaves it alone.' },
  { value: 'ready', label: 'Ready', means: 'Your AI begins when you say “do the plan”.' },
  { value: 'doing', label: 'Doing', means: 'The work has begun.' },
  { value: 'done', label: 'Done', means: '' },
]

function State(props: { plan: PlanView; onChange: (state: PlanState) => void }) {
  const count = (state: Step['state']) => props.plan.steps.filter((step) => step.state === state).length
  const current = () => states.find(({ value }) => value === props.plan.state)!
  const means = () =>
    props.plan.draftedVia
      ? `${props.plan.draftedVia} drafted this. Read it, change what you like, and set it to “Ready”. No AI begins before that.`
      : current().means
  return (
    <section>
      <Show when={props.plan.steps.length > 0}>
        <p class="figures mb-2 text-sm">
          <span class="font-medium">
            {count('done')} of {plural(props.plan.steps.length, 'step')}
          </span>{' '}
          <span class="text-muted">done</span>
        </p>
        <Track class="mb-5 h-2" parts={props.plan.steps.map(({ state }) => ({ state, count: 1 }))} />
      </Show>
      <Show when={mayEdit()} fallback={<p class="text-sm font-medium">{current().label}</p>}>
        <Choice
          label="State"
          value={props.plan.state}
          options={states}
          onChange={(state) => props.onChange(state)}
        />
      </Show>
      <p class="mt-2 text-[0.8125rem] text-muted">
        <Show when={props.plan.finishedAt} fallback={means()}>
          {(at) => <>Finished {since(at(), now())}.</>}
        </Show>
      </p>
      <Show when={props.plan.state === 'ready' || props.plan.state === 'doing'}>
        <Copyable class="mt-4 text-sm" label="what to say" text={`Do plan ${props.plan.id} in Avarx.`} />
      </Show>
    </section>
  )
}

function Notes(props: { project: string; plan: PlanView; onAdd: (note: string) => Promise<void> }) {
  const add = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = event.currentTarget
    const note = String(new FormData(form).get('note') ?? '').trim()
    if (!note) return
    await props.onAdd(note)
    form.reset()
  }
  return (
    <section aria-labelledby="notes">
      <h3 id="notes" class="text-sm font-medium">
        Notes
      </h3>
      <ul class="mt-3 grid gap-3 text-sm empty:hidden">
        <For each={props.plan.notes} keyed={(note) => note.id}>
          {(note) => (
            <li>
              <p class="whitespace-pre-line">
                <Phrase text={note().text} project={props.project} mentions={props.plan.mentions} />
              </p>
              <p class="text-[0.8125rem] text-faint">
                {note().via || note().who}, {since(note().at, now())}
              </p>
            </li>
          )}
        </For>
      </ul>
      <Show when={mayEdit()}>
        <form class="mt-3 grid gap-2" onSubmit={(event) => void add(event)}>
          <Textarea
            name="note"
            rows={2}
            maxlength={2000}
            required
            aria-label="New note"
            placeholder="Something your AI should know"
            class="field-sizing-content min-h-16 text-sm"
          />
          <Button type="submit" variant="outline" size="sm" class="justify-self-start">
            Add note
          </Button>
        </form>
      </Show>
    </section>
  )
}
