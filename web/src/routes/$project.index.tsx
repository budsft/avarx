import { createFileRoute } from '@tanstack/solid-router'
import { adviceQuery, mapQuery } from '~/api/queries'
import { MapPage } from '~/features/map/map-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/$project/')({
  /** What is looked at, such as `src/db.rs#Db::open` or `region:sign-in`. */
  validateSearch: (search: { at?: unknown }): { at?: string } =>
    typeof search.at === 'string' && search.at ? { at: search.at } : {},
  loader: ({ params }) => {
    prefetch(mapQuery(params.project))
    prefetch(adviceQuery(params.project))
  },
  component: MapPage,
})
