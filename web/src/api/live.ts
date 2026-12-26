import { queryClient } from './queries'
import type { ServerEvent, Topic } from './types'

/** Which queries can show something of a topic. With a project, only that one's. */
const affected: Record<Topic, string[]> = {
  projects: ['projects', 'project', 'skills', 'suggestions', 'reports', 'waiting'],
  map: ['map', 'projects'],
  varchive: ['varchive', 'projects'],
  rules: ['rules', 'suggestions'],
  skills: ['skills', 'suggestions'],
  suggestions: ['suggestions', 'waiting'],
  plans: ['plans', 'projects', 'suggestions', 'waiting'],
  advice: ['advice'],
  vardrobe: ['vardrobe'],
  routines: ['routines', 'reports', 'suggestions', 'waiting'],
  tokens: ['tokens'],
  resync: [],
  connected: [],
}

function handle(event: ServerEvent) {
  if (event.topic === 'resync') {
    void queryClient.invalidateQueries()
    return
  }
  for (const name of affected[event.topic]) {
    void queryClient.invalidateQueries({
      queryKey: [name],
      // The second part of a key is the project, where there is one.
      predicate: ({ queryKey }) =>
        event.project === null || queryKey.length < 2 || queryKey[1] === event.project,
    })
  }
  if (event.topic !== 'tokens') void queryClient.invalidateQueries({ queryKey: ['activity'] })
}

/** How long a tab may be out of sight before it stops listening. */
const PATIENCE = 10_000

/**
 * Follows the server's events until the returned function is called. `seen`
 * is the number of the last event the page already knows about.
 *
 * Hidden tabs let go of their connection: over plain HTTP, a browser opens
 * only six to a server, and pages in further tabs would wait for ever.
 */
export function followEvents(seen: number) {
  let source: EventSource | undefined
  let leaving: ReturnType<typeof setTimeout> | undefined

  const connect = () => {
    source = new EventSource('/api/events')
    source.addEventListener('message', (message) => {
      const event = JSON.parse(message.data as string) as ServerEvent
      const number = Number(message.lastEventId)
      if (event.topic !== 'connected') handle(event)
      else if (number !== seen) handle({ topic: 'resync', project: null })
      seen = number
    })
  }
  const disconnect = () => {
    source?.close()
    source = undefined
  }
  const follow = () => {
    clearTimeout(leaving)
    if (document.visibilityState === 'hidden') leaving = setTimeout(disconnect, PATIENCE)
    else if (!source) connect()
  }
  follow()
  document.addEventListener('visibilitychange', follow)
  return () => {
    document.removeEventListener('visibilitychange', follow)
    clearTimeout(leaving)
    disconnect()
  }
}
