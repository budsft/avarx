import { cn } from '~/lib/cn'
import { copy } from '~/lib/copy'
import { Button } from './button'

/** A command or text to take somewhere else. */
export function Copyable(props: { text: string; label: string; class?: string }) {
  return (
    <div class={cn('relative rounded-md border border-line-strong bg-surface', props.class)}>
      <pre class="code overflow-x-auto whitespace-pre-wrap break-words py-3 pl-4 pr-20 leading-relaxed">
        <code>{props.text}</code>
      </pre>
      <Button
        variant="outline"
        size="sm"
        class="absolute right-2 top-2 bg-surface"
        aria-label={`Copy ${props.label}`}
        onClick={() => void copy(props.text)}
      >
        Copy
      </Button>
    </div>
  )
}
