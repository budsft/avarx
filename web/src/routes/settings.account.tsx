import { createFileRoute } from '@tanstack/solid-router'
import { AccountSettings } from '~/features/settings/account'

export const Route = createFileRoute('/settings/account')({ component: AccountSettings })
