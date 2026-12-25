import type { JSX } from '@solidjs/web'
import { createSignal, Show } from 'solid-js'
import { errorMessage } from '~/api/client'
import { Button } from './ui/button'
import { Dialog, DialogContent } from './ui/dialog'
import { Field, Input } from './ui/field'

/** Asks before something that cannot be taken back. */
export function Confirm(props: {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  message: string
  /** What the button says, such as "Delete page". */
  action: string
  /** Has to be typed first, for what would hurt most. */
  type?: string
  onConfirm: () => Promise<void> | void
}) {
  const [typed, setTyped] = createSignal('')
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent) => {
    event.preventDefault()
    setProblem('')
    try {
      await props.onConfirm()
      props.onOpenChange(false)
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent title={props.title} description={props.message}>
        <form class="grid gap-5 px-6 pb-6 pt-5" onSubmit={(event) => void submit(event)}>
          <Show when={props.type}>
            {(word) => (
              <Field label={`Type “${word()}” to go on`}>
                {({ id }) => (
                  <Input
                    id={id}
                    value={typed()}
                    autocomplete="off"
                    spellcheck={false}
                    onInput={(event) => setTyped(event.currentTarget.value)}
                  />
                )}
              </Field>
            )}
          </Show>
          <Show when={problem()}>
            <p role="alert" class="text-sm text-danger">
              {problem()}
            </p>
          </Show>
          <Choices onCancel={() => props.onOpenChange(false)}>
            <Button
              type="submit"
              variant="danger"
              disabled={props.type !== undefined && typed().trim() !== props.type}
            >
              {props.action}
            </Button>
          </Choices>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** The buttons at the end of a dialog. */
export function Choices(props: { cancel?: string; onCancel: () => void; children: JSX.Element }) {
  return (
    <div class="flex flex-wrap justify-end gap-2.5">
      <Button variant="ghost" onClick={() => props.onCancel()}>
        {props.cancel ?? 'Cancel'}
      </Button>
      {props.children}
    </div>
  )
}
