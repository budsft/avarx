import * as Primitive from '@ui-sdk/solid/switch'
import { Show } from 'solid-js'
import { cn } from '~/lib/cn'

type ToggleProps = {
  label: string
  checked: boolean
  onChange: (checked: boolean) => void
  disabled?: boolean
  class?: string
}

/** A switch on its own, for lines that already say what it is for. */
export function Toggle(props: ToggleProps) {
  return (
    <Primitive.Switch
      checked={props.checked}
      disabled={props.disabled}
      aria-label={props.label}
      onCheckedChange={(checked) => props.onChange(checked)}
      class={cn(
        'relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border border-line-strong bg-transparent p-px transition-colors data-checked:border-primary data-checked:bg-primary data-disabled:cursor-not-allowed data-disabled:opacity-45',
        props.class,
      )}
    >
      <Primitive.SwitchThumb class="block size-4 rounded-full bg-muted transition-transform duration-150 ease-out data-checked:translate-x-4 data-checked:bg-on-primary" />
    </Primitive.Switch>
  )
}

/** A setting that applies at once, with its label and explanation. */
export function SwitchRow(props: ToggleProps & { description?: string }) {
  return (
    <label
      class={cn(
        'flex items-start justify-between gap-6 border-line py-3',
        props.disabled ? 'cursor-not-allowed opacity-50' : 'cursor-pointer',
        props.class,
      )}
    >
      <span class="min-w-0">
        <span class="block text-sm font-medium">{props.label}</span>
        <Show when={props.description}>
          <span class="mt-0.5 block text-[0.8125rem] text-muted">{props.description}</span>
        </Show>
      </span>
      <Toggle
        label={props.label}
        checked={props.checked}
        disabled={props.disabled}
        onChange={props.onChange}
        class="mt-0.5"
      />
    </label>
  )
}
