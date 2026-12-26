import { createFileRoute, redirect } from '@tanstack/solid-router'

/** The Varchive was called wiki once, and old links and bookmarks still say so. */
export const Route = createFileRoute('/$project/wiki/$')({
  beforeLoad: ({ params: { project, _splat: page } }) => {
    if (page) throw redirect({ to: '/$project/varchive/$page', params: { project, page }, replace: true })
    throw redirect({ to: '/$project/varchive', params: { project }, replace: true })
  },
})
