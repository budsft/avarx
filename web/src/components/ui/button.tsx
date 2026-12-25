import type { ComponentProps } from '@solidjs/web'
import * as Primitive from '@ui-sdk/solid/button'
import { cva, type VariantProps } from 'class-variance-authority'
import { merge, omit } from 'solid-js'
import { cn } from '~/lib/cn'

export const buttonVariants = cva(
  'inline-flex shrink-0 select-none items-center justify-center gap-2 whitespace-nowrap rounded-md border font-medium transition-[color,background-color,border-color] duration-150 disabled:pointer-events-none disabled:opacity-45 aria-disabled:opacity-45',
  {
    variants: {
      variant: {
        solid: 'border-transparent bg-primary text-on-primary hover:bg-primary/85',
        outline:
          'border-line-strong text-foreground hover:border-foreground/50 hover:bg-wash data-open:bg-wash',
        ghost:
          'border-transparent text-muted hover:bg-wash hover:text-foreground data-open:bg-wash data-open:text-foreground',
        danger: 'border-danger/40 text-danger hover:border-danger/70 hover:bg-danger/10',
        link: 'border-transparent text-foreground underline decoration-line-strong underline-offset-4 hover:decoration-foreground',
      },
      size: {
        sm: 'h-8 px-3 text-[0.8125rem]',
        md: 'h-10 px-4 text-sm',
        icon: 'size-9',
        'icon-sm': 'size-8',
        bare: '',
      },
    },
    defaultVariants: { variant: 'solid', size: 'md' },
  },
)

type ButtonProps = Omit<ComponentProps<typeof Primitive.Button>, 'class'> &
  VariantProps<typeof buttonVariants> & { class?: string }

export function Button(props: ButtonProps) {
  const rest = omit(props, 'class', 'variant', 'size', 'render')
  return (
    <Primitive.Button
      {...rest}
      class={cn(buttonVariants({ variant: props.variant, size: props.size }), props.class)}
      render={(part, state) => {
        // A button drawn by another part, such as a dialog's close button,
        // keeps that part's slot.
        const slotted = merge(part, {
          get 'data-slot'() {
            return props['data-slot'] ?? part['data-slot']
          },
        })
        return props.render ? props.render(slotted, state) : <button {...slotted} />
      }}
    />
  )
}
