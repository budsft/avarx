import { createUniqueId, For, Show } from 'solid-js'

export type ChoiceOption<T extends string> = { value: T; label: string; icon?: string }

/** One of a few options, all visible. */
export function Choice<T extends string>(props: {
  label: string
  value: T
  options: readonly ChoiceOption<T>[]
  onChange: (value: T) => void
}) {
  const name = createUniqueId()
  return (
    <fieldset class="flex w-fit gap-0.5 rounded-md border border-line-strong bg-surface p-[3px]">
      <legend class="sr-only">{props.label}</legend>
      <For each={props.options}>
        {(option) => (
          <label class="relative inline-flex min-h-7.5 cursor-pointer items-center justify-center gap-2 rounded-sm px-3 text-center text-[0.8125rem] leading-tight text-muted transition-colors hover:bg-wash hover:text-foreground has-checked:bg-primary has-checked:text-on-primary has-focus-visible:outline-2 has-focus-visible:outline-offset-1 has-focus-visible:outline-mark">
            <input
              type="radio"
              class="absolute inset-0 size-full cursor-pointer appearance-none outline-none"
              name={name}
              value={option.value}
              checked={props.value === option.value}
              onChange={() => props.onChange(option.value)}
            />
            <Show when={option.icon}>
              <i class={[option.icon, 'size-4']} aria-hidden="true" />
            </Show>
            {option.label}
          </label>
        )}
      </For>
    </fieldset>
  )
}
