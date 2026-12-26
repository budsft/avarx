import type { JSX } from '@solidjs/web'
import { useQuery } from '@tanstack/solid-query'
import { Link as PageLink } from '@tanstack/solid-router'
import { createMemo, createSignal, For, Loading, Match, Show, Switch } from 'solid-js'
import { errorMessage, put } from '~/api/client'
import { adviceQuery, queryClient, vardrobeQuery, varchiveQuery } from '~/api/queries'
import type { Advice, Project } from '~/api/types'
import { Path } from '~/components/path'
import { Button } from '~/components/ui/button'
import { Field, Input, Textarea } from '~/components/ui/field'
import { isAbout, isSettled, isToDo } from '~/features/advice/weights'
import { notifyError } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { plural } from '~/lib/words'
import {
  type Link,
  type MapModel,
  type Name,
  type Place,
  type Region,
  shortName,
  type Thing,
  titleOf,
} from '~/map/model'
import { type Tone, toneAt } from '~/map/palette'
import { Entry } from './contents'
import { kindIcon, languageName, linkWords, sourceLink } from './words'

type Props = {
  model: MapModel
  project: Project
  tones: Tone[]
  onSelect: (thing: Thing | null) => void
}

/** Everything about what is selected, and the ways on from there. */
export function Details(props: Props & { thing: Thing }) {
  const region = () => {
    const { thing } = props
    if (thing.kind === 'region') return thing.region
    return thing.kind === 'place' ? thing.place.area : thing.name.place.area
  }
  return (
    <>
      <div class="flex items-center justify-between gap-3 border-b py-1.5 pl-4 pr-1.5">
        <button
          type="button"
          class="flex min-w-0 items-center gap-2 text-sm text-muted transition-colors hover:text-foreground"
          onClick={() => props.onSelect({ kind: 'region', region: region() })}
        >
          <span
            class="size-2.5 shrink-0 rounded-full"
            style={{ background: toneAt(props.tones, region().tone).strong }}
          />
          <span class="truncate">{props.thing.kind === 'region' ? 'Region' : region().name}</span>
        </button>
        <Button variant="ghost" size="icon-sm" aria-label="Close" onClick={() => props.onSelect(null)}>
          <i class="icon-[lucide--x] size-4" aria-hidden="true" />
        </Button>
      </div>
      <div class="min-h-0 overflow-y-auto px-4 pb-5 pt-4">
        <Switch>
          <Match when={props.thing.kind === 'region' && props.thing.region}>
            {(region) => <RegionDetails {...props} region={region()} />}
          </Match>
          <Match when={props.thing.kind === 'place' && props.thing.place}>
            {(place) => <PlaceDetails {...props} place={place()} />}
          </Match>
          <Match when={props.thing.kind === 'name' && props.thing.name}>
            {(name) => <NameDetails {...props} name={name()} />}
          </Match>
        </Switch>
      </div>
    </>
  )
}

function Section(props: { title: string; count: number; children: JSX.Element }) {
  return (
    <Show when={props.count > 0}>
      <section class="mt-5">
        <h3 class="mb-1 flex items-baseline gap-2 text-[0.8125rem] font-medium">
          {props.title}
          <span class="figures font-normal text-faint">{props.count}</span>
        </h3>
        <ul class="-mx-2">{props.children}</ul>
      </section>
    </Show>
  )
}

/** Title and text, which a person can correct where they are. */
function Words(props: {
  title: string
  text: string
  missing: string
  save: (title: string, text: string) => Promise<void>
  titleRequired?: boolean
}) {
  const [editing, setEditing] = createSignal(false)
  const submit = async (event: SubmitEvent & { currentTarget: HTMLFormElement }) => {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    try {
      await props.save(String(form.get('title') ?? ''), String(form.get('text') ?? ''))
      setEditing(false)
    } catch (error) {
      notifyError(errorMessage(error))
    }
  }
  return (
    <Show
      when={editing()}
      fallback={
        <div class="group/words">
          <h2 class="display break-words text-xl">{props.title}</h2>
          <p class={['mt-2 text-[0.9375rem]', { 'text-muted': !props.text }]}>
            {props.text || props.missing}{' '}
            <Show when={mayEdit()}>
              <button
                type="button"
                class="text-[0.8125rem] text-faint underline decoration-line-strong underline-offset-2 hover:text-foreground"
                onClick={() => setEditing(true)}
              >
                Edit
              </button>
            </Show>
          </p>
        </div>
      }
    >
      <form class="grid gap-3" onSubmit={(event) => void submit(event)}>
        <Field label="Name">
          {({ id }) => (
            <Input
              id={id}
              name="title"
              defaultValue={props.title}
              maxlength={48}
              required={props.titleRequired}
            />
          )}
        </Field>
        <Field label="What it is for">
          {({ id }) => <Textarea id={id} name="text" rows={4} maxlength={400} defaultValue={props.text} />}
        </Field>
        <div class="flex gap-2">
          <Button type="submit" size="sm">
            Save
          </Button>
          <Button variant="ghost" size="sm" onClick={() => setEditing(false)}>
            Cancel
          </Button>
        </div>
      </form>
    </Show>
  )
}

const saveWords = async (project: string, path: string, body: object) => {
  await put(`/projects/${encodeURIComponent(project)}/map/${path}`, body)
  await queryClient.invalidateQueries({ queryKey: ['map', project] })
}

/** What there is to say about something, with the number to call it by. */
function OnIt(props: { project: string; is: (advice: Advice) => boolean }) {
  const query = useQuery(() => adviceQuery(props.project))
  const pieces = createMemo(() => query.data.filter((advice) => !isSettled(advice) && props.is(advice)))
  return (
    <Section title="Advice" count={pieces().length}>
      <For each={pieces()} keyed={(advice) => advice.number}>
        {(advice) => (
          <li>
            <PageLink
              to="/$project/advice"
              params={{ project: props.project }}
              hash={`advice-${advice().number}`}
              class="flex gap-2.5 rounded-sm px-2 py-1 text-sm transition-colors hover:bg-wash"
            >
              <span class={['figures', isToDo(advice()) ? 'text-mark' : 'text-faint']}>
                {advice().number}
              </span>
              {advice().title}
            </PageLink>
          </li>
        )}
      </For>
    </Section>
  )
}

function RegionDetails(props: Props & { region: Region }) {
  const files = createMemo(() => [...props.region.places].sort((a, b) => b.weight - a.weight))
  const bonds = createMemo(() =>
    props.model.bonds
      .filter(({ a, b }) => a === props.region || b === props.region)
      .map(({ a, b, count }) => ({ region: a === props.region ? b : a, count })),
  )
  return (
    <>
      <Words
        title={props.region.name}
        text={props.region.summary}
        missing="Your AI has not said yet what this part takes care of."
        titleRequired
        save={(name, summary) =>
          saveWords(props.project.slug, `regions/${props.region.id}`, { name, summary })
        }
      />
      <Loading>
        <OnIt
          project={props.project.slug}
          is={(advice) =>
            isAbout(advice, `region:${props.region.key}`) ||
            props.region.places.some(({ key }) => isAbout(advice, key))
          }
        />
      </Loading>
      <Section title="Linked regions" count={bonds().length}>
        <For each={bonds()}>
          {({ region, count }) => (
            <li>
              <Entry
                thing={{ kind: 'region', region }}
                note={plural(count, 'link')}
                onSelect={(thing) => props.onSelect(thing)}
              />
            </li>
          )}
        </For>
      </Section>
      <Section title="Files" count={files().length}>
        <For each={files()}>
          {(place) => (
            <li>
              <Entry thing={{ kind: 'place', place }} withPath onSelect={(thing) => props.onSelect(thing)} />
            </li>
          )}
        </For>
      </Section>
    </>
  )
}

function PlaceDetails(props: Props & { place: Place }) {
  const facts = () => {
    const { place } = props
    return place.outside
      ? [languageName(place.language), 'outside of the code']
      : [
          languageName(place.language),
          place.lines ? plural(place.lines, 'line') : '',
          place.entry ? 'the program begins here' : '',
          place.test ? 'test' : '',
        ].filter(Boolean)
  }
  const source = () => sourceLink(props.project.repoUrl, props.project.commitId, props.place.key)
  const top = createMemo(() => props.place.names.filter((name) => !name.parent))
  return (
    <>
      <Words
        title={titleOf(props.place)}
        text={props.place.summary}
        missing="Not described yet."
        save={(title, summary) =>
          saveWords(props.project.slug, `places/${props.place.id}`, { title, summary })
        }
      />
      <Show when={!props.place.outside}>
        <p class="mt-3 text-muted">
          <Show when={source()} fallback={<Path path={props.place.key} />}>
            {(address) => (
              <a
                href={address()}
                target="_blank"
                rel="noreferrer"
                class="underline decoration-line-strong underline-offset-2 hover:text-foreground"
              >
                <Path path={props.place.key} />
              </a>
            )}
          </Show>
        </p>
      </Show>
      <p class="mt-1.5 text-[0.8125rem] text-muted">{facts().join(', ')}</p>
      <Show when={props.place.state === 'changed'}>
        <p class="mt-3 flex gap-2 rounded-md bg-wash px-3 py-2 text-[0.8125rem]">
          <span class="mt-1.5 size-1.5 shrink-0 rounded-full bg-mark" aria-hidden="true" />
          This file has changed since it was described. “Vibemap” brings it up to date.
        </p>
      </Show>
      <Loading>
        <OnIt project={props.project.slug} is={(advice) => isAbout(advice, props.place.key)} />
        <InTheVarchive project={props.project.slug} at={props.place.key} />
        <InTheVardrobe project={props.project.slug} at={props.place.key} />
      </Loading>
      <LinkSection title="Leads to" links={props.place.out} end="to" onSelect={props.onSelect} />
      <LinkSection title="Used by" links={props.place.in} end="from" onSelect={props.onSelect} />
      <Section title="Inside" count={props.place.names.length}>
        <For each={top()}>
          {(name) => (
            <li>
              <Entry
                thing={{ kind: 'name', name }}
                note={name.public ? undefined : 'private'}
                onSelect={(thing) => props.onSelect(thing)}
              />
            </li>
          )}
        </For>
      </Section>
    </>
  )
}

/** Pages that mention a file, or something in it. */
function InTheVarchive(props: { project: string; at: string }) {
  const query = useQuery(() => varchiveQuery(props.project))
  const pages = createMemo(() =>
    query.data.pages.filter(({ mentions }) =>
      mentions.places.some((key) => key === props.at || key.startsWith(`${props.at}#`)),
    ),
  )
  return (
    <Section title="In the Varchive" count={pages().length}>
      <For each={pages()} keyed={(page) => page.slug}>
        {(page) => (
          <li>
            <PageLink
              to="/$project/varchive/$page"
              params={{ project: props.project, page: page().slug }}
              class="flex items-center gap-2 rounded-sm px-2 py-1 text-sm transition-colors hover:bg-wash"
            >
              <i class="icon-[lucide--file-text] size-3.5 shrink-0 text-faint" aria-hidden="true" />
              {page().title}
            </PageLink>
          </li>
        )}
      </For>
    </Section>
  )
}

/** Pieces that were cut out of a file. */
function InTheVardrobe(props: { project: string; at: string }) {
  const query = useQuery(() => vardrobeQuery())
  const pieces = createMemo(() =>
    query.data.filter(({ project, sourcePath }) => project[0] === props.project && sourcePath === props.at),
  )
  return (
    <Section title="In the Vardrobe" count={pieces().length}>
      <For each={pieces()} keyed={(piece) => piece.number}>
        {(piece) => (
          <li>
            <PageLink
              to="/vardrobe/$number"
              params={{ number: String(piece().number) }}
              class="flex items-center gap-2 rounded-sm px-2 py-1 text-sm transition-colors hover:bg-wash"
            >
              <i class="icon-[lucide--shirt] size-3.5 shrink-0 text-faint" aria-hidden="true" />
              {piece().name}
            </PageLink>
          </li>
        )}
      </For>
    </Section>
  )
}

function LinkSection(props: {
  title: string
  links: Link[]
  end: 'from' | 'to'
  onSelect: (thing: Thing | null) => void
}) {
  const sorted = createMemo(() =>
    [...props.links].sort((a, b) => +b.told - +a.told || b.details.length - a.details.length),
  )
  return (
    <Section title={props.title} count={sorted().length}>
      <For each={sorted()}>
        {(link) => (
          <li title={link.details.map(({ why }) => why).find(Boolean)}>
            <Entry
              thing={{ kind: 'place', place: link[props.end] }}
              note={linkWords(link.details.map(({ kind }) => kind))}
              onSelect={(thing) => props.onSelect(thing)}
            />
          </li>
        )}
      </For>
    </Section>
  )
}

function NameDetails(props: Props & { name: Name }) {
  const own = createMemo(
    () => new Set([props.name, ...props.name.place.names.filter(({ parent }) => parent === props.name)]),
  )
  type End = { key: string; thing: Thing; kinds: string[] }
  const ends = (direction: 'out' | 'in') => {
    const [mine, other] = direction === 'out' ? (['from', 'to'] as const) : (['to', 'from'] as const)
    const found = new Map<string, End>()
    for (const link of props.name.place[direction]) {
      for (const detail of link.details) {
        const inside = detail[mine]
        if (!inside || !own().has(inside)) continue
        const name = detail[other]
        const place = link[other]
        const key = name ? `n${name.id}` : `p${place.id}`
        const end = found.get(key) ?? {
          key,
          thing: name ? { kind: 'name', name } : { kind: 'place', place },
          kinds: [],
        }
        end.kinds.push(detail.kind)
        found.set(key, end)
      }
    }
    return [...found.values()]
  }
  const [out, back] = [createMemo(() => ends('out')), createMemo(() => ends('in'))]
  const members = createMemo(() => props.name.place.names.filter(({ parent }) => parent === props.name))
  const source = () =>
    sourceLink(props.project.repoUrl, props.project.commitId, props.name.place.key, props.name.line)
  return (
    <>
      <h2 class="flex items-start gap-2 text-lg font-medium">
        <i class={[kindIcon(props.name.kind), 'mt-1 size-4.5 shrink-0 text-muted']} aria-hidden="true" />
        <span class="code min-w-0 break-all">{props.name.name}</span>
      </h2>
      <Show when={props.name.summary}>
        <p class="mt-2 text-[0.9375rem]">{props.name.summary}</p>
      </Show>
      <p class="mt-2 text-[0.8125rem] text-muted">
        {[
          props.name.kind,
          props.name.lines ? plural(props.name.lines, 'line') : '',
          props.name.public ? 'used from anywhere' : 'only used in its file',
        ]
          .filter(Boolean)
          .join(', ')}
      </p>
      <div class="-mx-2 mt-3">
        <Entry thing={{ kind: 'place', place: props.name.place }} withPath onSelect={props.onSelect} />
      </div>
      <Show when={source()}>
        {(address) => (
          <a
            href={address()}
            target="_blank"
            rel="noreferrer"
            class="mt-1 inline-block text-[0.8125rem] text-muted underline decoration-line-strong underline-offset-2 hover:text-foreground"
          >
            Read it at line {props.name.line}
          </a>
        )}
      </Show>
      <EndSection title="Leads to" ends={out()} onSelect={props.onSelect} />
      <EndSection title="Used by" ends={back()} onSelect={props.onSelect} />
      <Section title="Methods" count={members().length}>
        <For each={members()}>
          {(name) => (
            <li>
              <Entry thing={{ kind: 'name', name }} onSelect={(thing) => props.onSelect(thing)} />
            </li>
          )}
        </For>
      </Section>
    </>
  )
}

function EndSection(props: {
  title: string
  ends: { key: string; thing: Thing; kinds: string[] }[]
  onSelect: (thing: Thing | null) => void
}) {
  return (
    <Section title={props.title} count={props.ends.length}>
      <For each={props.ends} keyed={(end) => end.key}>
        {(end) => (
          <li>
            <Entry thing={end().thing} withPath note={linkWords(end().kinds)} onSelect={props.onSelect} />
          </li>
        )}
      </For>
    </Section>
  )
}

/** What the pointer is at, and what there is to do about it. */
export function HoverCard(props: { thing: Thing; x: number; y: number; advice: Advice[] }) {
  const pieces = () => {
    const { thing } = props
    return thing.kind === 'place'
      ? props.advice.filter((advice) => isToDo(advice) && isAbout(advice, thing.place.key))
      : []
  }
  const text = () => {
    const { thing } = props
    if (thing.kind === 'region') return { title: thing.region.name, text: thing.region.summary }
    if (thing.kind === 'place')
      return { title: titleOf(thing.place), text: thing.place.summary || thing.place.key }
    return {
      title: shortName(thing.name.name),
      text: thing.name.summary || `${thing.name.kind} in ${thing.name.place.name}`,
    }
  }
  return (
    <div
      class="panel pointer-events-none absolute! z-10 w-max max-w-72 px-3 py-2 text-sm shadow-float"
      style={{
        left: `min(${props.x + 16}px, calc(100% - 19rem))`,
        top: `${props.y + 18}px`,
      }}
    >
      <p class="font-medium">{text().title}</p>
      <p class="mt-0.5 text-[0.8125rem] text-muted">{text().text}</p>
      <For each={pieces()} keyed={(advice) => advice.number}>
        {(advice) => (
          <p class="mt-1.5 flex gap-2 border-t pt-1.5 text-[0.8125rem]">
            <span class="figures text-mark">{advice().number}</span>
            {advice().title}
          </p>
        )}
      </For>
    </div>
  )
}
