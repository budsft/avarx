import type { Every, ResultState } from '~/api/types'
import { cn } from '~/lib/cn'

/** What an AI can say about a project, in words and as a mark. */
export const states: Record<ResultState, { label: string; icon: string; look: string }> = {
  fine: { label: 'Fine', icon: 'icon-[lucide--check]', look: 'bg-good/15 text-good' },
  fixed: { label: 'Fixed', icon: 'icon-[lucide--wrench]', look: 'bg-good text-background' },
  attention: { label: 'Needs you', icon: 'icon-[lucide--hand]', look: 'bg-mark text-on-mark' },
  skipped: { label: 'Skipped', icon: 'icon-[lucide--minus]', look: 'bg-wash-strong text-faint' },
  waiting: { label: 'Not looked at yet', icon: '', look: 'border border-dashed border-line-strong' },
}

export function StateMark(props: { state: ResultState; class?: string }) {
  return (
    <span
      class={cn(
        'flex size-5.5 shrink-0 items-center justify-center rounded-xs',
        states[props.state].look,
        props.class,
      )}
    >
      <i class={[states[props.state].icon, 'size-3.5']} aria-hidden="true" />
      <span class="sr-only">{states[props.state].label}</span>
    </span>
  )
}

export const everyOptions: { value: Every; label: string }[] = [
  { value: 'day', label: 'Every day' },
  { value: 'week', label: 'Every week' },
  { value: 'month', label: 'Every month' },
  { value: 'asked', label: 'When I ask' },
]

export const everyWords = (every: Every) =>
  every === 'asked' ? 'Only when asked' : (everyOptions.find(({ value }) => value === every)?.label ?? '')
