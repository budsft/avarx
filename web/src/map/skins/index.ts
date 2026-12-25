import type { Theme } from '~/api/types'
import type { Skin } from '../skin'

/** Each theme's way of drawing, loaded only when it is used. */
export async function loadSkin(_theme: Theme): Promise<Skin> {
  const { DiagramSkin } = await import('./diagram')
  return new DiagramSkin()
}
