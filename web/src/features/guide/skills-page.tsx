import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate } from '@tanstack/solid-router'
import { For, Show } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { projectsQuery, queryClient, skillsQuery } from '~/api/queries'
import type { SkillCard, SkillText } from '~/api/types'
import { Async, Skeleton } from '~/components/shell/page'
import { Button, buttonVariants } from '~/components/ui/button'
import { Group } from '~/features/settings/parts'
import { notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { filesOf } from './import'
import { useTitle } from '~/lib/title'

export function SkillsPage() {
  useTitle(() => ['Skills'])
  return (
    <Async problem="The skills could not be loaded" fallback={<Skeleton class="h-64" />}>
      <Skills />
    </Async>
  )
}

function Skills() {
  const query = useQuery(() => skillsQuery())
  const own = () => query.data.filter(({ builtIn }) => !builtIn)
  return (
    <>
      <Group
        title="Yours"
        description="Instructions for a kind of work, which an AI reads when it needs them. Written once here, and there for every program that is connected."
      >
        <Show when={own().length > 0} fallback={<p class="text-muted">None yet.</p>}>
          <List skills={own()} />
        </Show>
        <Show when={mayEdit()}>
          <div class="mt-6 flex flex-wrap gap-2.5">
            <Link to="/skills/new" class={buttonVariants({ variant: 'outline', size: 'sm' })}>
              New skill
            </Link>
            <ImportFolder />
          </div>
        </Show>
      </Group>
      <Group title="Part of Avarx" description="These say how an AI fills in what you read here.">
        <List skills={query.data.filter(({ builtIn }) => builtIn)} />
      </Group>
    </>
  )
}

function List(props: { skills: SkillCard[] }) {
  const projects = useQuery(() => projectsQuery())
  const nameOf = (slug: string) => projects.data.find((project) => project.slug === slug)?.name ?? slug
  return (
    <ul class="-my-3.5 divide-y">
      <For each={props.skills} keyed={(skill) => skill.name}>
        {(skill) => (
          <li class="group relative py-3.5">
            <h3 class="flex flex-wrap items-baseline gap-x-3">
              <Link
                to="/skills/$skill"
                params={{ skill: skill().name }}
                class="code text-[0.9375rem] font-medium outline-none after:absolute after:inset-0 group-hover:underline group-hover:decoration-line-strong group-hover:underline-offset-4"
              >
                {skill().name}
              </Link>
              <Show when={skill().project}>
                {(slug) => <span class="text-[0.8125rem] text-muted">only for {nameOf(slug())}</span>}
              </Show>
              <Show when={!skill().enabled}>
                <span class="text-[0.8125rem] text-warn">switched off</span>
              </Show>
            </h3>
            <p class="mt-1 line-clamp-2 text-sm text-muted">{skill().description}</p>
          </li>
        )}
      </For>
    </ul>
  )
}

/** Takes over a skill that exists as a folder on this computer. */
function ImportFolder() {
  const navigate = useNavigate()
  let field!: HTMLInputElement
  const take = async () => {
    try {
      const files = await filesOf([...(field.files ?? [])])
      const text: SkillText = { project: null, enabled: true, files, updatedAt: null }
      const skill = await post<string>('/skills', text)
      await queryClient.invalidateQueries({ queryKey: ['skills'] })
      await navigate({ to: '/skills/$skill', params: { skill } })
    } catch (error) {
      notifyError(errorMessage(error))
    }
    field.value = ''
  }
  return (
    <>
      <input
        ref={(element) => {
          field = element
          field.webkitdirectory = true
        }}
        type="file"
        class="hidden"
        tabindex="-1"
        aria-label="Folder of a skill"
        onChange={() => void take()}
      />
      <Button variant="ghost" size="sm" onClick={() => field.click()}>
        Import a folder
      </Button>
    </>
  )
}
