import type { JSX } from '@solidjs/web'
import { useQuery } from '@tanstack/solid-query'
import { Link, useParams } from '@tanstack/solid-router'
import { Show } from 'solid-js'
import { get, put } from '~/api/client'
import { projectPath, projectQuery, queryClient, rulesQuery } from '~/api/queries'
import type { Rules } from '~/api/types'
import { Prose } from '~/components/prose'
import { Async, Empty, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { MarkdownField, Writing } from '~/components/writing'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { createDraft } from '~/lib/drafts'
import { mayEdit } from '~/lib/session'
import { useTitle } from '~/lib/title'

/** The rules that hold in every project. */
export function RulesPage() {
  useTitle(() => ['Rules'])
  return (
    <div class="grid gap-x-14 gap-y-10 lg:grid-cols-[minmax(0,1fr)_16rem]">
      <Async problem="The rules could not be loaded" fallback={<Skeleton class="h-64" />}>
        <RulesOf
          title="Rules for every project"
          empty="What should every AI know, whatever it works on? How you want commits written, what it must never do, how you like to be answered. The same as a global AGENTS.md."
        />
      </Async>
      <aside class="text-sm text-muted">
        <p>
          Every connected AI is told these rules when it begins to work, followed by those of the project.
        </p>
        <p class="mt-3">
          Claude Code can load them by itself at the start of each session.{' '}
          <Link
            to="/settings/connect"
            hash="rules"
            class="text-foreground underline decoration-line-strong underline-offset-4 hover:decoration-foreground"
          >
            Set it up
          </Link>
        </p>
        <p class="mt-3">An AI cannot change them. It can suggest a change, and you decide.</p>
      </aside>
    </div>
  )
}

/** The rules of one project, on its own page. */
export function ProjectRules() {
  const params = useParams({ from: '/$project' })
  const project = useQuery(() => projectQuery(params().project))
  useTitle(() => ['Rules', project.data.name])
  return (
    <Page class="max-w-[60rem]">
      <Async problem="The rules could not be loaded" fallback={<Skeleton class="h-64" />}>
        <RulesOf
          project={params().project}
          title="Rules for this project"
          empty="What does an AI have to know before it changes something here? Commands, conventions, what is easy to break. The same as an AGENTS.md in the repository, but private."
        />
        <General />
      </Async>
    </Page>
  )
}

/** What holds here as well, so that nobody writes it twice. */
function General() {
  const query = useQuery(() => rulesQuery())
  return (
    <Show when={query.data.body}>
      <details class="mt-12 border-t pt-5">
        <summary class="text-sm font-medium">Rules for every project hold here too</summary>
        <Prose text={query.data.body} class="mt-4 text-muted" />
        <Link
          to="/rules"
          class="mt-4 inline-block text-sm underline decoration-line-strong underline-offset-4 hover:decoration-foreground"
        >
          Change them
        </Link>
      </details>
    </Show>
  )
}

type RulesDraft = { body: string }

function RulesOf(props: { project?: string; title: string; empty: string }): JSX.Element {
  const query = useQuery(() => rulesQuery(props.project))
  const path = () => (props.project === undefined ? '/rules' : projectPath(props.project, 'rules'))
  const drafting = createDraft<RulesDraft>({
    save: async (text, updatedAt) => {
      await put(path(), { ...text, updatedAt })
      await queryClient.invalidateQueries({ queryKey: ['rules'] })
    },
    stored: async () => {
      const { body, updatedAt } = await get<Rules>(path())
      return { text: { body }, at: updatedAt }
    },
  })
  const edit = () => drafting.begin({ text: { body: query.data.body }, at: query.data.updatedAt })
  return (
    <section aria-label={props.title} class="min-w-0">
      <Show
        when={drafting.draft()}
        fallback={
          <Show
            when={query.data.body}
            fallback={
              <Empty title="No rules yet" message={props.empty}>
                <Show when={mayEdit()}>
                  <Button variant="outline" onClick={edit}>
                    Write rules
                  </Button>
                </Show>
              </Empty>
            }
          >
            <header class="mb-6 flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
              <h2 class="display text-2xl">{props.title}</h2>
              <div class="flex items-center gap-2">
                <Show when={query.data.updatedAt}>
                  {(at) => (
                    <p class="text-[0.8125rem] text-muted">
                      Changed {since(at(), now())}
                      {query.data.who ? ` by ${query.data.who}` : ''}
                    </p>
                  )}
                </Show>
                <Show when={mayEdit()}>
                  <Button variant="ghost" size="sm" onClick={edit}>
                    Edit
                  </Button>
                </Show>
              </div>
            </header>
            <Prose text={query.data.body} />
          </Show>
        }
      >
        {(draft) => (
          <Writing drafting={drafting} compare={({ body }) => body}>
            <MarkdownField
              label={props.title}
              value={draft().now.body}
              onInput={(body) => drafting.change({ body })}
              preview={() => <Prose text={draft().now.body} />}
            />
          </Writing>
        )}
      </Show>
    </section>
  )
}
