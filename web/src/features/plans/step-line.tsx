import type { JSX } from '@solidjs/web'
import { Show } from 'solid-js'
import type { Step } from '~/api/types'
import { Phrase } from '~/components/prose'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { mayEdit } from '~/lib/session'

const box: Record<Step['state'], string> = {
  todo: 'border-line-strong bg-surface',
  doing: 'border-mark bg-surface',
  done: 'border-good bg-good text-background',
  blocked: 'border-danger bg-danger text-background',
}

/** A step of a plan: what it says, how far it is, and who said so. */
export function StepLine(props: { step: Step; text: JSX.Element; below: JSX.Element; onToggle: () => void }) {
  const isDone = () => props.step.state === 'done'
  const who = () => props.step.via || props.step.who
  return (
    <li class="step flex list-none gap-3" data-state={props.step.state}>
      <button
        type="button"
        role="checkbox"
        aria-checked={isDone() ? 'true' : props.step.state === 'doing' ? 'mixed' : 'false'}
        aria-label={props.step.text}
        disabled={!mayEdit()}
        class={[
          'step-box relative mt-[0.18em] flex size-[1.15em] shrink-0 items-center justify-center rounded-xs border transition-colors before:absolute before:-inset-2 enabled:hover:border-foreground/60',
          box[props.step.state],
        ]}
        onClick={() => props.onToggle()}
      >
        <Show when={isDone()}>
          <i class="icon-[lucide--check] size-[0.95em]" aria-hidden="true" />
        </Show>
        <Show when={props.step.state === 'blocked'}>
          <i class="icon-[lucide--x] size-[0.95em]" aria-hidden="true" />
        </Show>
        <Show when={props.step.state === 'doing'}>
          <span class="size-[0.5em] rounded-full bg-mark motion-safe:animate-pulse" aria-hidden="true" />
        </Show>
      </button>
      <div class="min-w-0 flex-1">
        <span class={{ 'text-muted': isDone() }}>{props.text}</span>
        <Show when={props.step.state === 'doing' || props.step.note}>
          <p class={['mt-1 text-[0.875em]', props.step.state === 'blocked' ? 'text-danger' : 'text-muted']}>
            <Show when={props.step.note} fallback={`${who()} began ${since(props.step.updatedAt!, now())}`}>
              <Phrase text={props.step.note} />
              <span class="text-faint"> {who()}</span>
            </Show>
          </p>
        </Show>
        {props.below}
      </div>
    </li>
  )
}
