import type { Theme } from '~/api/types'
import type { Skin } from '../skin'

/** Each theme's way of drawing, loaded only when it is used. */
export async function loadSkin(theme: Theme): Promise<Skin> {
  if (theme === 'atlas') {
    const { AtlasSkin } = await import('./atlas')
    return new AtlasSkin()
  }
  if (theme === 'cyberpunk') {
    const { CitySkin } = await import('./city')
    return new CitySkin()
  }
  const { DiagramSkin } = await import('./diagram')
  return new DiagramSkin()
}
