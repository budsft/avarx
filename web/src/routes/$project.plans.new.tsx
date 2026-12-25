import { createFileRoute } from '@tanstack/solid-router'
import { NewPlan } from '~/features/plans/plan-editor'

export const Route = createFileRoute('/$project/plans/new')({ component: NewPlan })
