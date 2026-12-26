import { useQuery } from '@tanstack/solid-query'
import { createSignal, For, Show } from 'solid-js'
import { errorMessage, post, remove } from '~/api/client'
import { queryClient, tokensQuery } from '~/api/queries'
import type { Access, CreatedToken, Token, TokenRequest } from '~/api/types'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Choice } from '~/components/ui/choice'
import { Copyable } from '~/components/ui/copyable'
import { Field, Input } from '~/components/ui/field'
import { SwitchRow } from '~/components/ui/switch'
import { Group } from '~/features/settings/parts'
import { now } from '~/lib/clock'
import { formatInstant, since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { alwaysRead, NO_SECRET, type Program, programs, ruleLoader, setup } from './programs'

export function ConnectPage() {
  const [created, setCreated] = createSignal<CreatedToken | null>(null)
  const [program, setProgram] = createSignal<Program>('claude')
  const address = () => created()?.address ?? location.origin
  const secret = () => created()?.secret ?? NO_SECRET
  return (
    <>
      <Group
        title="1. Create a token"
        description="An AI signs in with it and acts for you. One for each program makes it easy to take one back."
      >
        <Show when={created()} fallback={<CreateToken onCreated={setCreated} />}>
          {(token) => (
            <div role="status">
              <p>
                The token for <span class="font-medium">{token().token.name}</span> is in the text below. It
                is not shown again after you leave this page.
              </p>
              <Button variant="outline" size="sm" class="mt-4" onClick={() => setCreated(null)}>
                Create another one
              </Button>
            </div>
          )}
        </Show>
      </Group>
      <Group title="2. Tell your AI about it">
        <Choice label="Program" value={program()} options={programs} onChange={setProgram} />
        <p class="mb-2 mt-4 text-sm text-muted">
          {programs.find((option) => option.value === program())?.where}
        </p>
        <Copyable text={setup(program(), address(), secret())} label="the setup" />
        <Show when={!created()}>
          <p class="mt-2 text-[0.8125rem] text-muted">Your token takes the place of {NO_SECRET}.</p>
        </Show>
      </Group>
      <Group title="3. Ask for a map">
        <p>
          Start your AI in the folder of a project and say <span class="font-medium">“vibemap this”</span>.
          The project then appears in Avarx, and you can watch the map fill in.
        </p>
      </Group>
      <Group
        id="rules"
        title="4. Begin with the rules"
        description="Optional. Your AI also gets them when it asks Avarx for something in a project."
      >
        <p class="mb-2 text-sm text-muted">{alwaysRead[program()]}</p>
        <Copyable text={ruleLoader(program(), address(), secret())} label="the rule loader" />
      </Group>
      <Group title="Connected" description="Every token you have created in this workspace.">
        <Async problem="The tokens could not be loaded" fallback={<Skeleton class="h-16" />}>
          <TokenList />
        </Async>
      </Group>
    </>
  )
}

const accesses: readonly { value: Access; label: string }[] = [
  { value: 'write', label: 'Read and write' },
  { value: 'read', label: 'Only read' },
]

function CreateToken(props: { onCreated: (token: CreatedToken) => void }) {
  const [access, setAccess] = createSignal<Access>('write')
  const [sensitive, setSensitive] = createSignal(false)
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const name = String(new FormData(event.currentTarget).get('name') ?? '')
    const input: TokenRequest = { name, access: access(), sensitive: sensitive() }
    setProblem('')
    try {
      props.onCreated(await post<CreatedToken>('/account/tokens', input))
      await queryClient.invalidateQueries({ queryKey: ['tokens'] })
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <form class="grid max-w-xl gap-5" onSubmit={(event) => void submit(event)}>
      <Field
        label="Name"
        hint="Shown next to everything it does, such as “Claude on my laptop”."
        error={problem() || undefined}
      >
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="name"
            required
            maxlength={60}
            autocomplete="off"
          />
        )}
      </Field>
      <Choice label="What it may do" value={access()} options={accesses} onChange={setAccess} />
      <SwitchRow
        class="py-0"
        label="May read sensitive pages in the Varchive"
        description="Leave this off unless an AI needs what is on them."
        checked={sensitive()}
        onChange={setSensitive}
      />
      <Button type="submit" class="justify-self-start">
        Create token
      </Button>
    </form>
  )
}

function TokenList() {
  const query = useQuery(() => tokensQuery())
  return (
    <Show when={query.data.length > 0} fallback={<p class="text-muted">None yet.</p>}>
      <ul class="-my-3.5 divide-y">
        <For each={query.data} keyed={(token) => token.id}>
          {(token) => <TokenLine token={token()} />}
        </For>
      </ul>
    </Show>
  )
}

function TokenLine(props: { token: Token }) {
  const [confirming, setConfirming] = createSignal(false)
  const revoke = async () => {
    if (!confirming()) {
      setConfirming(true)
      return
    }
    try {
      await remove(`/account/tokens/${props.token.id}`)
      notify(`${props.token.name} can no longer connect`)
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await queryClient.invalidateQueries({ queryKey: ['tokens'] })
  }
  const rights = () =>
    [
      props.token.access === 'write' ? 'Reads and writes' : 'Only reads',
      props.token.sensitive ? 'also sensitive pages' : '',
    ]
      .filter(Boolean)
      .join(', ')
  return (
    <li class="flex items-center justify-between gap-6 py-3.5">
      <div class="flex min-w-0 items-start gap-3">
        <span
          class={[
            'mt-1.5 size-2 shrink-0 rounded-full',
            props.token.lastUsedAt ? 'bg-good' : 'bg-line-strong',
          ]}
          aria-hidden="true"
        />
        <div class="min-w-0">
          <p class="text-sm font-medium">{props.token.name}</p>
          <p class="text-[0.8125rem] text-muted">
            <Show
              when={props.token.lastUsedAt}
              fallback={`Waiting for its first visit. Created ${formatInstant(props.token.createdAt)}.`}
            >
              {(at) => (
                <>
                  {props.token.client || 'Connected'}, last here {since(at(), now())}
                </>
              )}
            </Show>
          </p>
          <p class="text-[0.8125rem] text-muted">{rights()}</p>
        </div>
      </div>
      <Button
        variant={confirming() ? 'danger' : 'ghost'}
        size="sm"
        aria-label={`Revoke ${props.token.name}`}
        onClick={() => void revoke()}
        onBlur={() => setConfirming(false)}
      >
        {confirming() ? 'Revoke now?' : 'Revoke'}
      </Button>
    </li>
  )
}
