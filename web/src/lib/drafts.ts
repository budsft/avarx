import { createSignal, flush } from 'solid-js'
import { ApiError, errorMessage } from '~/api/client'

/** A stored text, and when it was saved. */
export type Stored<T> = { text: T; at: number | null }

/** A text while somebody writes it. */
type Draft<T> = { began: T; now: T; at: number | null }

export type Drafting<T extends object> = Omit<ReturnType<typeof createDraft<T, never>>, 'begin'>

/**
 * Keeps what somebody writes until it is saved. The server refuses to save
 * over a change they have not seen; then both texts are here to compare.
 */
export function createDraft<T extends object, Result = unknown>(options: {
  /** What a new text begins with. Others begin with `begin`. */
  initial?: () => T
  /** Saves the text. `at` is when the one it began from was saved. */
  save: (text: T, at: number | null) => Promise<Result>
  /** Goes on after saving, for example to the new page. */
  saved?: (result: Result) => Promise<unknown>
  /** What is stored now. Only asked when somebody else was faster. */
  stored?: () => Promise<Stored<T>>
}) {
  const [draft, setDraft] = createSignal<Draft<T> | null>(() => {
    const text = options.initial?.()
    return text ? { began: text, now: text, at: null } : null
  })
  const [theirs, setTheirs] = createSignal<Stored<T> | null>(null)
  const [problem, setProblem] = createSignal('')
  const [busy, setBusy] = createSignal(false)

  const close = () => {
    setDraft(null)
    setTheirs(null)
    setProblem('')
  }
  const send = async (at: number | null) => {
    const current = draft()
    if (!current || busy()) return
    setBusy(true)
    setProblem('')
    try {
      const result = await options.save(current.now, at)
      // Nothing can be lost any more, so nobody is asked about it on the way.
      setDraft({ began: current.now, now: current.now, at })
      flush()
      await options.saved?.(result)
      close()
    } catch (error) {
      const isLate = error instanceof ApiError && error.code === 'changed_meanwhile'
      if (isLate && options.stored) setTheirs(await options.stored())
      else setProblem(errorMessage(error))
    } finally {
      setBusy(false)
    }
  }
  return {
    draft,
    theirs,
    problem,
    busy,
    begin: ({ text, at }: Stored<T>) => {
      close()
      setDraft({ began: text, now: text, at })
    },
    change: (part: Partial<T>) =>
      void setDraft((current) => current && { ...current, now: { ...current.now, ...part } }),
    isChanged: () => {
      const current = draft()
      return current !== null && JSON.stringify(current.began) !== JSON.stringify(current.now)
    },
    save: () => send(draft()?.at ?? null),
    /** Saves over what somebody else has written meanwhile. */
    insist: () => send(theirs()?.at ?? null),
    /** Goes on writing after a refusal. */
    dismiss: () => void setTheirs(null),
    close,
  }
}
