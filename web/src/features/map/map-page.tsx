import { useQuery } from '@tanstack/solid-query'
import { useNavigate, useParams, useSearch } from '@tanstack/solid-router'
import { createMemo, createSignal, Show } from 'solid-js'
import { adviceQuery, mapQuery, projectQuery } from '~/api/queries'
import { Async, Empty, Page } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { flagsOf } from '~/features/advice/weights'
import { createMediaQuery } from '~/lib/media-query'
import { look } from '~/lib/session'
import { plural } from '~/lib/words'
import { keyOf, MapModel, type Thing } from '~/map/model'
import { tonesOf } from '~/map/palette'
import { Contents } from './contents'
import { Details, HoverCard } from './details'
import { type Controls, MapCanvas } from './map-canvas'
import { useTitle } from '~/lib/title'

export function MapPage() {
  const params = useParams({ from: '/$project' })
  return (
    <Async problem="The map could not be loaded">
      <LoadedMap slug={params().project} />
    </Async>
  )
}

function LoadedMap(props: { slug: string }) {
  const map = useQuery(() => mapQuery(props.slug))
  const project = useQuery(() => projectQuery(props.slug))
  const advice = useQuery(() => adviceQuery(props.slug))
  const search = useSearch({ from: '/$project/' })
  useTitle(() => [project.data.name])
  const navigate = useNavigate()
  const model = createMemo(() => new MapModel(map.data))
  const selected = createMemo(() => {
    const { at } = search()
    return at ? model().find(at) : null
  })
  const select = (thing: Thing | null) =>
    void navigate({
      to: '/$project',
      params: { project: props.slug },
      search: { at: thing ? keyOf(thing) : undefined },
      resetScroll: false,
    })

  const [hover, setHover] = createSignal<{ thing: Thing; x: number; y: number } | null>(null)
  const [controls, setControls] = createSignal<Controls | null>(null)
  const [problem, setProblem] = createSignal('')
  const isWide = createMediaQuery('(min-width: 80rem)')
  const isDark = createMediaQuery('(prefers-color-scheme: dark)')
  const [listed, setListed] = createSignal<boolean | null>(null)
  const showList = () => listed() ?? isWide()
  const tones = createMemo(() =>
    tonesOf(look().theme, look().mode === 'dark' || (look().mode === 'system' && isDark())),
  )
  const isSmall = createMediaQuery('(max-width: 48rem)')
  const padding = createMemo(() => ({
    left: showList() && !isSmall() ? 280 : 0,
    right: selected() && !isSmall() ? 380 : 0,
    top: 12,
    bottom: selected() && isSmall() ? 320 : 12,
  }))

  return (
    <Show when={model().places.length > 0} fallback={<NotMapped />}>
      <div class="relative h-[calc(100dvh-var(--head))] overflow-hidden max-md:h-[calc(100dvh-var(--head)-4rem)]">
        <Show when={!problem()} fallback={<p class="p-8 text-muted">{problem()}</p>}>
          <MapCanvas
            model={model()}
            project={props.slug}
            selected={selected()}
            flags={flagsOf(advice.data)}
            padding={padding()}
            label={`Map of ${project.data.name}. Arrow keys move it, plus and minus zoom.`}
            onSelect={select}
            onHover={(thing, x, y) => setHover(thing && { thing, x, y })}
            onReady={(controls) => setControls(() => controls)}
            onProblem={setProblem}
          />
        </Show>

        <Show when={hover()}>{(at) => <HoverCard {...at()} advice={advice.data} />}</Show>

        <div class="pointer-events-none absolute inset-3 flex items-start justify-between gap-3 *:pointer-events-auto">
          <Show
            when={showList()}
            fallback={
              <Button variant="outline" size="sm" class="bg-raised" onClick={() => setListed(true)}>
                <i class="icon-[lucide--list-tree] size-4" aria-hidden="true" />
                Contents
              </Button>
            }
          >
            <section
              aria-label="Contents"
              class="panel flex max-h-full w-64 flex-col shadow-float max-md:max-h-[60%] max-md:w-full"
            >
              <header class="flex items-center justify-between border-b py-1.5 pl-3.5 pr-1.5">
                <Progress model={model()} />
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label="Close contents"
                  onClick={() => setListed(false)}
                >
                  <i class="icon-[lucide--panel-left-close] size-4" aria-hidden="true" />
                </Button>
              </header>
              <Contents model={model()} tones={tones()} selected={selected()} onSelect={select} />
            </section>
          </Show>
        </div>

        <Show when={selected()}>
          {(thing) => (
            <aside
              aria-label="Details"
              class="panel absolute! flex flex-col shadow-float max-md:inset-x-2 max-md:bottom-2 max-md:max-h-[55%] md:bottom-3 md:right-3 md:top-3 md:h-fit md:max-h-[calc(100%-1.5rem)] md:w-[22rem]"
            >
              <Details
                model={model()}
                project={project.data}
                tones={tones()}
                thing={thing()}
                onSelect={select}
              />
            </aside>
          )}
        </Show>

        <div
          role="group"
          aria-label="View"
          class={[
            'panel absolute! bottom-3 flex shadow-float transition-[right] duration-300 max-md:hidden',
            selected() ? 'right-[23.5rem]' : 'right-3',
          ]}
        >
          <Button variant="ghost" size="icon" aria-label="Closer" onClick={() => controls()?.zoom(1.6)}>
            <i class="icon-[lucide--plus] size-4" aria-hidden="true" />
          </Button>
          <Button variant="ghost" size="icon" aria-label="Farther" onClick={() => controls()?.zoom(1 / 1.6)}>
            <i class="icon-[lucide--minus] size-4" aria-hidden="true" />
          </Button>
          <Button variant="ghost" size="icon" aria-label="Whole map" onClick={() => controls()?.fit()}>
            <i class="icon-[lucide--maximize] size-4" aria-hidden="true" />
          </Button>
        </div>
      </div>
    </Show>
  )
}

/** How much of the project is described. */
function Progress(props: { model: MapModel }) {
  const counts = createMemo(() => {
    const files = props.model.places.filter(({ outside }) => !outside)
    const count = (state: string) => files.filter((place) => place.state === state).length
    return { all: files.length, unknown: count('unknown'), changed: count('changed') }
  })
  return (
    <p class="figures min-w-0 truncate text-sm font-medium">
      {plural(counts().all, 'file')}
      <span class="font-normal text-muted">
        {counts().unknown > 0
          ? `, ${counts().all - counts().unknown} described`
          : counts().changed > 0
            ? `, ${counts().changed} changed`
            : ''}
      </span>
    </p>
  )
}

function NotMapped() {
  return (
    <Page>
      <Empty
        title="Not mapped yet"
        message="Open this project with your AI and say “vibemap this”. The map appears here while it works."
      />
    </Page>
  )
}
