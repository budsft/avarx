import { createFileRoute } from '@tanstack/solid-router'
import { vardrobeQuery } from '~/api/queries'
import type { Wanted } from '~/features/vardrobe/find'
import { kinds } from '~/features/vardrobe/kinds'
import { VardrobePage } from '~/features/vardrobe/vardrobe-page'
import { prefetch } from '~/lib/prefetch'

const text = (value: unknown) => (value === undefined || value === '' ? undefined : String(value))

export const Route = createFileRoute('/vardrobe/')({
  validateSearch: (search: { [Key in keyof Wanted]?: unknown }): Wanted => ({
    kind: kinds.find(({ kind }) => kind === search.kind)?.kind,
    tag: text(search.tag),
    project: text(search.project),
    find: text(search.find),
  }),
  loader: () => {
    prefetch(vardrobeQuery())
  },
  component: VardrobePage,
})
