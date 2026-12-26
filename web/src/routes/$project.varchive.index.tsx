import { createFileRoute } from '@tanstack/solid-router'
import { VarchiveContents } from '~/features/varchive/varchive-contents'

export const Route = createFileRoute('/$project/varchive/')({ component: VarchiveContents })
