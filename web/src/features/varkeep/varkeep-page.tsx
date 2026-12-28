import { useQuery } from '@tanstack/solid-query'
import { useLocation, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { errorMessage, get, post, put, remove } from '~/api/client'
import { projectPath, projectQuery, queryClient, varkeepQuery } from '~/api/queries'
import type { Task, TaskChange, TaskState, TaskText } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Phrase, Prose } from '~/components/prose'
import { Async, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Field, Input, Textarea } from '~/components/ui/field'
import { Writing } from '~/components/writing'
import { now } from '~/lib/clock'
import { copy } from '~/lib/copy'
import { formatInstant, since } from '~/lib/dates'
import { createDraft } from '~/lib/drafts'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { useTitle } from '~/lib/title'
import { createWanted } from '~/lib/wanted'
import { by } from '~/lib/words'

export function VarkeepPage() {
  const params = useParams({ from: '/$project' })
  return (
    <Page class="max-w-[58rem]">
      <Async problem="The Varkeep could not be loaded" fallback={<Skeleton class="h-80" />}>
        <Tasks project={params().project} />
      </Async>
    </Page>
  )
}

const path = (project: string, ...parts: (string | number)[]) => projectPath(project, 'varkeep', ...parts)
const refresh = (project: string) => queryClient.invalidateQueries({ queryKey: ['varkeep', project] })

function Tasks(props: { project: string }) {
  const query = useQuery(() => varkeepQuery(props.project))
  const project = useQuery(() => projectQuery(props.project))
  const location = useLocation()
  useTitle(() => ['Varkeep', project.data.name])
  const open = createMemo(() => query.data.filter(({ state }) => state !== 'done'))
  const done = createMemo(() => query.data.filter(({ state }) => state === 'done'))
  const isDoneWanted = () => done().some(({ number }) => location().hash === `task-${number}`)
  return (
    <>
      <header class="mb-7">
        <h2 class="display text-2xl">Varkeep</h2>
        <p class="mt-2 max-w-2xl text-muted">
          What you want to have done one day. Say <span class="text-foreground">“taskeep that”</span> to your
          AI about something you have just talked about, or write it here. Nothing happens until you say so,
          for example <span class="text-foreground">“do task {open()[0]?.number ?? 1}”</span>.
        </p>
      </header>
      <Show when={mayEdit()}>
        <NewTask project={props.project} />
      </Show>
      <ul aria-label="Open" class="grid gap-3">
        <For
          each={open()}
          keyed={(task) => task.number}
          fallback={
            <li class="text-muted">
              {done().length > 0 ? 'Everything is done.' : 'There is nothing here yet.'}
            </li>
          }
        >
          {(task) => <OpenTask project={props.project} task={task()} />}
        </For>
      </ul>
      <Show when={done().length > 0}>
        <details class="group mt-12 border-t pt-5" open={isDoneWanted()}>
          <summary class="flex items-center gap-2 text-sm font-medium">
            <i
              class="icon-[lucide--chevron-right] size-4 text-faint transition-transform group-open:rotate-90"
              aria-hidden="true"
            />
            Done
            <span class="figures font-normal text-faint">{done().length}</span>
          </summary>
          <ul class="mt-3 divide-y">
            <For each={done()} keyed={(task) => task.number}>
              {(task) => <DoneTask project={props.project} task={task()} />}
            </For>
          </ul>
        </details>
      </Show>
    </>
  )
}

/** A line is enough for a task. Whoever has more to say edits it afterwards. */
function NewTask(props: { project: string }) {
  const [busy, setBusy] = createSignal(false)
  const add = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = event.currentTarget
    const title = String(new FormData(form).get('title') ?? '').trim()
    if (!title || busy()) return
    setBusy(true)
    try {
      const text: TaskText = { title, body: '', writtenAt: null }
      await post(path(props.project), text)
      form.reset()
      await refresh(props.project)
    } catch (error) {
      notifyError(errorMessage(error))
    } finally {
      setBusy(false)
    }
  }
  return (
    <form class="mb-7 flex gap-2.5" onSubmit={(event) => void add(event)}>
      <Input
        name="title"
        required
        maxlength={120}
        autocomplete="off"
        aria-label="New task"
        placeholder="Something to do one day"
        class="min-w-0 flex-1"
      />
      <Button type="submit" variant="outline" disabled={busy()}>
        Add
      </Button>
    </form>
  )
}

/** Changes how far a task is, with a way back. */
async function change(project: string, task: Task, state: TaskState, said?: string) {
  const { number, state: before, note } = task
  const send = async (input: TaskChange) => {
    try {
      await put(path(project, number, 'state'), input)
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await refresh(project)
  }
  await send({ state, note })
  if (said) notify(said, () => void send({ state: before, note }))
}

const written = ({ title, body, writtenAt }: Task) => ({ text: { title, body }, at: writtenAt })

/** One task, with its number to name it by. */
function OpenTask(props: { project: string; task: Task }) {
  let item!: HTMLLIElement
  const isWanted = createWanted(
    () => `task-${props.task.number}`,
    () => item,
  )
  const drafting = createDraft<Pick<TaskText, 'title' | 'body'>>({
    save: async (text, writtenAt) => {
      await put(path(props.project, props.task.number), { ...text, writtenAt } satisfies TaskText)
      await refresh(props.project)
    },
    stored: async () => {
      const all = await get<Task[]>(path(props.project))
      return written(all.find(({ number }) => number === props.task.number) ?? props.task)
    },
  })
  return (
    <li
      ref={(element) => (item = element)}
      id={`task-${props.task.number}`}
      class={[
        'panel grid grid-cols-[auto_1fr] gap-x-4 px-4 py-4 sm:gap-x-5 sm:px-5',
        { 'border-mark!': isWanted() },
      ]}
    >
      <p class="figures min-w-7 text-2xl font-semibold leading-7 text-muted">
        <span class="sr-only">Task </span>
        {props.task.number}
      </p>
      <div class="min-w-0">
        <Show
          when={drafting.draft()}
          fallback={
            <Shown
              project={props.project}
              task={props.task}
              onEdit={() => drafting.begin(written(props.task))}
            />
          }
        >
          {(draft) => (
            <Writing drafting={drafting} compare={({ title, body }) => `${title}\n\n${body}`}>
              <Field label="What to do" class="mb-4">
                {({ id }) => (
                  <Input
                    id={id}
                    value={draft().now.title}
                    required
                    maxlength={120}
                    autocomplete="off"
                    onInput={(event) => drafting.change({ title: event.currentTarget.value })}
                  />
                )}
              </Field>
              <Field label="What your AI should know about it">
                {({ id }) => (
                  <Textarea
                    id={id}
                    value={draft().now.body}
                    placeholder="What you want and why, in a few sentences. How to do it is planned when the work begins."
                    class="field-sizing-content min-h-28"
                    onInput={(event) => drafting.change({ body: event.currentTarget.value })}
                  />
                )}
              </Field>
            </Writing>
          )}
        </Show>
      </div>
    </li>
  )
}

function Shown(props: { project: string; task: Task; onEdit: () => void }) {
  const [deleting, setDeleting] = createSignal(false)
  return (
    <>
      <h3 class="text-[1.0625rem] font-medium leading-7">{props.task.title}</h3>
      <Show when={props.task.body}>
        <Prose class="mt-1.5" text={props.task.body} project={props.project} mentions={props.task.mentions} />
      </Show>
      <Show when={props.task.state === 'doing' || props.task.note}>
        <p class="mt-3 flex items-baseline gap-2 text-sm">
          <Show when={props.task.state === 'doing'}>
            <span class="size-2 shrink-0 rounded-full bg-mark motion-safe:animate-pulse" aria-hidden="true" />
            {by(...props.task.updatedBy)} began {since(props.task.updatedAt, now())}.
          </Show>
          <span class="text-muted">
            <Note project={props.project} task={props.task} />
          </span>
        </p>
      </Show>
      <div
        class={[
          'mt-4 flex flex-wrap items-center gap-x-2 gap-y-2.5',
          { '-ml-3': props.task.state === 'doing' },
        ]}
      >
        <Show when={props.task.state === 'open'}>
          <Button
            variant="outline"
            size="sm"
            title="Copy this for your AI"
            onClick={() => void copy(`Do task ${props.task.number} from Avarx.`)}
          >
            <i class="icon-[lucide--copy] size-3.5 text-faint" aria-hidden="true" />
            Do task {props.task.number}
          </Button>
        </Show>
        <Show when={mayEdit()}>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void change(props.project, props.task, 'done', 'Done')}
          >
            Done
          </Button>
          <Show when={props.task.state === 'doing'}>
            <Button variant="ghost" size="sm" onClick={() => void change(props.project, props.task, 'open')}>
              Put back
            </Button>
          </Show>
          <Button variant="ghost" size="sm" onClick={() => props.onEdit()}>
            Edit
          </Button>
          <Button variant="ghost" size="sm" onClick={() => setDeleting(true)}>
            Delete
          </Button>
        </Show>
        <p class="ml-auto text-[0.8125rem] text-faint" title={formatInstant(props.task.writtenAt)}>
          {by(props.task.who, props.task.via)}, {since(props.task.writtenAt, now())}
        </p>
      </div>
      <Delete project={props.project} task={props.task} open={deleting()} onOpenChange={setDeleting} />
    </>
  )
}

const Note = (props: { project: string; task: Task }) => (
  <Phrase text={props.task.note} project={props.project} mentions={props.task.mentions} />
)

function Delete(props: {
  project: string
  task: Task
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const deleteTask = async () => {
    await remove(path(props.project, props.task.number))
    await refresh(props.project)
  }
  return (
    <Confirm
      open={props.open}
      onOpenChange={(open) => props.onOpenChange(open)}
      title={`Delete task ${props.task.number}?`}
      message={`“${props.task.title}” will be gone for good.`}
      action="Delete"
      onConfirm={deleteTask}
    />
  )
}

/** What came out of a task, in a line. */
function DoneTask(props: { project: string; task: Task }) {
  let item!: HTMLLIElement
  createWanted(
    () => `task-${props.task.number}`,
    () => item,
  )
  const [deleting, setDeleting] = createSignal(false)
  return (
    <li
      ref={(element) => (item = element)}
      id={`task-${props.task.number}`}
      class="grid grid-cols-[auto_1fr] gap-x-4 py-3.5 text-sm sm:gap-x-5"
    >
      <p class="figures min-w-7 text-faint">{props.task.number}</p>
      <div class="min-w-0">
        <p class="font-medium">{props.task.title}</p>
        <p class="mt-0.5 text-muted">
          {by(...props.task.updatedBy)}, {since(props.task.updatedAt, now())}
          <Show when={props.task.note}>
            {'. '}
            <span class="text-foreground">
              <Note project={props.project} task={props.task} />
            </span>
          </Show>
        </p>
        <Show when={props.task.body}>
          <details class="group/text mt-1.5">
            <summary class="flex w-fit items-center gap-1 text-muted hover:text-foreground">
              <i
                class="icon-[lucide--chevron-right] -ml-0.5 size-3.5 text-faint transition-transform group-open/text:rotate-90"
                aria-hidden="true"
              />
              What it said
            </summary>
            <Prose
              class="mt-2"
              text={props.task.body}
              project={props.project}
              mentions={props.task.mentions}
            />
          </details>
        </Show>
        <Show when={mayEdit()}>
          <div class="-ml-3 mt-1 flex gap-0.5">
            <Button variant="ghost" size="sm" onClick={() => void change(props.project, props.task, 'open')}>
              Open again
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setDeleting(true)}>
              Delete
            </Button>
          </div>
        </Show>
      </div>
      <Delete project={props.project} task={props.task} open={deleting()} onOpenChange={setDeleting} />
    </li>
  )
}
