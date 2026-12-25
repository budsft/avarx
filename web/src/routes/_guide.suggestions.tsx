import { createFileRoute } from '@tanstack/solid-router'
import { suggestionsQuery } from '~/api/queries'
import { SuggestionsPage } from '~/features/guide/suggestions-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/_guide/suggestions')({
  loader: () => {
    prefetch(suggestionsQuery())
  },
  component: SuggestionsPage,
})
