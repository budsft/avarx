import { createFileRoute } from '@tanstack/solid-router'
import { reportsQuery, waitingQuery } from '~/api/queries'
import { ReportsPage } from '~/features/reports/reports-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/reports')({
  loader: () => {
    prefetch(reportsQuery())
    prefetch(waitingQuery())
  },
  component: ReportsPage,
})
