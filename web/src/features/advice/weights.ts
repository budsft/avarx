import type { Advice, Weight } from '~/api/types'
import type { Flag } from '~/map/labels'

/** How much a piece of advice matters, the most first. */
export const weights: { weight: Weight; title: string; icon: string }[] = [
  { weight: 'fix', title: 'Worth fixing', icon: 'icon-[lucide--triangle-alert]' },
  { weight: 'improve', title: 'Could be better', icon: 'icon-[lucide--sprout]' },
  { weight: 'know', title: 'Good to know', icon: 'icon-[lucide--lightbulb]' },
]

export const isSettled = ({ state }: Advice) => state === 'done' || state === 'dropped'

/** Whether there is still something to do about it. */
export const isToDo = (advice: Advice) => !isSettled(advice) && advice.weight !== 'know'

/** What to say to an AI. */
export const sentence = (number: number) => `Look into advice ${number} from Avarx.`

/** Whether a piece is about a file, or about something in it. */
export const isAbout = ({ places }: Advice, key: string) =>
  places.some((place) => place.key === key || place.key.startsWith(`${key}#`))

/**
 * The files that somebody should look at, with how much that matters. Only
 * what has something to do is marked, or the mark would mean nothing.
 */
export function flagsOf(advice: Advice[]): Map<string, Flag> {
  const flags = new Map<string, Flag>()
  for (const piece of advice.filter(isToDo)) {
    for (const { key } of piece.places) {
      const file = key.split('#')[0]!
      if (piece.weight === 'fix' || !flags.has(file)) flags.set(file, piece.weight as Flag)
    }
  }
  return flags
}
