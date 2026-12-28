import { createFileRoute, redirect } from '@tanstack/solid-router'

/** Plans became tasks with the same numbers, and old links still lead to them. */
export const Route = createFileRoute('/$project/plans/$')({
  beforeLoad: ({ params: { project, _splat: number } }) => {
    const hash = number && /^\d+$/.test(number) ? `task-${number}` : undefined
    throw redirect({ to: '/$project/varkeep', params: { project }, hash, replace: true })
  },
})
