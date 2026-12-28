import { createFileRoute } from '@tanstack/solid-router'
import { varkeepQuery } from '~/api/queries'
import { VarkeepPage } from '~/features/varkeep/varkeep-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/varkeep')({
  loader: ({ params }) => {
    prefetch(varkeepQuery(params.project))
  },
  component: VarkeepPage,
})
