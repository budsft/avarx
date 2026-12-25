import { createFileRoute } from '@tanstack/solid-router'
import { GuideLayout } from '~/features/guide/guide-layout'

export const Route = createFileRoute('/_guide')({ component: GuideLayout })
