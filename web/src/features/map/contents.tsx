import { createMemo, createSignal, For, Show } from 'solid-js'
import { Input } from '~/components/ui/field'
import { type MapModel, type Name, type Place, type Region, type Thing, titleOf } from '~/map/model'
import { type Tone, toneAt } from '~/map/palette'
import { plural } from '~/lib/words'
import { kindIcon } from './words'

/** Everything on the map as a list, for finding something by its name. */
export function Contents(props: {
  model: MapModel
  tones: Tone[]
  selected: Thing | null
  onSelect: (thing: Thing) => void
}) {
  const [text, setText] = createSignal('')
  const found = createMemo(() => search(props.model, text()))
  const regions = createMemo(() => [...props.model.regions].sort((a, b) => b.places.length - a.places.length))
  return (
    <div class="flex min-h-0 flex-col">
      <div class="p-2.5">
        <Input
          type="search"
          aria-label="Find on the map"
          placeholder="Find a file or name"
          class="h-9 text-sm"
          value={text()}
          onInput={(event) => setText(event.currentTarget.value)}
          onKeyDown={(event) => {
            const first = found()[0]
            if (event.key === 'Enter' && first) props.onSelect(first)
          }}
        />
      </div>
      <div class="min-h-0 overflow-y-auto px-1.5 pb-2">
        <Show
          when={text().trim()}
          fallback={
            <ul>
              <For each={regions()}>
                {(region) => (
                  <RegionEntry
                    region={region}
                    tone={toneAt(props.tones, region.tone)}
                    selected={props.selected}
                    onSelect={props.onSelect}
                  />
                )}
              </For>
            </ul>
          }
        >
          <ul aria-label="Found">
            <For
              each={found()}
              fallback={<li class="px-2 py-1.5 text-sm text-muted">Nothing by that name.</li>}
            >
              {(thing) => (
                <li>
                  <Entry
                    thing={thing}
                    selected={props.selected}
                    onSelect={props.onSelect}
                    withPath
                    tones={props.tones}
                  />
                </li>
              )}
            </For>
          </ul>
        </Show>
      </div>
    </div>
  )
}

function RegionEntry(props: {
  region: Region
  tone: Tone
  selected: Thing | null
  onSelect: (thing: Thing) => void
}) {
  const [open, setOpen] = createSignal(false)
  const files = createMemo(() => [...props.region.places].sort((a, b) => b.weight - a.weight))
  const isSelected = () => props.selected?.kind === 'region' && props.selected.region === props.region
  return (
    <li>
      <div
        class={[
          'flex items-center rounded-sm transition-colors hover:bg-wash',
          { 'bg-wash-strong': isSelected() },
        ]}
      >
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-2.5 py-1.5 pl-2 text-left text-sm"
          onClick={() => props.onSelect({ kind: 'region', region: props.region })}
        >
          <span class="size-2.5 shrink-0 rounded-full" style={{ background: props.tone.strong }} />
          <span class="truncate font-medium">{props.region.name}</span>
          <span class={['figures ml-auto text-[0.8125rem]', isSelected() ? 'text-muted' : 'text-faint']}>
            {props.region.places.length}
          </span>
        </button>
        <button
          type="button"
          aria-expanded={open() ? 'true' : 'false'}
          aria-label={`Files of ${props.region.name}`}
          class="flex size-8 shrink-0 items-center justify-center rounded-sm text-faint hover:text-foreground"
          onClick={() => setOpen(!open())}
        >
          <i
            class={['icon-[lucide--chevron-right] size-4 transition-transform', { 'rotate-90': open() }]}
            aria-hidden="true"
          />
        </button>
      </div>
      <Show when={open()}>
        <ul class="mb-1.5 ml-3 border-l pl-1.5">
          <For each={files()}>
            {(place) => (
              <li>
                <Entry thing={{ kind: 'place', place }} selected={props.selected} onSelect={props.onSelect} />
              </li>
            )}
          </For>
        </ul>
      </Show>
    </li>
  )
}

/** One line for a region, a file or a name. */
export function Entry(props: {
  thing: Thing
  selected?: Thing | null
  onSelect: (thing: Thing) => void
  withPath?: boolean
  tones?: Tone[]
  /** How it is linked, in a word or two. */
  note?: string
}) {
  const text = () => {
    const { thing } = props
    if (thing.kind === 'region')
      return { name: thing.region.name, path: plural(thing.region.places.length, 'file') }
    if (thing.kind === 'place')
      return { name: titleOf(thing.place), path: thing.place.outside ? '' : thing.place.key }
    return { name: thing.name.name, path: thing.name.place.key }
  }
  const place = (): Place | null =>
    props.thing.kind === 'place'
      ? props.thing.place
      : props.thing.kind === 'name'
        ? props.thing.name.place
        : null
  const isSelected = () => {
    const { thing, selected } = props
    if (thing.kind === 'place') return selected?.kind === 'place' && selected.place === thing.place
    return thing.kind === 'name' && selected?.kind === 'name' && selected.name === thing.name
  }
  return (
    <button
      type="button"
      class={[
        'flex w-full items-start gap-2 rounded-sm px-2 py-1 text-left text-sm transition-colors hover:bg-wash',
        { 'bg-wash-strong': isSelected() },
      ]}
      onClick={() => props.onSelect(props.thing)}
    >
      <Show when={props.thing.kind === 'name' && props.thing.name}>
        {(name: () => Name) => (
          <i class={[kindIcon(name().kind), 'mt-[0.2rem] size-3.5 shrink-0 text-faint']} aria-hidden="true" />
        )}
      </Show>
      <Show when={props.tones && place()}>
        {(place) => (
          <span
            class="mt-[0.4rem] size-2 shrink-0 rounded-full"
            style={{ background: toneAt(props.tones!, place().area.tone).strong }}
          />
        )}
      </Show>
      <span class="min-w-0 flex-1">
        <span class="block truncate">{text().name}</span>
        <Show when={props.withPath && text().path}>
          <span class="code block truncate text-faint">{text().path}</span>
        </Show>
      </span>
      <Show when={props.note}>
        <span class="max-w-[45%] shrink-0 truncate text-[0.8125rem] text-faint">{props.note}</span>
      </Show>
    </button>
  )
}

const MAX_FOUND = 40

function search(model: MapModel, text: string): Thing[] {
  const wanted = text.trim().toLowerCase()
  if (!wanted) return []
  const found: { thing: Thing; rank: number }[] = []
  const rank = (name: string, more: string, weight: number) => {
    const at = name.toLowerCase().indexOf(wanted)
    if (at === 0) return 100 + weight
    if (at > 0) return 60 + weight
    return more.toLowerCase().includes(wanted) ? 20 + weight : -1
  }
  const add = (thing: Thing, value: number) => value >= 0 && found.push({ thing, rank: value })
  for (const region of model.regions) add({ kind: 'region', region }, rank(region.name, '', 30))
  for (const place of model.places) {
    const { key, name, summary, weight } = place
    add(
      { kind: 'place', place },
      Math.max(rank(titleOf(place), `${key} ${summary}`, 10 + weight), rank(name, '', 8 + weight)),
    )
  }
  for (const name of model.names) {
    const last = name.name.split(/::|\./).at(-1) ?? name.name
    add({ kind: 'name', name }, Math.max(rank(last, '', name.public ? 4 : 0), rank(name.name, '', 0)))
  }
  return found
    .sort((a, b) => b.rank - a.rank)
    .slice(0, MAX_FOUND)
    .map(({ thing }) => thing)
}
