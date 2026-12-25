import { createFileRoute } from '@tanstack/solid-router'
import { planQuery } from '~/api/queries'
import { PlanPage } from '~/features/plans/plan-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/plans/$plan')({
  loader: ({ params }) => {
    prefetch(planQuery(params.project, Number(params.plan)))
  },
  component: PlanPage,
})
