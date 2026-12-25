import { createFileRoute } from '@tanstack/solid-router'
import { projectsQuery } from '~/api/queries'
import { NewRoutine } from '~/features/reports/routine-editor'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/routines/new')({
  loader: () => {
    prefetch(projectsQuery())
  },
  component: NewRoutine,
})
