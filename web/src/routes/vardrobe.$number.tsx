import { createFileRoute } from '@tanstack/solid-router'
import { pieceQuery, vardrobeQuery } from '~/api/queries'
import { PiecePage } from '~/features/vardrobe/piece-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/vardrobe/$number')({
  loader: ({ params }) => {
    prefetch(pieceQuery(Number(params.number)))
    prefetch(vardrobeQuery())
  },
  component: PiecePage,
})
