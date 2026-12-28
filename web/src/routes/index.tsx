import { createFileRoute } from '@tanstack/solid-router'
import { activityQuery, openTasksQuery, projectsQuery, waitingQuery } from '~/api/queries'
import { HomePage } from '~/features/home/home-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/')({
  loader: () => {
    prefetch(projectsQuery())
    prefetch(activityQuery())
    prefetch(waitingQuery())
    prefetch(openTasksQuery())
  },
  component: HomePage,
})
