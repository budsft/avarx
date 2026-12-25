import { useQuery } from '@tanstack/solid-query'
import { useNavigate } from '@tanstack/solid-router'
import { For, Show } from 'solid-js'
import { post } from '~/api/client'
import { projectsQuery, queryClient } from '~/api/queries'
import type { RoutineText } from '~/api/types'
import { Prose } from '~/components/prose'
import { Async, Page } from '~/components/shell/page'
import { Choice } from '~/components/ui/choice'
import { Field, Input } from '~/components/ui/field'
import { SwitchRow } from '~/components/ui/switch'
import { MarkdownField, Writing } from '~/components/writing'
import { createDraft, type Drafting } from '~/lib/drafts'
import { everyOptions } from './states'
import { templates } from './templates'
import { useTitle } from '~/lib/title'

export type RoutineDraft = Omit<RoutineText, 'updatedAt'>

export function RoutineEditor(props: {
  drafting: Drafting<RoutineDraft>
  text: RoutineDraft
  onClose?: () => void
}) {
  return (
    <Writing drafting={props.drafting} compare={({ body }) => body} onClose={props.onClose}>
      <Field label="Name" class="mb-5">
        {({ id }) => (
          <Input
            id={id}
            value={props.text.name}
            required
            maxlength={80}
            autocomplete="off"
            onInput={(event) => props.drafting.change({ name: event.currentTarget.value })}
          />
        )}
      </Field>
      <MarkdownField
        label="What to do in each project"
        value={props.text.body}
        placeholder="Say what your AI should look for, what it may change, and what it should leave to you."
        onInput={(body) => props.drafting.change({ body })}
        preview={() => <Prose text={props.text.body} />}
      />
      <div class="mt-6 grid gap-6">
        <div>
          <p class="mb-1.5 text-sm font-medium">How often</p>
          <Choice
            label="How often"
            value={props.text.every}
            options={everyOptions}
            onChange={(every) => props.drafting.change({ every })}
          />
          <p class="mt-2 text-[0.8125rem] text-muted">
            It is marked as due then. Your AI begins when you ask for it.
          </p>
        </div>
        <Async problem="The projects could not be loaded">
          <Projects
            chosen={props.text.projects}
            onChange={(projects) => props.drafting.change({ projects })}
          />
        </Async>
      </div>
      <SwitchRow
        class="mt-3 max-w-xl"
        label="Switched on"
        checked={props.text.enabled}
        onChange={(enabled) => props.drafting.change({ enabled })}
      />
    </Writing>
  )
}

function Projects(props: { chosen: string[] | null; onChange: (chosen: string[] | null) => void }) {
  const query = useQuery(() => projectsQuery())
  const toggle = (slug: string, isIn: boolean) => {
    const others = (props.chosen ?? []).filter((other) => other !== slug)
    props.onChange(isIn ? [...others, slug] : others)
  }
  return (
    <div>
      <p class="mb-1.5 text-sm font-medium">Where</p>
      <Choice
        label="Where"
        value={props.chosen === null ? 'all' : 'some'}
        options={[
          { value: 'all', label: 'All projects' },
          { value: 'some', label: 'Only some' },
        ]}
        onChange={(value) => props.onChange(value === 'all' ? null : [])}
      />
      <Show when={props.chosen} fallback={<p class="mt-2 text-[0.8125rem] text-muted">New ones too.</p>}>
        {(chosen) => (
          <ul class="mt-3 grid max-h-64 gap-1 overflow-y-auto text-sm">
            <For each={query.data} keyed={(project) => project.slug}>
              {(project) => (
                <li>
                  <label class="flex cursor-pointer items-center gap-2.5 rounded-sm px-1.5 py-1 hover:bg-wash">
                    <input
                      type="checkbox"
                      class="size-4 accent-(--primary)"
                      checked={chosen().includes(project().slug)}
                      onChange={(event) => toggle(project().slug, event.currentTarget.checked)}
                    />
                    {project().name}
                  </label>
                </li>
              )}
            </For>
          </ul>
        )}
      </Show>
    </div>
  )
}

export function NewRoutine() {
  useTitle(() => ['New routine'])
  const navigate = useNavigate()
  const drafting = createDraft<RoutineDraft, string>({
    initial: () => ({ name: '', body: '', every: 'day', enabled: true, projects: null }),
    save: (text) => post<string>('/routines', { ...text, updatedAt: null }),
    saved: async (routine) => {
      await queryClient.invalidateQueries({ queryKey: ['reports'] })
      await navigate({ to: '/routines/$routine', params: { routine } })
    },
  })
  return (
    <Page class="max-w-[52rem]">
      <h1 class="display mb-6 text-[1.75rem]">New routine</h1>
      <Show when={drafting.draft()}>
        {(draft) => (
          <>
            <Show when={!draft().now.name && !draft().now.body}>
              <section aria-label="Begin with one of these" class="mb-8">
                <ul class="grid gap-3 sm:grid-cols-2">
                  <For each={templates}>
                    {({ name, about, every, body }) => (
                      <li>
                        <button
                          type="button"
                          class="panel flex h-full w-full flex-col px-4 py-3 text-left transition-colors hover:border-line-strong"
                          onClick={() => drafting.change({ name, every, body })}
                        >
                          <span class="font-medium">{name}</span>
                          <span class="mt-0.5 text-sm text-muted">{about}</span>
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
                <p class="mt-3 text-[0.8125rem] text-muted">Begin with one of these, or write your own.</p>
              </section>
            </Show>
            <RoutineEditor
              drafting={drafting}
              text={draft().now}
              onClose={() => void navigate({ to: '/reports' })}
            />
          </>
        )}
      </Show>
    </Page>
  )
}
