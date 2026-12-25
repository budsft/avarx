import { createFileRoute } from '@tanstack/solid-router'
import { activityQuery, projectsQuery } from '~/api/queries'
import { HomePage } from '~/features/home/home-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/')({
  loader: () => {
    prefetch(projectsQuery())
    prefetch(activityQuery())
  },
  component: HomePage,
})
