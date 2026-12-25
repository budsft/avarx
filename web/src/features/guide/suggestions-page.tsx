import { useQuery } from '@tanstack/solid-query'
import { Link } from '@tanstack/solid-router'
import { createSignal, For, Show } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { queryClient, suggestionsQuery } from '~/api/queries'
import type { Suggestion } from '~/api/types'
import { Diff } from '~/components/diff'
import { Async, Empty, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Textarea } from '~/components/ui/field'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { useTitle } from '~/lib/title'

export function SuggestionsPage() {
  useTitle(() => ['Suggestions'])
  return (
    <Async problem="The suggestions could not be loaded" fallback={<Skeleton class="h-64" />}>
      <Suggestions />
    </Async>
  )
}

function Suggestions() {
  const query = useQuery(() => suggestionsQuery())
  return (
    <Show
      when={query.data.length > 0}
      fallback={
        <Empty
          title="Nothing to decide"
          message="When an AI wants to change a rule, a skill, a plan or a routine, it suggests the new text here. Nothing changes before you agree."
        />
      }
    >
      <ul class="grid gap-6">
        <For each={query.data} keyed={(suggestion) => suggestion.id}>
          {(suggestion) => <Entry suggestion={suggestion()} />}
        </For>
      </ul>
    </Show>
  )
}

function Entry(props: { suggestion: Suggestion }) {
  const [corrected, setCorrected] = createSignal<string | null>(null)
  const [busy, setBusy] = createSignal(false)
  const body = () => corrected() ?? props.suggestion.body
  const decide = async (path: string, input: object, done: string) => {
    setBusy(true)
    try {
      await post(`/suggestions/${props.suggestion.id}/${path}`, input)
      notify(done)
    } catch (error) {
      notifyError(errorMessage(error))
    }
    setBusy(false)
    await queryClient.invalidateQueries({ queryKey: ['suggestions'] })
  }
  return (
    <li class="panel px-5 py-5 sm:px-6">
      <header class="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
        <h2 class="display text-lg">
          <Subject suggestion={props.suggestion} />
        </h2>
        <p class="text-[0.8125rem] text-muted">
          {props.suggestion.via || props.suggestion.who}
          <Show when={props.suggestion.project}>{(project) => ` in ${project()[1]}`}</Show>
          {`, ${since(props.suggestion.createdAt, now())}`}
        </p>
      </header>
      <p class="mt-1.5 max-w-prose">{props.suggestion.reason}</p>
      <Show when={props.suggestion.isOld}>
        <p class="mt-3 flex max-w-prose gap-2 text-sm text-muted">
          <span class="mt-2 size-1.5 shrink-0 rounded-full bg-mark" aria-hidden="true" />
          The text has been changed since. This is what accepting would change now.
        </p>
      </Show>
      <Show
        when={corrected() === null}
        fallback={
          <Textarea
            aria-label="Text to accept"
            value={body()}
            class="field-sizing-content mt-4 min-h-48 font-mono text-[0.8125rem]"
            onInput={(event) => setCorrected(event.currentTarget.value)}
          />
        }
      >
        <Diff before={props.suggestion.current} after={body()} class="mt-4 max-h-[32rem] text-[0.8125rem]" />
      </Show>
      <Show when={mayEdit()}>
        <div class="mt-4 flex flex-wrap gap-2.5">
          <Button
            size="sm"
            disabled={busy()}
            onClick={() =>
              void decide('accept', { body: body() }, 'Accepted. Every AI works with it from now on.')
            }
          >
            Accept
          </Button>
          <Show
            when={corrected() === null}
            fallback={
              <Button variant="outline" size="sm" onClick={() => setCorrected(null)}>
                Undo my changes
              </Button>
            }
          >
            <Button variant="outline" size="sm" onClick={() => setCorrected(props.suggestion.body)}>
              Correct it first
            </Button>
          </Show>
          <Button
            variant="ghost"
            size="sm"
            disabled={busy()}
            onClick={() => void decide('decline', {}, 'Declined')}
          >
            Decline
          </Button>
        </div>
      </Show>
    </li>
  )
}

/** What it is about, with a way to the present text. */
function Subject(props: { suggestion: Suggestion }) {
  const link = 'hover:underline hover:decoration-line-strong hover:underline-offset-4'
  const project = () => props.suggestion.project?.[0]
  return (
    <>
      <Show when={props.suggestion.target === 'rules'}>
        <Show
          when={project()}
          fallback={
            <Link to="/rules" class={link}>
              {props.suggestion.title}
            </Link>
          }
        >
          {(slug) => (
            <Link to="/$project/rules" params={{ project: slug() }} class={link}>
              {props.suggestion.title}
            </Link>
          )}
        </Show>
      </Show>
      <Show when={props.suggestion.target === 'skill'}>
        <Show when={props.suggestion.which} fallback={`New skill: ${props.suggestion.title}`}>
          {(skill) => (
            <Link to="/skills/$skill" params={{ skill: skill() }} class={link}>
              Skill: {props.suggestion.title}
            </Link>
          )}
        </Show>
      </Show>
      <Show when={props.suggestion.target === 'routine'}>
        <Show when={props.suggestion.which} fallback={`New routine: ${props.suggestion.title}`}>
          {(routine) => (
            <Link to="/routines/$routine" params={{ routine: routine() }} class={link}>
              Routine: {props.suggestion.title}
            </Link>
          )}
        </Show>
      </Show>
      <Show when={props.suggestion.target === 'plan'}>
        <Show when={props.suggestion.which} fallback={`New plan: ${props.suggestion.title}`}>
          {(plan) => (
            <Link to="/$project/plans/$plan" params={{ project: project()!, plan: plan() }} class={link}>
              Plan: {props.suggestion.title}
            </Link>
          )}
        </Show>
      </Show>
    </>
  )
}
