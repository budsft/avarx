import { createEffect, createSignal, onSettled } from 'solid-js'
import { MapEngine } from '~/map/engine'
import type { Padding } from '~/map/camera'
import type { Flag } from '~/map/labels'
import type { MapModel, Thing } from '~/map/model'
import { tonesOf } from '~/map/palette'
import { loadSkin } from '~/map/skins'
import { createMediaQuery } from '~/lib/media-query'
import { look } from '~/lib/session'

export type Controls = Pick<MapEngine, 'fit' | 'zoom' | 'show'>

/** The drawn map. It follows its props, and tells what is pressed or pointed at. */
export function MapCanvas(props: {
  model: MapModel
  /** Changes with the project, so that another map is shown from its middle. */
  project: string
  selected: Thing | null
  /** Files that there is advice on, by their path. */
  flags: ReadonlyMap<string, Flag>
  padding: Padding
  label: string
  onSelect: (thing: Thing | null) => void
  onHover: (thing: Thing | null, x: number, y: number) => void
  onReady: (controls: Controls) => void
  onProblem: (message: string) => void
}) {
  let host!: HTMLDivElement
  const [engine, setEngine] = createSignal<MapEngine | null>(null)
  const isDark = createMediaQuery('(prefers-color-scheme: dark)')

  onSettled(() => {
    let created: MapEngine
    try {
      created = new MapEngine(
        host,
        {
          onSelect: (thing) => props.onSelect(thing),
          onHover: (thing, x, y) => props.onHover(thing, x, y),
        },
        () => matchMedia('(prefers-reduced-motion: reduce)').matches,
      )
    } catch {
      props.onProblem('This browser cannot draw maps, because it has no WebGL. The list still works.')
      return
    }
    setEngine(created)
    props.onReady(created)
    return () => created.dispose()
  })

  createEffect(
    () => ({ engine: engine(), padding: props.padding }),
    ({ engine, padding }) => engine?.setPadding(padding),
  )
  let shown = ''
  createEffect(
    () => ({ engine: engine(), model: props.model, project: props.project }),
    ({ engine, model, project }) => {
      if (!engine) return
      engine.setModel(model, project === shown)
      shown = project
    },
  )
  createEffect(
    () => ({ engine: engine(), theme: look().theme, mode: look().mode, system: isDark() }),
    ({ engine, theme, mode, system }) => {
      if (!engine) return
      let stale = false
      void loadSkin(theme).then((skin) => {
        if (stale) skin.dispose()
        else engine.setSkin(skin, tonesOf(theme, mode === 'dark' || (mode === 'system' && system)))
      })
      return () => {
        stale = true
      }
    },
  )
  createEffect(
    () => ({ engine: engine(), flags: props.flags }),
    ({ engine, flags }) => engine?.setFlags(flags),
  )
  createEffect(
    () => ({ engine: engine(), ambience: look().ambience }),
    ({ engine, ambience }) => engine?.setLively(ambience),
  )
  createEffect(
    () => ({ engine: engine(), selected: props.selected }),
    ({ engine, selected }) => {
      engine?.select(selected)
      if (selected) engine?.show(selected)
    },
  )

  return (
    <div
      ref={(element) => (host = element)}
      role="application"
      aria-label={props.label}
      tabindex="0"
      class="absolute inset-0 cursor-grab touch-none select-none overflow-hidden font-sans outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 data-[dragging=true]:cursor-grabbing data-[pointing=true]:cursor-pointer"
    />
  )
}
