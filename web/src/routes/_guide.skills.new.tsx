import { createFileRoute } from '@tanstack/solid-router'
import { NewSkill } from '~/features/guide/skill-page'

export const Route = createFileRoute('/_guide/skills/new')({ component: NewSkill })
