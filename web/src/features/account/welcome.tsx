import { createSignal, Show } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { Button } from '~/components/ui/button'
import { Field, Input } from '~/components/ui/field'
import { refreshSession } from '~/lib/session'
import { Credentials, Entrance, EntranceHead } from './entrance'

/** Creates the first account on a new server, and signs in after that. */
export function Welcome(props: { firstRun: boolean }) {
  const [problem, setProblem] = createSignal('')
  const [busy, setBusy] = createSignal(false)
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const input = Object.fromEntries(new FormData(event.currentTarget))
    setBusy(true)
    setProblem('')
    try {
      await post(props.firstRun ? '/setup' : '/login', input)
      await refreshSession()
    } catch (error) {
      setProblem(errorMessage(error))
      setBusy(false)
    }
  }
  return (
    <Entrance>
      <EntranceHead
        title={props.firstRun ? 'Set up Avarx' : 'Sign in to Avarx'}
        lead={
          props.firstRun
            ? 'Create your account. The setup code is in the server log, so only someone with access to the server can do this.'
            : 'Your maps, notes and tasks are waiting.'
        }
      />
      <form class="mt-8 grid gap-4" onSubmit={(event) => void submit(event)}>
        <Show when={props.firstRun}>
          <Field label="Setup code" hint="Two groups of four, such as ABCD-2345.">
            {({ id, describedBy }) => (
              <Input
                id={id}
                aria-describedby={describedBy}
                name="code"
                required
                autocomplete="off"
                autocapitalize="characters"
                spellcheck={false}
                class="figures uppercase tracking-wider"
              />
            )}
          </Field>
        </Show>
        <Credentials isNew={props.firstRun} />
        <p role="alert" class="min-h-5 text-sm text-danger">
          {problem()}
        </p>
        <Button type="submit" disabled={busy()} class="w-full">
          {props.firstRun ? 'Create account' : 'Sign in'}
        </Button>
      </form>
    </Entrance>
  )
}
