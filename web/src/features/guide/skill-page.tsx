import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useParams } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { get, post, put, remove } from '~/api/client'
import { projectsQuery, queryClient, skillQuery } from '~/api/queries'
import type { SkillFile, SkillText } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Prose } from '~/components/prose'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Copyable } from '~/components/ui/copyable'
import { Field, Input, Textarea } from '~/components/ui/field'
import { Select } from '~/components/ui/select'
import { SwitchRow } from '~/components/ui/switch'
import { Writing } from '~/components/writing'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { createDraft, type Drafting } from '~/lib/drafts'
import { notify } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { useTitle } from '~/lib/title'

type SkillDraft = Omit<SkillText, 'updatedAt'>

const template = `---
name: my-skill
description: What it does, and when to use it. An AI decides by this sentence alone.
---

# What to do

1. The first step.
`

const BackLink = () => (
  <Link to="/skills" class="mb-5 inline-flex items-center gap-1.5 text-sm text-muted hover:text-foreground">
    <i class="icon-[lucide--arrow-left] size-4" aria-hidden="true" />
    All skills
  </Link>
)

export function NewSkill() {
  useTitle(() => ['New skill'])
  const navigate = useNavigate()
  const drafting = createDraft<SkillDraft, string>({
    initial: () => ({ project: null, enabled: true, files: [{ path: 'SKILL.md', content: template }] }),
    save: (text) => post<string>('/skills', { ...text, updatedAt: null }),
    saved: async (skill) => {
      await queryClient.invalidateQueries({ queryKey: ['skills'] })
      await navigate({ to: '/skills/$skill', params: { skill } })
    },
  })
  return (
    <>
      <BackLink />
      <h2 class="display mb-6 text-2xl">New skill</h2>
      <Show when={drafting.draft()}>
        {(draft) => (
          <SkillEditor
            drafting={drafting}
            text={draft().now}
            onClose={() => void navigate({ to: '/skills' })}
          />
        )}
      </Show>
    </>
  )
}

export function SkillPage() {
  const params = useParams({ from: '/_guide/skills/$skill' })
  useTitle(() => [params().skill, 'Skills'])
  return (
    <>
      <BackLink />
      <Async problem="This skill could not be opened" fallback={<Skeleton class="h-80" />}>
        <Opened name={params().skill} />
      </Async>
    </>
  )
}

function Opened(props: { name: string }) {
  const query = useQuery(() => skillQuery(props.name))
  const navigate = useNavigate()
  const [deleting, setDeleting] = createSignal(false)
  const path = () => `/skills/${encodeURIComponent(props.name)}`
  const written = ({ project, enabled, files, updatedAt }: SkillText) => ({
    text: { project, enabled, files },
    at: updatedAt,
  })
  const drafting = createDraft<SkillDraft, string>({
    save: (text, updatedAt) => put<string>(path(), { ...text, updatedAt }),
    saved: async (skill) => {
      if (skill !== props.name) await navigate({ to: '/skills/$skill', params: { skill }, replace: true })
      await queryClient.invalidateQueries({ queryKey: ['skills'] })
    },
    stored: async () => written(await get<SkillText>(path())),
  })
  const builtIn = () => query.data.updatedAt === null
  const deleteSkill = async () => {
    const { name } = props
    await remove(path())
    await navigate({ to: '/skills' })
    await queryClient.invalidateQueries({ queryKey: ['skills'] })
    notify(`The skill ${name} is deleted`)
  }
  return (
    <Show
      when={drafting.draft()}
      fallback={
        <article class="max-w-[46rem]">
          <header class="mb-7">
            <h2 class="code text-2xl font-medium">{props.name}</h2>
            <div class="mt-2 flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
              <p class="text-[0.8125rem] text-muted">
                <Show when={query.data.updatedAt} fallback="Part of Avarx">
                  {(at) => (
                    <>
                      Changed {since(at(), now())}
                      {query.data.enabled ? '' : ', switched off'}
                      {query.data.project ? `, only for ${query.data.project}` : ''}
                    </>
                  )}
                </Show>
              </p>
              <Show when={!builtIn() && mayEdit()}>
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
          <For each={query.data.files} keyed={(file) => file.path}>
            {(file) => <FileText file={file()} />}
          </For>
          <Confirm
            open={deleting()}
            onOpenChange={setDeleting}
            title="Delete this skill?"
            message={`No AI can use ${props.name} any more, and its text will be gone for good.`}
            action="Delete skill"
            onConfirm={deleteSkill}
          />
        </article>
      }
    >
      {(draft) => <SkillEditor drafting={drafting} text={draft().now} />}
    </Show>
  )
}

/** The head of a SKILL.md says when to use it, and the rest what to do. */
function FileText(props: { file: SkillFile }) {
  const parts = createMemo(() => {
    const [, head = '', body = props.file.content] =
      /^---\n([\s\S]*?)\n---\n?([\s\S]*)$/.exec(props.file.content) ?? []
    return { description: /^description:\s*(.*)$/m.exec(head)?.[1] ?? '', body }
  })
  return (
    <Show
      when={props.file.path.endsWith('.md')}
      fallback={
        <section class="mt-10">
          <h3 class="code mb-2 text-muted">{props.file.path}</h3>
          <Copyable text={props.file.content} label={props.file.path} />
        </section>
      }
    >
      <section class="not-first-of-type:mt-10">
        <Show when={props.file.path !== 'SKILL.md'}>
          <h3 class="code mb-3 border-t pt-6 text-muted">{props.file.path}</h3>
        </Show>
        <Show when={parts().description}>
          <p class="mb-6 text-[1.0625rem] text-muted">
            {parts().description.replace(/^(["'])(.*)\1$/, '$2')}
          </p>
        </Show>
        <Prose text={parts().body} />
      </section>
    </Show>
  )
}

function SkillEditor(props: { drafting: Drafting<SkillDraft>; text: SkillDraft; onClose?: () => void }) {
  const projects = useQuery(() => projectsQuery())
  const [open, setOpen] = createSignal(0)
  const file = () => props.text.files[Math.min(open(), props.text.files.length - 1)]!
  const changeFile = (part: Partial<SkillFile>) =>
    props.drafting.change({
      files: props.text.files.map((other) => (other === file() ? { ...other, ...part } : other)),
    })
  const addFile = () => {
    const taken = new Set(props.text.files.map(({ path }) => path))
    let path = 'notes.md'
    for (let number = 2; taken.has(path); number += 1) path = `notes-${number}.md`
    setOpen(props.text.files.length)
    props.drafting.change({ files: [...props.text.files, { path, content: '' }] })
  }
  const dropFile = () => {
    const gone = file()
    setOpen(0)
    props.drafting.change({ files: props.text.files.filter((other) => other !== gone) })
  }
  const everywhere = { value: '', label: 'All projects' }
  return (
    <Writing
      drafting={props.drafting}
      compare={({ files }) => files.map(({ path, content }) => `${path}\n\n${content}`).join('\n\n')}
      onClose={props.onClose}
    >
      <div class="grid gap-6 lg:grid-cols-[13rem_1fr]">
        <div>
          <ul class="-mx-2.5 grid gap-0.5" aria-label="Files">
            <For each={props.text.files} keyed={false}>
              {(entry, index) => (
                <li>
                  <button
                    type="button"
                    aria-current={index === open() ? 'true' : undefined}
                    class="code w-full truncate rounded-md px-2.5 py-1.5 text-left text-muted transition-colors hover:bg-wash hover:text-foreground aria-[current]:bg-wash-strong aria-[current]:text-foreground"
                    onClick={() => setOpen(index)}
                  >
                    {entry().path}
                  </button>
                </li>
              )}
            </For>
          </ul>
          <Button variant="ghost" size="sm" class="-ml-2.5 mt-2" onClick={addFile}>
            Add a file
          </Button>
          <div class="mt-6">
            <p class="mb-1.5 text-sm font-medium">Used in</p>
            <Select
              label="Used in"
              value={props.text.project ?? ''}
              options={[everywhere, ...projects.data.map(({ slug, name }) => ({ value: slug, label: name }))]}
              onChange={(project) => props.drafting.change({ project: project || null })}
            />
          </div>
          <SwitchRow
            class="mt-3"
            label="Switched on"
            checked={props.text.enabled}
            onChange={(enabled) => props.drafting.change({ enabled })}
          />
        </div>
        <div class="min-w-0">
          <Show
            when={file().path !== 'SKILL.md'}
            fallback={
              <p class="mb-3 text-[0.8125rem] text-muted">
                The head between the two lines of <code class="code">---</code> has its name, and says when an
                AI should use it.
              </p>
            }
          >
            <div class="mb-3 flex items-end gap-3">
              <Field label="File name" class="flex-1">
                {({ id }) => (
                  <Input
                    id={id}
                    class="code h-9"
                    value={file().path}
                    required
                    autocomplete="off"
                    spellcheck={false}
                    onInput={(event) => changeFile({ path: event.currentTarget.value })}
                  />
                )}
              </Field>
              <Button variant="ghost" size="sm" class="mb-1.5" onClick={dropFile}>
                Remove
              </Button>
            </div>
          </Show>
          <Textarea
            aria-label={`Text of ${file().path}`}
            value={file().content}
            class="field-sizing-content min-h-[26rem] font-mono text-[0.8125rem]"
            onInput={(event) => changeFile({ content: event.currentTarget.value })}
          />
        </div>
      </div>
    </Writing>
  )
}
