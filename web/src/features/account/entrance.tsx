import type { JSX } from '@solidjs/web'
import { For, Show } from 'solid-js'
import { Logo } from '~/components/logo'
import { Field, Input } from '~/components/ui/field'

/** The frame of every page that is there before somebody is signed in. */
export function Entrance(props: { children: JSX.Element }) {
  return (
    <main class="grid min-h-dvh lg:grid-cols-[minmax(26rem,36rem)_1fr]">
      <div class="flex min-w-0 flex-col justify-center px-6 py-12 sm:px-14">
        <div class="mx-auto w-full max-w-sm">
          <Logo class="size-10" />
          {props.children}
        </div>
      </div>
      <Chart />
    </main>
  )
}

export function EntranceHead(props: { title: string; lead?: JSX.Element }) {
  return (
    <>
      <h1 class="display mt-7 text-4xl">{props.title}</h1>
      <Show when={props.lead}>
        <p class="mt-3 break-words text-muted">{props.lead}</p>
      </Show>
    </>
  )
}

/** Name and password, of an account that exists or of a new one. */
export function Credentials(props: { isNew: boolean }) {
  return (
    <>
      <Field label="Name">
        {({ id }) => (
          <Input
            id={id}
            name="username"
            required
            maxlength={64}
            autocomplete="username"
            autocapitalize="none"
            spellcheck={false}
          />
        )}
      </Field>
      <Field label="Password" hint={props.isNew ? 'At least 10 characters.' : undefined}>
        {({ id, describedBy }) => (
          <Input
            id={id}
            aria-describedby={describedBy}
            name="password"
            type="password"
            required
            minlength={props.isNew ? 10 : undefined}
            autocomplete={props.isNew ? 'new-password' : 'current-password'}
          />
        )}
      </Field>
    </>
  )
}

const places = [
  { x: 150, y: 170, r: 13, tone: 250 },
  { x: 235, y: 110, r: 9, tone: 250 },
  { x: 245, y: 215, r: 18, tone: 250 },
  { x: 330, y: 160, r: 8, tone: 250 },
  { x: 520, y: 120, r: 12, tone: 155 },
  { x: 600, y: 185, r: 20, tone: 155 },
  { x: 690, y: 130, r: 9, tone: 155 },
  { x: 665, y: 260, r: 11, tone: 155 },
  { x: 420, y: 360, r: 26, tone: 85 },
  { x: 330, y: 420, r: 10, tone: 85 },
  { x: 505, y: 430, r: 14, tone: 85 },
  { x: 175, y: 520, r: 16, tone: 300 },
  { x: 250, y: 600, r: 10, tone: 300 },
  { x: 120, y: 620, r: 8, tone: 300 },
  { x: 600, y: 560, r: 17, tone: 200 },
  { x: 690, y: 620, r: 10, tone: 200 },
  { x: 545, y: 655, r: 9, tone: 200 },
]
const ways = '0-1 0-2 2-3 1-3 3-4 4-5 5-6 5-7 7-10 2-8 8-5 8-9 8-10 2-9 9-11 11-12 11-13 10-14 14-15 14-16'
  .split(' ')
  .map((way) => way.split('-').map(Number) as [number, number])

/** A small chart of nowhere in particular, to show what this place is about. */
function Chart() {
  return (
    <div class="relative hidden overflow-hidden border-l bg-surface lg:block" aria-hidden="true">
      <svg viewBox="0 0 800 760" class="absolute inset-0 size-full" preserveAspectRatio="xMidYMid slice">
        <defs>
          <pattern id="graticule" width="80" height="80" patternUnits="userSpaceOnUse">
            <path d="M80 0H0V80" fill="none" stroke="var(--line)" />
          </pattern>
        </defs>
        <rect width="800" height="760" fill="url(#graticule)" />
        <For each={ways}>
          {([from, to]) => {
            const [a, b] = [places[from]!, places[to]!]
            const [mx, my] = [(a.x + b.x) / 2 + (b.y - a.y) * 0.12, (a.y + b.y) / 2 - (b.x - a.x) * 0.12]
            const marked = from === 8 || to === 8
            return (
              <path
                d={`M${a.x} ${a.y}Q${mx} ${my} ${b.x} ${b.y}`}
                fill="none"
                stroke={marked ? 'var(--mark)' : 'var(--line-strong)'}
                stroke-width={marked ? 2 : 1.4}
              />
            )
          }}
        </For>
        <For each={places}>
          {(place) => (
            <g>
              <circle cx={place.x} cy={place.y} r={place.r + 5} fill="var(--surface)" />
              <circle cx={place.x} cy={place.y} r={place.r} fill={`oklch(0.66 0.11 ${place.tone})`} />
            </g>
          )}
        </For>
        <g stroke="var(--on-mark)" stroke-width="5" stroke-linecap="round">
          <circle cx="420" cy="360" r="26" fill="var(--mark)" stroke="none" />
          <path d="m411 351 18 18m0-18-18 18" />
        </g>
      </svg>
    </div>
  )
}
