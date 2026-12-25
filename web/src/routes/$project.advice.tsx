import { createFileRoute } from '@tanstack/solid-router'
import { adviceQuery } from '~/api/queries'
import { AdvicePage } from '~/features/advice/advice-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/advice')({
  loader: ({ params }) => {
    prefetch(adviceQuery(params.project))
  },
  component: AdvicePage,
})
