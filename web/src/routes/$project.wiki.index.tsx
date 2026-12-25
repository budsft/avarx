import { createFileRoute } from '@tanstack/solid-router'
import { WikiContents } from '~/features/wiki/wiki-contents'

export const Route = createFileRoute('/$project/wiki/')({ component: WikiContents })
