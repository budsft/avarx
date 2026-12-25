import { createFileRoute } from '@tanstack/solid-router'
import { NewPage } from '~/features/wiki/page-editor'

export const Route = createFileRoute('/$project/wiki/new')({
  /** What the page is called in the link that led here. */
  validateSearch: (search: { title?: unknown }): { title?: string } =>
    typeof search.title === 'string' && search.title ? { title: search.title } : {},
  component: NewPage,
})
