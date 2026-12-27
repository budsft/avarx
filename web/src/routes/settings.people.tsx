import { createFileRoute } from '@tanstack/solid-router'
import { peopleQuery } from '~/api/queries'
import { PeopleSettings } from '~/features/settings/people'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/settings/people')({
  loader: () => {
    prefetch(peopleQuery())
  },
  component: PeopleSettings,
})
