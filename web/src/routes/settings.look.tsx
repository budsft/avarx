import { createFileRoute } from '@tanstack/solid-router'
import { LookSettings } from '~/features/settings/look'

export const Route = createFileRoute('/settings/look')({ component: LookSettings })
