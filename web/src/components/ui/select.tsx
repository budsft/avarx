import * as Primitive from '@ui-sdk/solid/select'
import { For } from 'solid-js'
import { cn } from '~/lib/cn'
import { floating } from './popover'

type Option<T extends string> = { value: T; label: string }

/** A labelled choice from a short list. */
export function Select<T extends string>(props: {
  label: string
  value: T
  options: readonly Option<T>[]
  onChange: (value: T) => void
  disabled?: boolean
  class?: string
}) {
  return (
    <Primitive.Select
      items={props.options as Option<T>[]}
      value={props.value}
      disabled={props.disabled}
      onValueChange={(value) => {
        if (value !== null) props.onChange(value as T)
      }}
    >
      <Primitive.SelectTrigger
        aria-label={props.label}
        class={cn(
          'flex h-9 w-full items-center justify-between gap-3 rounded-md border border-line-strong bg-surface pl-3 pr-2.5 text-left text-sm transition-colors hover:border-foreground/50 data-disabled:pointer-events-none data-disabled:opacity-45',
          props.class,
        )}
      >
        <Primitive.SelectValue class="truncate" />
        <i class="icon-[lucide--chevron-down] size-4 shrink-0 text-faint" aria-hidden="true" />
      </Primitive.SelectTrigger>
      <Primitive.SelectContent
        sideOffset={4}
        class={cn(floating, 'max-h-(--available-height) min-w-(--anchor-width) overflow-y-auto p-1.5')}
      >
        <For each={props.options}>
          {(option) => (
            <Primitive.SelectItem
              value={option.value}
              class="flex cursor-default select-none items-center justify-between gap-4 rounded-sm px-2.5 py-1.5 text-sm outline-none data-highlighted:bg-wash-strong"
            >
              {option.label}
              <Primitive.SelectItemIndicator>
                <i class="icon-[lucide--check] size-3.5" aria-hidden="true" />
              </Primitive.SelectItemIndicator>
            </Primitive.SelectItem>
          )}
        </For>
      </Primitive.SelectContent>
    </Primitive.Select>
  )
}
