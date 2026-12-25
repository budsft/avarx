import { createEffect, onSettled } from 'solid-js'
import type { ProjectCard } from '~/api/types'
import { look } from '~/lib/session'
import { createMediaQuery } from '~/lib/media-query'
import { token, tonesOf, toneAt } from '~/map/palette'

/** The map of a project in small, drawn from the places of its files. */
export function Sketch(props: { files: ProjectCard['sketch']; class?: string }) {
  let canvas!: HTMLCanvasElement
  const isDark = createMediaQuery('(prefers-color-scheme: dark)')
  const paint = () =>
    draw(
      canvas,
      props.files,
      tonesOf(look().theme, look().mode === 'dark' || (look().mode === 'system' && isDark())),
    )
  onSettled(() => {
    const observer = new ResizeObserver(() => paint())
    observer.observe(canvas)
    return () => observer.disconnect()
  })
  createEffect(
    () => [props.files, look().theme, look().mode, isDark()],
    // The colours are there after the page has taken over the theme.
    () => void requestAnimationFrame(paint),
  )
  return <canvas ref={(element) => (canvas = element)} class={props.class} aria-hidden="true" />
}

function draw(canvas: HTMLCanvasElement, files: ProjectCard['sketch'], tones: ReturnType<typeof tonesOf>) {
  const { clientWidth: width, clientHeight: height } = canvas
  const context = canvas.getContext('2d')
  if (!context || !width || !height) return
  const ratio = Math.min(2, window.devicePixelRatio || 1)
  canvas.width = width * ratio
  canvas.height = height * ratio
  if (!files.length) return
  const [left, right] = [
    Math.min(...files.map(([x, , r]) => x - r)),
    Math.max(...files.map(([x, , r]) => x + r)),
  ]
  const [top, bottom] = [
    Math.min(...files.map(([, y, r]) => y - r)),
    Math.max(...files.map(([, y, r]) => y + r)),
  ]
  const margin = 16
  const scale = Math.min(1.4, (width - 2 * margin) / (right - left), (height - 2 * margin) / (bottom - top))
  context.setTransform(
    ratio * scale,
    0,
    0,
    ratio * scale,
    ratio * (width / 2 - ((left + right) / 2) * scale),
    ratio * (height / 2 - ((top + bottom) / 2) * scale),
  )
  const circle = (x: number, y: number, r: number) => {
    context.beginPath()
    context.arc(x, y, r, 0, Math.PI * 2)
  }
  // The ground of the regions first, as one shape for each colour.
  for (const [x, y, r, tone] of files) {
    context.fillStyle = toneAt(tones, tone).soft
    circle(x, y, r + 22)
    context.fill()
  }
  for (const [x, y, r, tone, state] of files) {
    const { strong } = toneAt(tones, tone)
    circle(x, y, Math.max(r, 2 / scale))
    if (state === 0) {
      context.strokeStyle = strong
      context.lineWidth = 1.2 / scale
      context.stroke()
    } else {
      context.fillStyle = strong
      context.fill()
    }
    if (state === 2) {
      context.fillStyle = token('--mark')
      circle(x + r * 0.7, y - r * 0.7, 2.6 / scale)
      context.fill()
    }
  }
}
