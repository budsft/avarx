import { useQuery } from '@tanstack/solid-query'
import { createSignal, For, Show } from 'solid-js'
import { errorMessage, post, remove } from '~/api/client'
import { devicesQuery, queryClient } from '~/api/queries'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Field, Input } from '~/components/ui/field'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { bootstrap, me, refreshSession } from '~/lib/session'
import { deviceName } from './devices'
import { Group } from './parts'

export function AccountSettings() {
  const signOut = async () => {
    try {
      await post('/logout')
      await refreshSession()
    } catch (error) {
      notifyError(errorMessage(error))
    }
  }
  return (
    <>
      <Group title="You">
        <div class="flex flex-wrap items-center justify-between gap-4">
          <p>
            <span class="font-medium">{me().username}</span>
            <span class="text-muted">
              , {me().role} of the workspace {me().workspace}
            </span>
          </p>
          <Button variant="outline" size="sm" onClick={() => void signOut()}>
            Sign out
          </Button>
        </div>
      </Group>
      <Group title="Password" description="A new one signs out every other device.">
        <Password />
      </Group>
      <Group title="Devices" description="Where this account is signed in.">
        <Async problem="The devices could not be loaded" fallback={<Skeleton class="h-16" />}>
          <Devices />
        </Async>
      </Group>
      <p class="border-t pt-6 text-[0.8125rem] text-faint">Avarx {bootstrap()?.version}</p>
    </>
  )
}

function Password() {
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = event.currentTarget
    setProblem('')
    try {
      await post('/account/password', Object.fromEntries(new FormData(form)))
      form.reset()
      notify('The password is changed')
      await queryClient.invalidateQueries({ queryKey: ['devices'] })
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <form class="grid max-w-xl gap-4 sm:grid-cols-2" onSubmit={(event) => void submit(event)}>
      <Field label="Current password">
        {({ id }) => (
          <Input id={id} name="current" type="password" required autocomplete="current-password" />
        )}
      </Field>
      <Field label="New password" hint="At least 10 characters.">
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="new"
            type="password"
            required
            minlength={10}
            autocomplete="new-password"
          />
        )}
      </Field>
      <div class="flex items-center gap-4 sm:col-span-2">
        <Button type="submit" variant="outline">
          Change password
        </Button>
        <p role="alert" class="text-sm text-danger">
          {problem()}
        </p>
      </div>
    </form>
  )
}

function Devices() {
  const query = useQuery(() => devicesQuery())
  const end = async (id: number) => {
    try {
      await remove(`/account/devices/${id}`)
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await queryClient.invalidateQueries({ queryKey: ['devices'] })
  }
  return (
    <ul class="-my-3 divide-y">
      <For each={query.data} keyed={(device) => device.id}>
        {(device) => (
          <li class="flex items-center justify-between gap-6 py-3">
            <div>
              <p class="text-sm font-medium">{deviceName(device().userAgent)}</p>
              <p class="text-[0.8125rem] text-muted">
                {device().current ? 'This device' : `Last seen ${since(device().lastSeenAt, now())}`}
              </p>
            </div>
            <Show when={!device().current}>
              <Button
                variant="ghost"
                size="sm"
                aria-label={`Sign out ${deviceName(device().userAgent)}`}
                onClick={() => void end(device().id)}
              >
                Sign out
              </Button>
            </Show>
          </li>
        )}
      </For>
    </ul>
  )
}
