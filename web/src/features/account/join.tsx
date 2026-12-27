import { useQuery } from '@tanstack/solid-query'
import { Link, useLocation, useNavigate } from '@tanstack/solid-router'
import { createSignal, Match, Show, Switch } from 'solid-js'
import { errorMessage, post } from '~/api/client'
import { offerQuery } from '~/api/queries'
import type { Offer } from '~/api/types'
import { Async, Skeleton } from '~/components/shell/page'
import { Button, buttonVariants } from '~/components/ui/button'
import { formatInstant } from '~/lib/dates'
import { notifyError } from '~/lib/notify'
import { bootstrap, refreshSession } from '~/lib/session'
import { useTitle } from '~/lib/title'
import { Credentials, Entrance, EntranceHead } from './entrance'
import { roleOf } from './roles'

/** Where the link of an invitation leads. Its secret stands behind the `#`. */
export function Join() {
  useTitle(() => ['Invitation'])
  const location = useLocation()
  return (
    <Entrance>
      <Async problem="The invitation could not be read" fallback={<Skeleton class="mt-7 h-72" />}>
        <Invited secret={location().hash} />
      </Async>
    </Entrance>
  )
}

function Invited(props: { secret: string }) {
  const query = useQuery(() => offerQuery(props.secret))
  // Joining signs somebody in, and the next page is not there at once.
  const [joining, setJoining] = createSignal(false)
  const name = () => {
    const account = bootstrap()?.account
    return account?.state === 'signed-in' && !joining() ? account.username : undefined
  }
  return (
    <Switch>
      <Match when={!query.data}>
        <EntranceHead
          title="This invitation no longer works"
          lead="It was used, was taken back or is older than 7 days, or a part of the link is missing. Ask whoever sent it to you for a new one."
        />
        <Link to="/" class={buttonVariants({ variant: 'outline', class: 'mt-8' })}>
          Go to Avarx
        </Link>
      </Match>
      <Match when={name()}>{(name) => <SignedInAlready name={name()} />}</Match>
      <Match when={query.data}>
        {(offer) => <Accept offer={offer()} secret={props.secret} busy={joining()} onBusy={setJoining} />}
      </Match>
    </Switch>
  )
}

/** Most likely an owner who tries the link before sending it. */
function SignedInAlready(props: { name: string }) {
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
      <EntranceHead
        title="This invitation works"
        lead={`You are signed in as ${props.name}. Send the link to the person it is for, or sign out to use it yourself.`}
      />
      <div class="mt-8 flex flex-wrap gap-2.5">
        <Link to="/" class={buttonVariants({ variant: 'solid' })}>
          Go to Avarx
        </Link>
        <Button variant="outline" onClick={() => void signOut()}>
          Sign out
        </Button>
      </div>
    </>
  )
}

function Accept(props: { offer: Offer; secret: string; busy: boolean; onBusy: (busy: boolean) => void }) {
  const navigate = useNavigate()
  const [problem, setProblem] = createSignal('')
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const input = Object.fromEntries(new FormData(event.currentTarget))
    props.onBusy(true)
    setProblem('')
    try {
      await post('/invitation/accept', { secret: props.secret, ...input })
      await refreshSession()
      await navigate({ to: '/', replace: true })
    } catch (error) {
      setProblem(errorMessage(error))
      props.onBusy(false)
    }
  }
  return (
    <>
      <EntranceHead
        title="Join Avarx"
        lead={
          <>
            <span class="font-medium text-foreground">{props.offer.invitedBy}</span> invites you to the
            workspace <span class="font-medium text-foreground">{props.offer.workspace}</span> as{' '}
            {props.offer.role}. You can {roleOf(props.offer.role).can}.
          </>
        }
      />
      <form class="mt-8 grid gap-4" onSubmit={(event) => void submit(event)}>
        <Credentials isNew />
        <Show
          when={problem()}
          fallback={
            <p class="min-h-5 text-sm text-muted">If you were here before, use the same name and password.</p>
          }
        >
          <p role="alert" class="min-h-5 text-sm text-danger">
            {problem()}
          </p>
        </Show>
        <Button type="submit" disabled={props.busy} class="w-full">
          Join
        </Button>
      </form>
      <p class="mt-4 text-[0.8125rem] text-faint">
        The link works once, until {formatInstant(props.offer.expiresAt)}.
      </p>
    </>
  )
}
