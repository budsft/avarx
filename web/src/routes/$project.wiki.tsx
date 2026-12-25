import { createFileRoute } from '@tanstack/solid-router'
import { wikiQuery } from '~/api/queries'
import { WikiLayout } from '~/features/wiki/wiki-layout'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/wiki')({
  loader: ({ params }) => {
    prefetch(wikiQuery(params.project))
  },
  component: WikiLayout,
})
