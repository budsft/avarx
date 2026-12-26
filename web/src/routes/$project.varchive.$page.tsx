import { createFileRoute } from '@tanstack/solid-router'
import { varchivePageQuery } from '~/api/queries'
import { VarchivePageView } from '~/features/varchive/page-view'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/varchive/$page')({
  loader: ({ params }) => {
    prefetch(varchivePageQuery(params.project, params.page))
  },
  component: VarchivePageView,
})
