import { createSignal } from 'solid-js'

const [now, setNow] = createSignal(Date.now())

/** The time to the minute, for texts such as "3 minutes ago". */
export { now }

export function keepTime() {
  const timer = setInterval(() => setNow(Date.now()), 30_000)
  return () => clearInterval(timer)
}
