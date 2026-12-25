import { For } from 'solid-js'
import type { Theme } from '~/api/types'

/** A corner of a map in a theme's own colours. */
export function ThemeSample(props: { theme: Theme }) {
  return (
    <span
      data-theme={props.theme}
      data-mode={props.theme === 'default' ? document.documentElement.dataset.mode : undefined}
      class="block bg-background text-foreground"
      aria-hidden="true"
    >
      <svg viewBox="0 0 320 200" class="block w-full">
        {props.theme === 'default' ? <Diagram /> : props.theme === 'atlas' ? <World /> : <City />}
      </svg>
    </span>
  )
}

const Diagram = () => (
  <>
    <path d="M38 62c10-34 74-40 98-12s8 70-26 78-82-32-72-66Z" fill="oklch(0.66 0.11 250 / 0.16)" />
    <path d="M196 70c22-30 82-20 90 14s-24 66-58 60-52-46-32-74Z" fill="oklch(0.66 0.11 155 / 0.18)" />
    <g fill="none" stroke="var(--line-strong)" stroke-width="1.5">
      <path d="M70 76 108 98M108 98 92 60M108 98q56-34 122-4M230 94l28 20M230 94l10-26" />
    </g>
    <path d="M108 98q40 60 122-4" fill="none" stroke="var(--mark)" stroke-width="2" />
    <g fill="oklch(0.62 0.12 250)">
      <circle cx="70" cy="76" r="8" />
      <circle cx="92" cy="60" r="5" />
    </g>
    <g fill="oklch(0.6 0.12 155)">
      <circle cx="230" cy="94" r="11" />
      <circle cx="258" cy="114" r="6" />
      <circle cx="240" cy="68" r="5" />
    </g>
    <circle cx="108" cy="98" r="11" fill="var(--mark)" />
    <path d="m104 94 8 8m0-8-8 8" stroke="var(--on-mark)" stroke-width="2.4" stroke-linecap="round" />
  </>
)

const World = () => (
  <>
    <rect width="320" height="200" fill="oklch(0.2 0.025 230)" />
    <path
      d="M-10 60c40-40 90-20 130-34s90-30 130 4 80 30 80 60-10 90-60 84-70-20-120-10-120 10-150-20-30-64-10-84Z"
      fill="oklch(0.3 0.045 120)"
    />
    <path d="M150 30c40-20 110-10 130 30s-10 70-50 76-90-10-96-46 0-50 16-60Z" fill="oklch(0.38 0.06 68)" />
    <g fill="oklch(0.24 0.035 135)">
      <path d="m44 92 9-22 9 22ZM64 104l8-20 8 20ZM36 116l8-19 8 19ZM92 84l7-18 7 18Z" />
    </g>
    <g fill="oklch(0.5 0.05 70)" stroke="oklch(0.22 0.03 60)" stroke-width="1.5">
      <path d="m214 84 18-34 18 34ZM240 92l14-26 14 26Z" />
    </g>
    <path
      d="M76 128q40-24 74-10t62-20"
      fill="none"
      stroke="oklch(0.8 0.1 78)"
      stroke-width="2"
      stroke-dasharray="1 6"
      stroke-linecap="round"
    />
    <g fill="oklch(0.2 0.03 60)" stroke="oklch(0.78 0.1 78)" stroke-width="2">
      <circle cx="76" cy="128" r="8" />
      <circle cx="150" cy="118" r="11" />
      <circle cx="212" cy="98" r="8" />
    </g>
    <circle cx="150" cy="118" r="4.5" fill="oklch(0.85 0.14 76)" />
    <g fill="oklch(0.62 0.02 240 / 0.5)">
      <ellipse cx="300" cy="170" rx="70" ry="34" />
      <ellipse cx="250" cy="192" rx="80" ry="26" />
      <ellipse cx="20" cy="188" rx="60" ry="26" />
    </g>
  </>
)

const towers = [
  [18, 92, 26, 0],
  [50, 58, 22, 1],
  [78, 104, 30, 0],
  [114, 36, 28, 2],
  [148, 82, 24, 1],
  [178, 62, 30, 0],
  [214, 100, 24, 2],
  [244, 48, 26, 1],
  [276, 86, 30, 0],
] as const
const neon = ['oklch(0.87 0.145 202)', 'oklch(0.7 0.255 352)', 'oklch(0.91 0.18 102)']

const City = () => (
  <>
    <rect width="320" height="200" fill="oklch(0.15 0.05 288)" />
    <ellipse cx="160" cy="172" rx="190" ry="46" fill="oklch(0.6 0.22 330 / 0.22)" />
    <For each={towers}>
      {([x, y, width, tone]) => (
        <g>
          <rect x={x} y={y} width={width} height={168 - y} fill="oklch(0.21 0.06 285)" />
          <rect x={x} y={y} width={width} height="2.5" fill={neon[tone]} />
          <path
            d={`M${x + 5} ${y + 12}V166M${x + width - 5} ${y + 20}V166`}
            stroke={neon[tone]}
            stroke-width="3"
            stroke-dasharray="3 6"
            opacity="0.65"
          />
        </g>
      )}
    </For>
    <path d="M0 168h320" stroke={neon[0]} stroke-width="1.5" />
    <path d="M60 60q80-50 190-10" fill="none" stroke={neon[1]} stroke-width="2" stroke-dasharray="14 9" />
    <g stroke="oklch(0.85 0.08 215 / 0.35)" stroke-width="1">
      <path d="m30 20-6 22M96 60l-6 22M170 16l-6 22M232 66l-6 22M300 30l-6 22M136 120l-6 22M262 136l-6 22" />
    </g>
  </>
)
