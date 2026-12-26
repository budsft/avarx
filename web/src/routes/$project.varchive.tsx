import { createFileRoute } from '@tanstack/solid-router'
import { varchiveQuery } from '~/api/queries'
import { VarchiveLayout } from '~/features/varchive/varchive-layout'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/varchive')({
  loader: ({ params }) => {
    prefetch(varchiveQuery(params.project))
  },
  component: VarchiveLayout,
})
