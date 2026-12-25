import type { FetchQueryOptions, QueryKey } from '@tanstack/solid-query'
import { queryClient } from '~/api/queries'
import { bootstrap } from './session'

/**
 * Asks for what a page needs while it is still being opened. Signed out, the
 * page shows the sign-in form instead.
 */
export function prefetch<Data, Key extends QueryKey>(options: FetchQueryOptions<Data, Error, Data, Key>) {
  if (bootstrap()?.account.state === 'signed-in') void queryClient.prefetchQuery(options)
}
