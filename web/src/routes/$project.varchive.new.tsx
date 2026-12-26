import { createFileRoute } from '@tanstack/solid-router'
import { NewPage } from '~/features/varchive/page-editor'

export const Route = createFileRoute('/$project/varchive/new')({
  /** What the page is called in the link that led here. */
  validateSearch: (search: { title?: unknown }): { title?: string } =>
    typeof search.title === 'string' && search.title ? { title: search.title } : {},
  component: NewPage,
})
