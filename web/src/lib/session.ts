import { createSignal } from 'solid-js'
import { errorMessage, get, put, whenSignedOut } from '~/api/client'
import type { AccountState, Bootstrap, Look } from '~/api/types'
import { notifyError } from './notify'

const [bootstrap, setBootstrap] = createSignal<Bootstrap | null>(null)

export { bootstrap }

/** The server puts this into the page; the dev server does not. */
export async function loadSession() {
  const inline = document.getElementById('bootstrap')?.textContent
  setBootstrap(inline ? (JSON.parse(inline) as Bootstrap) : await get<Bootstrap>('/bootstrap'))
  whenSignedOut(() => {
    if (bootstrap()?.account.state === 'signed-in') void refreshSession()
  })
}

export async function refreshSession() {
  const next = await get<Bootstrap>('/bootstrap')
  setBootstrap(next)
  return next
}

type Me = Extract<AccountState, { state: 'signed-in' }>

/** Who is signed in. Only read this inside the signed-in app. */
export function me(): Me {
  const account = bootstrap()?.account
  if (account?.state !== 'signed-in') throw new Error('Nobody is signed in.')
  return account
}

export const mayEdit = () => me().role !== 'viewer'
export const isOwner = () => me().role === 'owner'

export const look = (): Look => bootstrap()?.look ?? { theme: 'default', mode: 'system', ambience: true }

/** Changes how the app looks at once, and keeps it for this account. */
export async function changeLook(change: Partial<Look>) {
  const before = look()
  const next = { ...before, ...change }
  const set = (value: Look) => setBootstrap((current) => (current ? { ...current, look: value } : current))
  set(next)
  try {
    await put('/account/look', next)
  } catch (error) {
    set(before)
    notifyError(errorMessage(error))
  }
}
