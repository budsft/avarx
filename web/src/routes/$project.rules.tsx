import { createFileRoute } from '@tanstack/solid-router'
import { rulesQuery } from '~/api/queries'
import { ProjectRules } from '~/features/guide/rules'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/rules')({
  loader: ({ params }) => {
    prefetch(rulesQuery(params.project))
    prefetch(rulesQuery())
  },
  component: ProjectRules,
})
