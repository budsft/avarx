import { createFileRoute } from '@tanstack/solid-router'
import { projectsQuery, reportQuery, routineQuery } from '~/api/queries'
import { RoutinePage } from '~/features/reports/routine-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/routines/$routine')({
  loader: ({ params }) => {
    prefetch(routineQuery(params.routine))
    prefetch(reportQuery(params.routine))
    prefetch(projectsQuery())
  },
  component: RoutinePage,
})
