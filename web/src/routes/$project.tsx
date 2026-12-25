import { createFileRoute } from '@tanstack/solid-router'
import { projectQuery } from '~/api/queries'
import { ProjectLayout } from '~/features/project/project-layout'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project')({
  loader: ({ params }) => {
    prefetch(projectQuery(params.project))
  },
  component: ProjectLayout,
})
