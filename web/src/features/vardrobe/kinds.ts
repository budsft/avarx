import type { PieceKind } from '~/api/types'

/** The sections of the Vardrobe, in the order they hang there. */
export const kinds: { kind: PieceKind; name: string; icon: string }[] = [
  { kind: 'button', name: 'Buttons', icon: 'icon-[lucide--mouse-pointer-click]' },
  { kind: 'input', name: 'Inputs', icon: 'icon-[lucide--text-cursor-input]' },
  { kind: 'dialog', name: 'Dialogs', icon: 'icon-[lucide--app-window]' },
  { kind: 'menu', name: 'Menus', icon: 'icon-[lucide--square-menu]' },
  { kind: 'navigation', name: 'Navigation', icon: 'icon-[lucide--compass]' },
  { kind: 'card', name: 'Cards', icon: 'icon-[lucide--wallet-cards]' },
  { kind: 'list', name: 'Lists', icon: 'icon-[lucide--list]' },
  { kind: 'media', name: 'Media', icon: 'icon-[lucide--image-play]' },
  { kind: 'feedback', name: 'Feedback', icon: 'icon-[lucide--bell]' },
  { kind: 'loading', name: 'Loading', icon: 'icon-[lucide--loader]' },
  { kind: 'chart', name: 'Charts', icon: 'icon-[lucide--chart-spline]' },
  { kind: 'text', name: 'Text', icon: 'icon-[lucide--type]' },
  { kind: 'layout', name: 'Layout', icon: 'icon-[lucide--layout-panel-left]' },
  { kind: 'effect', name: 'Effects', icon: 'icon-[lucide--sparkles]' },
  { kind: 'other', name: 'Other', icon: 'icon-[lucide--shapes]' },
]

export const kindOf = (kind: PieceKind) => kinds.find((other) => other.kind === kind)!

/** `007`, the way numbers of a collection are written. */
export const numbered = (number: number) => String(number).padStart(3, '0')
