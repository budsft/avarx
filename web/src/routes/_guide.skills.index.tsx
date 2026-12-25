import { createFileRoute } from '@tanstack/solid-router'
import { projectsQuery, skillsQuery } from '~/api/queries'
import { SkillsPage } from '~/features/guide/skills-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/_guide/skills/')({
  loader: () => {
    prefetch(skillsQuery())
    prefetch(projectsQuery())
  },
  component: SkillsPage,
})
