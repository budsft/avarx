import { Link } from '@tanstack/solid-router'
import { Show } from 'solid-js'
import type { Action, Activity } from '~/api/types'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { plural } from '~/lib/words'

const sentences: Record<Action, (entry: Activity) => string> = {
  'added-project': () => 'added the project',
  scanned: ({ count }) => `scanned ${plural(count, 'file')}`,
  described: ({ count }) => `described ${plural(count, 'file')} on the map`,
  wrote: ({ subject }) => `wrote “${subject}”`,
  'changed-rules': () => 'changed the rules',
  'changed-skill': ({ subject }) => `changed the skill ${subject}`,
  'changed-routine': ({ subject }) => `changed the routine “${subject}”`,
  suggested: ({ subject }) => `suggested “${subject}”`,
  accepted: ({ subject }) => `accepted “${subject}”`,
  'added-plan': ({ subject }) => `added the plan “${subject}”`,
  'finished-steps': ({ count, subject }) => `finished ${plural(count, 'step')} of “${subject}”`,
  'finished-plan': ({ subject }) => `finished the plan “${subject}”`,
  collected: ({ subject }) => `put “${subject}” into the Vardrobe`,
  'took-piece': ({ subject }) => `took “${subject}” from the Vardrobe`,
  reported: ({ subject }) => `reported on “${subject}”`,
  advised: ({ count }) => `gave ${plural(count, 'piece')} of advice`,
  'followed-advice': ({ subject }) => `carried out the advice “${subject}”`,
  'dropped-advice': ({ subject }) => `dropped the advice “${subject}”`,
  joined: ({ subject }) => `joined as ${subject}`,
}

/** One thing that happened: who, what, where and when. */
export function ActivityLine(props: { entry: Activity }) {
  return (
    <li class="flex gap-3">
      <i
        class={[
          props.entry.via ? 'icon-[lucide--sparkles]' : 'icon-[lucide--user-round]',
          'mt-0.5 size-4 shrink-0 text-faint',
        ]}
        aria-hidden="true"
      />
      <p class="min-w-0">
        <span class="font-medium">{props.entry.via || props.entry.who || 'Somebody'}</span>{' '}
        <span class="text-muted">{sentences[props.entry.action](props.entry)}</span>
        <span class="block text-[0.8125rem] text-faint">
          <Show when={props.entry.project}>
            {(project) => (
              <>
                <Link
                  to="/$project"
                  params={{ project: project()[0] }}
                  class="text-muted underline decoration-transparent underline-offset-2 hover:decoration-line-strong"
                >
                  {project()[1]}
                </Link>
                ,{' '}
              </>
            )}
          </Show>
          {since(props.entry.at, now())}
        </span>
      </p>
    </li>
  )
}
