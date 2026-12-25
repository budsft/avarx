import { createFileRoute } from '@tanstack/solid-router'
import { plansQuery } from '~/api/queries'
import { PlansPage } from '~/features/plans/plans-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/plans/')({
  loader: ({ params }) => {
    prefetch(plansQuery(params.project))
  },
  component: PlansPage,
})
