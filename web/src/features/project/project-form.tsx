import { createSignal } from 'solid-js'
import { errorMessage } from '~/api/client'
import type { ProjectChange } from '~/api/types'
import { Button } from '~/components/ui/button'
import { Field, Input } from '~/components/ui/field'

/** What a person says about a project, when they add or change it. */
export function ProjectForm(props: {
  project?: ProjectChange
  action: string
  onSubmit: (input: ProjectChange) => Promise<void>
}) {
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const text = (name: string) => String(form.get(name) ?? '')
    setProblem('')
    try {
      await props.onSubmit({ name: text('name'), summary: text('summary'), repoUrl: text('repoUrl') })
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <form class="grid gap-4" onSubmit={(event) => void submit(event)}>
      <Field label="Name">
        {({ id }) => (
          <Input
            id={id}
            name="name"
            defaultValue={props.project?.name}
            required
            maxlength={80}
            autocomplete="off"
          />
        )}
      </Field>
      <Field label="In a sentence" hint="Optional.">
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="summary"
            defaultValue={props.project?.summary}
            maxlength={600}
            autocomplete="off"
          />
        )}
      </Field>
      <Field label="Repository" hint="Optional. Your AI recognises the project by it." error={problem()}>
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="repoUrl"
            defaultValue={props.project?.repoUrl}
            placeholder="https://github.com/you/project"
            autocomplete="off"
            spellcheck={false}
          />
        )}
      </Field>
      <Button type="submit" class="mt-1 justify-self-start">
        {props.action}
      </Button>
    </form>
  )
}
