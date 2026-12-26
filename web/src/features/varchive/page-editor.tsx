import { useNavigate, useParams, useSearch } from '@tanstack/solid-router'
import { Show } from 'solid-js'
import { post } from '~/api/client'
import { projectPath, queryClient } from '~/api/queries'
import type { PageText } from '~/api/types'
import { Prose } from '~/components/prose'
import { Field, Input } from '~/components/ui/field'
import { SwitchRow } from '~/components/ui/switch'
import { MarkdownField, Writing } from '~/components/writing'
import { createDraft, type Drafting } from '~/lib/drafts'
import { useTitle } from '~/lib/title'

export type PageDraft = Omit<PageText, 'updatedAt'>

/** Everything that can be written on a page, for new ones and old ones. */
export function PageEditor(props: {
  project: string
  drafting: Drafting<PageDraft>
  text: PageDraft
  onClose?: () => void
}) {
  return (
    <Writing drafting={props.drafting} compare={({ body }) => body} onClose={props.onClose}>
      <Field label="Title" class="mb-5">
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
        label="Text"
        value={props.text.body}
        hint={
          <>
            <code class="code">[[Page]]</code> leads to a page, <code class="code">@src/file.ts</code> to the
            map.
          </>
        }
        onInput={(body) => props.drafting.change({ body })}
        preview={() => <Prose text={props.text.body} project={props.project} />}
      />
      <SwitchRow
        class="mt-3 max-w-xl"
        label="Sensitive"
        description="AIs do not see this page, unless you have allowed it for their token."
        checked={props.text.sensitive}
        onChange={(sensitive) => props.drafting.change({ sensitive })}
      />
    </Writing>
  )
}

export function NewPage() {
  const params = useParams({ from: '/$project/varchive' })
  const search = useSearch({ from: '/$project/varchive/new' })
  const navigate = useNavigate()
  useTitle(() => ['New page'])
  const leave = (page?: string) =>
    page === undefined
      ? navigate({ to: '/$project/varchive', params: { project: params().project } })
      : navigate({ to: '/$project/varchive/$page', params: { project: params().project, page } })
  const drafting = createDraft<PageDraft, string>({
    initial: () => ({ title: search().title ?? '', body: '', sensitive: false }),
    save: (text) => post<string>(projectPath(params().project, 'varchive'), text),
    saved: async (page) => {
      await queryClient.invalidateQueries({ queryKey: ['varchive', params().project] })
      await leave(page)
    },
  })
  return (
    <Show when={drafting.draft()}>
      {(draft) => (
        <PageEditor
          project={params().project}
          drafting={drafting}
          text={draft().now}
          onClose={() => void leave()}
        />
      )}
    </Show>
  )
}
