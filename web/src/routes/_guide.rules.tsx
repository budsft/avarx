import { createFileRoute } from '@tanstack/solid-router'
import { rulesQuery } from '~/api/queries'
import { RulesPage } from '~/features/guide/rules'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/_guide/rules')({
  loader: () => {
    prefetch(rulesQuery())
  },
  component: RulesPage,
})
