import { useNavigate, useParams } from '@tanstack/solid-router'
import { Show } from 'solid-js'
import { post } from '~/api/client'
import { projectPath, queryClient } from '~/api/queries'
import type { PlanText } from '~/api/types'
import { Prose } from '~/components/prose'
import { Page } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Field, Input } from '~/components/ui/field'
import { SwitchRow } from '~/components/ui/switch'
import { MarkdownField, Writing } from '~/components/writing'
import { createDraft, type Drafting } from '~/lib/drafts'
import { useTitle } from '~/lib/title'

export type PlanDraft = Pick<PlanText, 'title' | 'body' | 'draft'>

const example = `What should be different afterwards, and why.

- [ ] One step
- [ ] Another one, as small as you like`

export function PlanEditor(props: {
  project: string
  drafting: Drafting<PlanDraft>
  text: PlanDraft
  /** Whether it is about a plan that is not there yet. */
  isNew?: boolean
  onClose?: () => void
}) {
  const addStep = () => {
    const body = props.text.body.trimEnd()
    const isList = /(^|\n)\s*[-*+] \[[ xX]\] [^\n]*$/.test(body)
    props.drafting.change({ body: `${body}${body ? (isList ? '\n' : '\n\n') : ''}- [ ] ` })
  }
  return (
    <Writing drafting={props.drafting} compare={({ body }) => body} onClose={props.onClose}>
      <Field label="What it is about" class="mb-5">
        {({ id }) => (
          <Input
            id={id}
            value={props.text.title}
            required
            maxlength={120}
            autocomplete="off"
            onInput={(event) => props.drafting.change({ title: event.currentTarget.value })}
          />
        )}
      </Field>
      <MarkdownField
        label="Plan"
        value={props.text.body}
        placeholder={example}
        hint={
          <>
            Lines that begin with <code class="code">- [ ]</code> are steps.
          </>
        }
        onInput={(body) => props.drafting.change({ body })}
        preview={() => <Prose text={props.text.body} project={props.project} />}
        actions={
          <Button variant="outline" size="sm" onClick={addStep}>
            Add a step
          </Button>
        }
      />
      <Show when={props.isNew}>
        <SwitchRow
          class="mt-3 max-w-xl"
          label="Still a draft"
          description="Your AI leaves it alone until you say that it is ready."
          checked={props.text.draft}
          onChange={(draft) => props.drafting.change({ draft })}
        />
      </Show>
    </Writing>
  )
}

export function NewPlan() {
  const params = useParams({ from: '/$project' })
  const navigate = useNavigate()
  useTitle(() => ['New plan'])
  const leave = (plan?: number) =>
    plan === undefined
      ? navigate({ to: '/$project/plans', params: { project: params().project } })
      : navigate({
          to: '/$project/plans/$plan',
          params: { project: params().project, plan: String(plan) },
        })
  const drafting = createDraft<PlanDraft, number>({
    initial: () => ({ title: '', body: '', draft: false }),
    save: (text) => post<number>(projectPath(params().project, 'plans'), text),
    saved: async (plan) => {
      await queryClient.invalidateQueries({ queryKey: ['plans', params().project] })
      await leave(plan)
    },
  })
  return (
    <Page class="max-w-[52rem]">
      <h2 class="display mb-6 text-2xl">New plan</h2>
      <Show when={drafting.draft()}>
        {(draft) => (
          <PlanEditor
            project={params().project}
            drafting={drafting}
            text={draft().now}
            isNew
            onClose={() => void leave()}
          />
        )}
      </Show>
    </Page>
  )
}
