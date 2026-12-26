import { useNavigate } from '@tanstack/solid-router'
import { createSignal, Show } from 'solid-js'
import { put, remove } from '~/api/client'
import { projectPath, queryClient } from '~/api/queries'
import type { Project, ProjectChange } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Button } from '~/components/ui/button'
import { Dialog, DialogContent } from '~/components/ui/dialog'
import { notify } from '~/lib/notify'
import { isOwner } from '~/lib/session'
import { ProjectForm } from './project-form'

/** Name, summary and repository, and the end of a project. */
export function ProjectDialog(props: {
  project: Project
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const navigate = useNavigate()
  const [deleting, setDeleting] = createSignal(false)
  const save = async (input: ProjectChange) => {
    await put(projectPath(props.project.slug), input)
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ['project', props.project.slug] }),
      queryClient.invalidateQueries({ queryKey: ['projects'] }),
    ])
    props.onOpenChange(false)
  }
  const deleteProject = async () => {
    const { name, slug } = props.project
    await remove(projectPath(slug))
    await navigate({ to: '/' })
    await queryClient.invalidateQueries({ queryKey: ['projects'] })
    notify(`${name} is deleted`)
  }
  return (
    <>
      <Dialog open={props.open} onOpenChange={props.onOpenChange}>
        <DialogContent title="Edit project">
          <div class="px-6 pb-6 pt-5">
            <ProjectForm project={props.project} action="Save" onSubmit={save} />
            <Show when={isOwner()}>
              <div class="mt-7 flex items-center justify-between gap-6 border-t pt-5">
                <p class="text-sm text-muted">
                  Deletes its map, Varchive, plans and rules. Your code is not touched.
                </p>
                <Button
                  variant="danger"
                  size="sm"
                  onClick={() => {
                    props.onOpenChange(false)
                    setDeleting(true)
                  }}
                >
                  Delete
                </Button>
              </div>
            </Show>
          </div>
        </DialogContent>
      </Dialog>
      <Confirm
        open={deleting()}
        onOpenChange={setDeleting}
        title={`Delete ${props.project.name}?`}
        message="Its map, Varchive, plans and rules will be gone for good. Nothing happens to your code."
        type={props.project.name}
        action="Delete project"
        onConfirm={deleteProject}
      />
    </>
  )
}
