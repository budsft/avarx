import type { JSX } from '@solidjs/web'
import { useBlocker } from '@tanstack/solid-router'
import { createSignal, createUniqueId, flush, Show } from 'solid-js'
import type { Drafting } from '~/lib/drafts'
import { nextItem } from '~/lib/markdown'
import { Choices } from './confirm'
import { Diff } from './diff'
import { Button } from './ui/button'
import { Choice } from './ui/choice'
import { Dialog, DialogContent } from './ui/dialog'
import { Textarea } from './ui/field'

/**
 * The form around a text that is being written: saving, also with Ctrl+S,
 * and a question before anything is lost.
 */
export function Writing<T extends object>(props: {
  drafting: Drafting<T>
  /** The part of the text that is compared when somebody else has changed it. */
  compare: (text: T) => string
  onClose?: () => void
  children: JSX.Element
}) {
  const [leaving, setLeaving] = createSignal(false)
  const close = () => {
    const { onClose } = props
    props.drafting.close()
    // Otherwise the guard would ask the same question again.
    flush()
    onClose?.()
  }
  const shortcut = (event: KeyboardEvent) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.key.toLowerCase() !== 's') return
    event.preventDefault()
    void props.drafting.save()
  }
  // A dialog inside of the form would send it with Enter, so they come after it.
  return (
    <>
      <form
        onSubmit={(event) => {
          event.preventDefault()
          void props.drafting.save()
        }}
        onKeyDown={shortcut}
      >
        {props.children}
        <div class="mt-5 flex flex-wrap items-center gap-2.5">
          <Button type="submit" disabled={props.drafting.busy()}>
            Save
          </Button>
          <Button variant="ghost" onClick={() => (props.drafting.isChanged() ? setLeaving(true) : close())}>
            Cancel
          </Button>
          <p role="alert" class="text-sm text-danger">
            {props.drafting.problem()}
          </p>
        </div>
      </form>
      <Unsaved open={leaving()} onStay={() => setLeaving(false)} onLeave={close} />
      <LeaveGuard isChanged={props.drafting.isChanged()} />
      <Conflict drafting={props.drafting} compare={(text) => props.compare(text)} />
    </>
  )
}

function Unsaved(props: { open: boolean; onStay: () => void; onLeave: () => void }) {
  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onStay()}>
      <DialogContent
        title="Leave without saving?"
        description="What you have written since you last saved would be lost."
      >
        <div class="px-6 pb-6 pt-5">
          <Choices cancel="Go on writing" onCancel={() => props.onStay()}>
            <Button variant="danger" onClick={() => props.onLeave()}>
              Leave
            </Button>
          </Choices>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** The same question for links, the back button and a closing window. */
function LeaveGuard(props: { isChanged: boolean }) {
  const blocked = useBlocker({
    shouldBlockFn: ({ current, next }) => props.isChanged && current.pathname !== next.pathname,
    enableBeforeUnload: () => props.isChanged,
    withResolver: true,
  })
  return (
    <Unsaved
      open={blocked().status === 'blocked'}
      onStay={() => blocked().reset?.()}
      onLeave={() => blocked().proceed?.()}
    />
  )
}

/** Somebody else has saved meanwhile. Nothing is lost, and the person decides. */
function Conflict<T extends object>(props: { drafting: Drafting<T>; compare: (text: T) => string }) {
  const both = () => {
    const [theirs, mine] = [props.drafting.theirs(), props.drafting.draft()]
    return theirs && mine && { before: props.compare(theirs.text), after: props.compare(mine.now) }
  }
  return (
    <Dialog
      open={props.drafting.theirs() !== null}
      onOpenChange={(open) => !open && props.drafting.dismiss()}
    >
      <DialogContent
        class="max-w-3xl"
        title="Somebody else has changed this"
        description="It was saved while you were writing. This is what saving your text would change now."
      >
        <div class="grid gap-5 px-6 pb-6 pt-5">
          <Show when={both()}>
            {(texts) => <Diff before={texts().before} after={texts().after} class="max-h-[50dvh]" />}
          </Show>
          <Choices cancel="Go on writing" onCancel={() => props.drafting.dismiss()}>
            <Button onClick={() => void props.drafting.insist()}>Save mine</Button>
          </Choices>
        </div>
      </DialogContent>
    </Dialog>
  )
}

/** A large field for Markdown, with a look at how it will be read. */
export function MarkdownField(props: {
  label: string
  value: string
  onInput: (text: string) => void
  placeholder?: string
  hint?: JSX.Element
  /** Buttons below the field that write something into it. */
  actions?: JSX.Element
  preview: () => JSX.Element
}) {
  const id = createUniqueId()
  const [view, setView] = createSignal<'write' | 'read'>('write')
  return (
    <div>
      <div class="mb-2 flex items-end justify-between gap-3">
        <label for={id} class="text-sm font-medium">
          {props.label}
        </label>
        <Choice
          label="View"
          value={view()}
          options={[
            { value: 'write', label: 'Write' },
            { value: 'read', label: 'Preview' },
          ]}
          onChange={setView}
        />
      </div>
      <Show
        when={view() === 'write'}
        fallback={<div class="min-h-[24rem] rounded-md border px-5 py-4">{props.preview()}</div>}
      >
        <Textarea
          id={id}
          value={props.value}
          placeholder={props.placeholder}
          class="field-sizing-content min-h-[24rem] font-mono text-[0.8125rem]"
          onInput={(event) => props.onInput(event.currentTarget.value)}
          onKeyDown={goOnWithList}
        />
      </Show>
      <div class="mt-2 flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <p class="text-[0.8125rem] text-muted">{props.hint}</p>
        <Show when={view() === 'write'}>{props.actions}</Show>
      </div>
    </div>
  )
}

/** Enter in a list begins the next item, and in an empty item ends the list. */
function goOnWithList(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
  if (event.key !== 'Enter' || event.shiftKey || event.ctrlKey || event.metaKey || event.isComposing) return
  const field = event.currentTarget
  const { value, selectionStart: at, selectionEnd } = field
  const start = value.lastIndexOf('\n', at - 1) + 1
  const next = nextItem(value.slice(start, at))
  if (next === null || at !== selectionEnd) return
  event.preventDefault()
  if (next === '') field.setSelectionRange(start, at)
  // The only way to write into a field that Ctrl+Z can take back.
  document.execCommand(next === '' ? 'delete' : 'insertText', false, `\n${next}`)
}
