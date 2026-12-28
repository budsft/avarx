import { createFileRoute } from '@tanstack/solid-router'
import { Join } from '~/features/account/join'

export const Route = createFileRoute('/join')({ component: Join })
