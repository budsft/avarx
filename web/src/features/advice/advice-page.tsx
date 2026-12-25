import { useQuery } from '@tanstack/solid-query'
import { Link, useLocation, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, onSettled, Show } from 'solid-js'
import { errorMessage, put, remove } from '~/api/client'
import { adviceQuery, projectPath, projectQuery, queryClient } from '~/api/queries'
import type { Advice, AdviceChange, AdvicePlace, AdviceState } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Phrase, Prose } from '~/components/prose'
import { Async, Empty, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { now } from '~/lib/clock'
import { copy } from '~/lib/copy'
import { formatInstant, since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { useTitle } from '~/lib/title'
import { isSettled, sentence, weights } from './weights'

export function AdvicePage() {
  const params = useParams({ from: '/$project' })
  return (
    <Page class="max-w-[58rem]">
      <Async problem="The advice could not be loaded" fallback={<Skeleton class="h-80" />}>
        <AllAdvice project={params().project} />
      </Async>
    </Page>
  )
}

function AllAdvice(props: { project: string }) {
  const query = useQuery(() => adviceQuery(props.project))
  const project = useQuery(() => projectQuery(props.project))
  useTitle(() => ['Advice', project.data.name])
  const open = createMemo(() =>
    weights
      .map((group) => ({
        ...group,
        advice: query.data.filter((advice) => !isSettled(advice) && advice.weight === group.weight),
      }))
      .filter(({ advice }) => advice.length > 0),
  )
  const settled = createMemo(() => query.data.filter(isSettled).sort((a, b) => b.updatedAt - a.updatedAt))
  return (
    <Show
      when={query.data.length > 0}
      fallback={
        <Empty
          title="No advice yet"
          message="Say “vibecheck this” to your AI. It looks at the project as a whole and writes down what is worth fixing, what could be better, and what is good to know. Then you decide what comes of it."
        />
      }
    >
      <header class="mb-9">
        <h2 class="display text-2xl">Advice</h2>
        <p class="mt-2 max-w-2xl text-muted">
          What an AI noticed in this project. Nothing happens until you say so, for example{' '}
          <span class="text-foreground">“look into advice {open()[0]?.advice[0]?.number ?? 1}”</span>.
        </p>
      </header>
      <div class="grid gap-11">
        <For
          each={open()}
          keyed={({ weight }) => weight}
          fallback={<p class="text-muted">All of it is settled. Say “vibecheck this” for a fresh look.</p>}
        >
          {(group) => (
            <section aria-label={group().title}>
              <h3 class="mb-3 flex items-center gap-2 text-sm font-medium">
                <i
                  class={[group().icon, 'size-4', group().weight === 'fix' ? 'text-mark' : 'text-faint']}
                  aria-hidden="true"
                />
                {group().title}
                <span class="figures font-normal text-faint">{group().advice.length}</span>
              </h3>
              <ul class="grid gap-3">
                <For each={group().advice} keyed={(advice) => advice.number}>
                  {(advice) => <Piece project={props.project} advice={advice()} />}
                </For>
              </ul>
            </section>
          )}
        </For>
      </div>
      <Show when={settled().length > 0}>
        <details class="group mt-12 border-t pt-5">
          <summary class="flex items-center gap-2 text-sm font-medium">
            <i
              class="icon-[lucide--chevron-right] size-4 text-faint transition-transform group-open:rotate-90"
              aria-hidden="true"
            />
            Settled
            <span class="figures font-normal text-faint">{settled().length}</span>
          </summary>
          <ul class="mt-3 divide-y">
            <For each={settled()} keyed={(advice) => advice.number}>
              {(advice) => <SettledPiece project={props.project} advice={advice()} />}
            </For>
          </ul>
        </details>
      </Show>
    </Show>
  )
}

/** Changes how far a piece is, with a way back. */
async function change(project: string, advice: Advice, state: AdviceState, said?: string) {
  const { number, state: before, note } = advice
  const send = async (input: AdviceChange) => {
    try {
      await put(projectPath(project, 'advice', number), input)
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await queryClient.invalidateQueries({ queryKey: ['advice', project] })
  }
  await send({ state, note: null })
  if (said) notify(said, () => void send({ state: before, note }))
}

const by = (who: string | null, via: string) => via || who || 'Somebody'

/** One piece of advice, with its number to name it by. */
function Piece(props: { project: string; advice: Advice }) {
  let item!: HTMLLIElement
  const location = useLocation()
  const isWanted = () => location().hash === `advice-${props.advice.number}`
  // Whoever comes from the map wants to see this one, wherever it is.
  onSettled(() => {
    if (isWanted()) item.scrollIntoView({ block: 'center' })
  })
  return (
    <li
      ref={(element) => (item = element)}
      id={`advice-${props.advice.number}`}
      class={[
        'panel grid grid-cols-[auto_1fr] gap-x-4 px-4 py-4 sm:gap-x-5 sm:px-5',
        { 'border-mark!': isWanted() },
      ]}
    >
      <p class="figures min-w-7 text-2xl font-semibold leading-7 text-muted">
        <span class="sr-only">Advice </span>
        {props.advice.number}
      </p>
      <div class="min-w-0">
        <h4 class="text-[1.0625rem] font-medium leading-7">{props.advice.title}</h4>
        <Prose
          class="mt-1.5"
          text={props.advice.body}
          project={props.project}
          mentions={props.advice.mentions}
        />
        <Places project={props.project} places={props.advice.places} />
        <Show when={props.advice.state === 'doing' || props.advice.note}>
          <p class="mt-3 flex items-baseline gap-2 text-sm">
            <Show when={props.advice.state === 'doing'}>
              <span
                class="size-2 shrink-0 rounded-full bg-mark motion-safe:animate-pulse"
                aria-hidden="true"
              />
              {by(...props.advice.updatedBy)} began {since(props.advice.updatedAt, now())}.
            </Show>
            <span class="text-muted">
              <Note project={props.project} advice={props.advice} />
            </span>
          </p>
        </Show>
        <div class="mt-4 flex flex-wrap items-center gap-x-2 gap-y-2.5">
          <Show when={props.advice.state === 'open'}>
            <Button
              variant="outline"
              size="sm"
              title="Copy this for your AI"
              onClick={() => void copy(sentence(props.advice.number))}
            >
              <i class="icon-[lucide--copy] size-3.5 text-faint" aria-hidden="true" />
              Look into advice {props.advice.number}
            </Button>
          </Show>
          <Show when={mayEdit()}>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void change(props.project, props.advice, 'done', 'Settled as done')}
            >
              Done
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void change(props.project, props.advice, 'dropped', 'Settled as not worth it')}
            >
              Not worth it
            </Button>
          </Show>
          <p class="ml-auto text-[0.8125rem] text-faint" title={formatInstant(props.advice.createdAt)}>
            {by(props.advice.who, props.advice.via)}, {since(props.advice.createdAt, now())}
          </p>
        </div>
      </div>
    </li>
  )
}

const Note = (props: { project: string; advice: Advice }) => (
  <Phrase text={props.advice.note} project={props.project} mentions={props.advice.mentions} />
)

/** What a piece is about, with a way to it on the map. */
function Places(props: { project: string; places: AdvicePlace[] }) {
  return (
    <Show when={props.places.length > 0}>
      <ul aria-label="On the map" class="mt-3 flex flex-wrap gap-1.5">
        <For each={props.places} keyed={(place) => place.key}>
          {(place) => (
            <li class="min-w-0">
              <Show
                when={place().title}
                fallback={
                  <span class="code text-faint" title="Not on the map any more">
                    {place().key}
                  </span>
                }
              >
                <Link
                  to="/$project"
                  params={{ project: props.project }}
                  search={{ at: place().key }}
                  title={place().key.replace(/^region:/, '')}
                  class="inline-flex max-w-full items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[0.8125rem] text-muted transition-colors hover:border-line-strong hover:text-foreground"
                >
                  <i class="icon-[lucide--map-pin] size-3 shrink-0" aria-hidden="true" />
                  <span class="truncate">{place().title}</span>
                </Link>
              </Show>
            </li>
          )}
        </For>
      </ul>
    </Show>
  )
}

/** What came out of a piece, in a line. */
function SettledPiece(props: { project: string; advice: Advice }) {
  const [deleting, setDeleting] = createSignal(false)
  const deletePiece = async () => {
    await remove(projectPath(props.project, 'advice', props.advice.number))
    await queryClient.invalidateQueries({ queryKey: ['advice', props.project] })
  }
  return (
    <li class="grid grid-cols-[auto_1fr] gap-x-4 py-3.5 text-sm sm:gap-x-5">
      <p class="figures min-w-7 text-faint">{props.advice.number}</p>
      <div class="min-w-0">
        <p class="font-medium">{props.advice.title}</p>
        <p class="mt-0.5 text-muted">
          {props.advice.state === 'done' ? 'Done' : 'Not worth it'}, {by(...props.advice.updatedBy)},{' '}
          {since(props.advice.updatedAt, now())}
          <Show when={props.advice.note}>
            {'. '}
            <span class="text-foreground">
              <Note project={props.project} advice={props.advice} />
            </span>
          </Show>
        </p>
        <Show when={mayEdit()}>
          <div class="-ml-3 mt-1 flex gap-0.5">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void change(props.project, props.advice, 'open')}
            >
              Open again
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setDeleting(true)}>
              Delete
            </Button>
          </div>
        </Show>
      </div>
      <Confirm
        open={deleting()}
        onOpenChange={setDeleting}
        title={`Delete advice ${props.advice.number}?`}
        message="It is gone for good, and an AI does not know any more that it was settled. It may bring it up again."
        action="Delete"
        onConfirm={deletePiece}
      />
    </li>
  )
}
