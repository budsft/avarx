import { createFileRoute } from '@tanstack/solid-router'
import { skillQuery } from '~/api/queries'
import { SkillPage } from '~/features/guide/skill-page'
import { prefetch } from '~/lib/prefetch'

export const Route = createFileRoute('/_guide/skills/$skill')({
  loader: ({ params }) => {
    prefetch(skillQuery(params.skill))
  },
  component: SkillPage,
})
