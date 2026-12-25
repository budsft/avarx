import { createFileRoute } from '@tanstack/solid-router'
import { wikiPageQuery } from '~/api/queries'
import { WikiPageView } from '~/features/wiki/page-view'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/wiki/$page')({
  loader: ({ params }) => {
    prefetch(wikiPageQuery(params.project, params.page))
  },
  component: WikiPageView,
})
