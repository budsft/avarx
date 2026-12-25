import { Color } from 'three'
import { rgb } from './palette'

/**
 * A colour as light is added up in, which is what shaders work with. It is not
 * in the palette, because that is also used where no map is, and three is large.
 */
export const linear = (css: string) => new Color().setRGB(...rgb(css)).convertSRGBToLinear()
