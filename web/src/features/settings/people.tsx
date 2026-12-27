import { useQuery } from '@tanstack/solid-query'
import { createSignal, For, Show } from 'solid-js'
import { errorMessage, post, put, remove } from '~/api/client'
import { peopleQuery, queryClient } from '~/api/queries'
import type { CreatedInvitation, Invitation, InvitationRequest, Member, Role } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Async, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Choice } from '~/components/ui/choice'
import { Copyable } from '~/components/ui/copyable'
import { Field, Input } from '~/components/ui/field'
import { Select } from '~/components/ui/select'
import { roleOf, roles } from '~/features/account/roles'
import { now } from '~/lib/clock'
import { formatDay, since } from '~/lib/dates'
import { notify, notifyError } from '~/lib/notify'
import { isOwner, me, refreshSession } from '~/lib/session'
import { Group } from './parts'

export function PeopleSettings() {
  return (
    <Async problem="The people could not be loaded" fallback={<Skeleton class="h-40" />}>
      <People />
    </Async>
  )
}

const refresh = () => queryClient.invalidateQueries({ queryKey: ['people'] })

function People() {
  const query = useQuery(() => peopleQuery())
  const owners = () => query.data.members.filter(({ role }) => role === 'owner').length
  return (
    <>
      <Group title="Members" description={`Everybody in the workspace ${me().workspace}.`}>
        <ul class="-my-3.5 divide-y">
          <For each={query.data.members} keyed={(member) => member.id}>
            {(member) => <MemberLine member={member()} owners={owners()} />}
          </For>
        </ul>
      </Group>
      <Show when={isOwner()}>
        <Group
          title="Invite somebody"
          description="You get a link to send in your own way. It lets in one person, within 7 days."
        >
          <Invite open={query.data.invitations} />
        </Group>
      </Show>
      <Show when={query.data.invitations.length > 0}>
        <Group title="Open invitations" description="Links that nobody has used yet.">
          <ul class="-my-3.5 divide-y">
            <For each={query.data.invitations} keyed={(invitation) => invitation.id}>
              {(invitation) => <InvitationLine invitation={invitation()} />}
            </For>
          </ul>
        </Group>
      </Show>
    </>
  )
}

function MemberLine(props: { member: Member; owners: number }) {
  const [leaving, setLeaving] = createSignal(false)
  const [nextRole, setNextRole] = createSignal<Role | null>(null)
  const isMe = () => props.member.username === me().username
  // The last owner stays, and the server would refuse anything else.
  const mayChange = () => isOwner() && (props.member.role !== 'owner' || props.owners > 1)

  const changed = async () => {
    if (isMe()) await refreshSession()
    await refresh()
  }
  const setRole = async (role: Role) => {
    await put(`/people/${props.member.id}`, { role })
    await changed()
  }
  const choose = async (role: Role) => {
    if (role === props.member.role) return
    if (isMe()) {
      setNextRole(role)
      return
    }
    try {
      await setRole(role)
      notify(`${props.member.username} is ${role} now`)
    } catch (error) {
      notifyError(errorMessage(error))
      await refresh()
    }
  }
  const takeOut = async () => {
    await remove(`/people/${props.member.id}`)
    if (!isMe()) notify(`${props.member.username} was removed`)
    await changed()
  }
  return (
    <li class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 py-3.5">
      <div class="min-w-0">
        <p class="break-words text-sm font-medium">
          {props.member.username}
          <Show when={isMe()}>
            <span class="font-normal text-muted"> (you)</span>
          </Show>
        </p>
        <p class="text-[0.8125rem] text-muted">Joined {since(props.member.joinedAt, now())}</p>
      </div>
      <Show when={mayChange()} fallback={<p class="text-sm text-muted">{roleOf(props.member.role).label}</p>}>
        <div class="flex items-center gap-2">
          <Select
            label={`Role of ${props.member.username}`}
            class="w-28"
            value={props.member.role}
            options={roles}
            onChange={(role) => void choose(role)}
          />
          <Button
            variant="ghost"
            size="sm"
            class="min-w-20"
            aria-label={isMe() ? 'Leave the workspace' : `Remove ${props.member.username}`}
            onClick={() => setLeaving(true)}
          >
            {isMe() ? 'Leave' : 'Remove'}
          </Button>
        </div>
      </Show>
      <Confirm
        open={leaving()}
        onOpenChange={setLeaving}
        title={isMe() ? 'Leave the workspace?' : `Remove ${props.member.username}?`}
        message={
          isMe()
            ? 'You are signed out everywhere, and AIs with your tokens can no longer connect. Only another owner can let you in again.'
            : 'They are signed out at once, and AIs with their tokens can no longer connect. What they wrote stays.'
        }
        action={isMe() ? 'Leave' : 'Remove'}
        onConfirm={takeOut}
      />
      <Confirm
        open={nextRole() !== null}
        onOpenChange={() => setNextRole(null)}
        title="Stop being an owner?"
        message="Only another owner can make you one again. Your open invitations end."
        action={`Become ${nextRole() ?? ''}`}
        onConfirm={() => setRole(nextRole()!)}
      />
    </li>
  )
}

/** Whether an address leads everybody to their own computer. */
const isLocal = (link: string) => /^(localhost|127\..*|\[::1\])$/.test(new URL(link).hostname)

function Invite(props: { open: Invitation[] }) {
  const [role, setRole] = createSignal<Role>('editor')
  const [problem, setProblem] = createSignal('')
  const [created, setCreated] = createSignal<CreatedInvitation | null>(null)
  // Once it was used or taken back, there is no point in sending it.
  const link = () => {
    const made = created()
    return made && props.open.some(({ id }) => id === made.id) ? made : null
  }
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const note = String(new FormData(event.currentTarget).get('note') ?? '')
    const input: InvitationRequest = { role: role(), note }
    setProblem('')
    try {
      const made = await post<CreatedInvitation>('/people/invitations', input)
      await refresh()
      setCreated(made)
    } catch (error) {
      setProblem(errorMessage(error))
    }
  }
  return (
    <Show
      when={link()}
      fallback={
        <form class="grid max-w-xl gap-5" onSubmit={(event) => void submit(event)}>
          <div>
            <Choice label="Role" value={role()} options={roles} onChange={setRole} />
            <p class="mt-2 text-[0.8125rem] text-muted">Can {roleOf(role()).can}.</p>
          </div>
          <Field
            label="For whom"
            hint="Optional, to tell invitations apart. Everybody here can read it."
            error={problem() || undefined}
          >
            {({ id, describedBy }) => (
              <Input id={id} aria-describedby={describedBy} name="note" maxlength={80} autocomplete="off" />
            )}
          </Field>
          <Button type="submit" class="justify-self-start">
            Create link
          </Button>
        </form>
      }
    >
      {(made) => (
        <div role="status">
          <p>
            Send this link to the person you want to invite. It is not shown again after you leave this page.
          </p>
          <Copyable class="mt-4" text={made().link} label="the link" />
          <Show when={isLocal(made().link)}>
            <p class="mt-2 text-sm text-danger">
              This link only works on this computer, because that is where you opened Avarx. Open it at the
              address that others use, or set AVARX_URL to it, and create another link.
            </p>
          </Show>
          <Button variant="outline" size="sm" class="mt-4" onClick={() => setCreated(null)}>
            Invite somebody else
          </Button>
        </div>
      )}
    </Show>
  )
}

function InvitationLine(props: { invitation: Invitation }) {
  const name = () => props.invitation.note || roleOf(props.invitation.role).label
  const takeBack = async () => {
    try {
      await remove(`/people/invitations/${props.invitation.id}`)
      notify('The link no longer works')
    } catch (error) {
      notifyError(errorMessage(error))
    }
    await refresh()
  }
  return (
    <li class="flex items-center justify-between gap-6 py-3.5">
      <div class="min-w-0">
        <p class="break-words text-sm font-medium">{name()}</p>
        <p class="break-words text-[0.8125rem] text-muted">
          {roleOf(props.invitation.role).label}, invited by {props.invitation.invitedBy}. Ends on{' '}
          {formatDay(props.invitation.expiresAt)}.
        </p>
      </div>
      <Show when={isOwner()}>
        <Button
          variant="ghost"
          size="sm"
          aria-label={`Take back the invitation: ${name()}`}
          onClick={() => void takeBack()}
        >
          Take back
        </Button>
      </Show>
    </li>
  )
}
