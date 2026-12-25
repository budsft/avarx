import { useNavigate } from '@tanstack/solid-router'
import { createSignal } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { queryClient } from '~/api/queries'
import type { Project, ProjectChange } from '~/api/types'
import { Button } from '~/components/ui/button'
import { Dialog, DialogContent } from '~/components/ui/dialog'
import { Field, Input } from '~/components/ui/field'

export function AddProject(props: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const navigate = useNavigate()
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    const text = (name: string) => String(form.get(name) ?? '')
    const input: ProjectChange = {
      name: text('name'),
      summary: text('summary'),
      repoUrl: text('repoUrl'),
    }
    setProblem('')
    try {
      const project = await post<Project>('/projects', input)
      await queryClient.invalidateQueries({ queryKey: ['projects'] })
      props.onOpenChange(false)
      await navigate({ to: '/$project', params: { project: project.slug } })
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent
        title="Add a project"
        description="Your AI also does this by itself when you ask it for a map."
      >
        <form class="grid gap-4 px-6 pb-6 pt-5" onSubmit={(event) => void submit(event)}>
          <Field label="Name">
            {({ id }) => <Input id={id} name="name" required maxlength={80} autocomplete="off" />}
          </Field>
          <Field label="In a sentence" hint="Optional.">
            {({ id, describedBy }) => (
              <Input
                id={id}
                aria-describedby={describedBy}
                name="summary"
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
                placeholder="https://github.com/you/project"
                autocomplete="off"
                spellcheck={false}
              />
            )}
          </Field>
          <Button type="submit" class="mt-1 justify-self-start">
            Add project
          </Button>
        </form>
      </DialogContent>
    </Dialog>
  )
}
