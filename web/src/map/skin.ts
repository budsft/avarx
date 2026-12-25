import type { WebGLRenderer } from 'three'
import type { Camera } from './camera'
import type { Flag, Label } from './labels'
import type { Link, MapModel, Name, Place, Region, Thing } from './model'
import type { Tone } from './palette'

/** What is selected or pointed at, and everything that belongs to it. */
export type Focus = {
  thing: Thing
  /** Whether it is selected. Otherwise the pointer is only passing by. */
  firm: boolean
  region: Region | null
  places: Set<Place>
  names: Set<Name>
  links: Link[]
}

export type Frame = {
  camera: Camera
  /** Seconds since the map was opened, and since the last frame. */
  time: number
  delta: number
  /** Whether things may move by themselves. */
  lively: boolean
}

/**
 * How a theme draws a map. A skin gets the same model, camera and focus as any
 * other, so that changing the theme changes nothing but the looks.
 */
export interface Skin {
  /** How far the camera leans, in radians from straight above. */
  readonly tilt: number
  /** How far the picture reaches beyond the regions, in units of the map. */
  readonly reach: number
  /** From this radius in pixels, a file shows the names inside of it. */
  readonly opens: number
  /** How much wider it writes the names of regions than all others. */
  readonly titles: number
  build(model: MapModel, tones: Tone[]): void
  focus(focus: Focus | null): void
  /** Draws a frame. Says whether another one is needed even if nothing moves. */
  draw(renderer: WebGLRenderer, frame: Frame): boolean
  /** What is under a point of the screen, if the ground alone does not tell. */
  pick?(camera: Camera, x: number, y: number): Place | null
  /** Where on the ground the pointer is, or nothing when it is gone. */
  point?(at: { x: number; y: number } | null): void
  /** How high things stand. Their labels are above them then, and not below. */
  height?(place: Place): number
  label(label: Label, context: CanvasRenderingContext2D): void
  /** Marks a file that there is advice on. The size is half of its height. */
  flag(flag: Flag, x: number, y: number, size: number, context: CanvasRenderingContext2D): void
  /** Fonts have to be there before the first label is measured. */
  readonly fonts: string[]
  resize(width: number, height: number, ratio: number): void
  dispose(): void
}
