import { useNavigate } from '@tanstack/solid-router'
import { post } from '~/api/client'
import { queryClient } from '~/api/queries'
import type { Project, ProjectChange } from '~/api/types'
import { Dialog, DialogContent } from '~/components/ui/dialog'
import { ProjectForm } from '~/features/project/project-form'

export function AddProject(props: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const navigate = useNavigate()
  const add = async (input: ProjectChange) => {
    const project = await post<Project>('/projects', input)
    await queryClient.invalidateQueries({ queryKey: ['projects'] })
    props.onOpenChange(false)
    await navigate({ to: '/$project', params: { project: project.slug } })
  }
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent
        title="Add a project"
        description="Your AI also does this by itself when you ask it for a map."
      >
        <div class="px-6 pb-6 pt-5">
          <ProjectForm action="Add project" onSubmit={add} />
        </div>
      </DialogContent>
    </Dialog>
  )
}
