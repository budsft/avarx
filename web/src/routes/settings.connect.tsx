import { createFileRoute } from '@tanstack/solid-router'
import { tokensQuery } from '~/api/queries'
import { ConnectPage } from '~/features/connect/connect-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/settings/connect')({
  loader: () => {
    prefetch(tokensQuery())
  },
  component: ConnectPage,
})
