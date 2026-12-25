import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useSearch } from '@tanstack/solid-router'
import { createMemo, For, Show } from 'solid-js'
import { vardrobeQuery } from '~/api/queries'
import type { PieceCard } from '~/api/types'
import { Async, Empty, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Input } from '~/components/ui/field'
import { Select } from '~/components/ui/select'
import { plural } from '~/lib/words'
import { counted, fitting, originOf, type Wanted } from './find'
import { kindOf, kinds, numbered } from './kinds'
import { Thumbnail } from './preview'
import { useTitle } from '~/lib/title'

export function VardrobePage() {
  useTitle(() => ['Vardrobe'])
  return (
    <Page class="max-w-[96rem]">
      <Async problem="The Vardrobe could not be opened" fallback={<Skeleton class="h-96" />}>
        <Vardrobe />
      </Async>
    </Page>
  )
}

function Vardrobe() {
  const query = useQuery(() => vardrobeQuery())
  const search = useSearch({ from: '/vardrobe/' })
  const navigate = useNavigate()
  const look = (change: Wanted) =>
    void navigate({ to: '/vardrobe', search: { ...search(), ...change }, replace: true, resetScroll: false })
  const found = createMemo(() => fitting(query.data, search()))
  const projects = createMemo(() => counted(query.data.map(originOf)))
  const nameOf = (origin: string) =>
    query.data.find((piece) => originOf(piece) === origin)?.project[1] ?? origin
  // Tags of what is in the open section, so that no combination is empty.
  const tags = createMemo(() =>
    counted(fitting(query.data, { kind: search().kind }).flatMap(({ tags }) => tags)).slice(0, 18),
  )
  return (
    <Show when={query.data.length > 0} fallback={<HowToBegin />}>
      <header class="mb-7 flex flex-wrap items-end justify-between gap-x-8 gap-y-4">
        <div>
          <h1 class="display text-[1.75rem]">Vardrobe</h1>
          <p class="figures mt-1.5 text-muted">
            {plural(query.data.length, 'piece')} from {plural(projects().length, 'project')}
          </p>
        </div>
        <div class="flex w-full flex-wrap gap-2.5 sm:w-auto">
          <Input
            type="search"
            aria-label="Find a piece"
            placeholder="Name, tag or number"
            class="h-9 text-sm sm:w-64"
            value={search().find ?? ''}
            onInput={(event) => look({ find: event.currentTarget.value || undefined })}
          />
          <Show when={projects().length > 1}>
            <Select
              label="Project"
              class="sm:w-44"
              value={search().project ?? ''}
              options={[
                { value: '', label: 'All projects' },
                ...projects().map(({ value }) => ({ value, label: nameOf(value) })),
              ]}
              onChange={(project) => look({ project: project || undefined })}
            />
          </Show>
        </div>
      </header>
      <div class="grid gap-x-10 gap-y-6 lg:grid-cols-[12.5rem_minmax(0,1fr)]">
        <Sections
          pieces={query.data}
          open={search().kind}
          onOpen={(kind) => look({ kind, tag: undefined })}
        />
        <div class="min-w-0">
          <Show when={tags().length > 0}>
            <ul
              aria-label="Tags"
              class="mb-5 flex gap-1.5 max-sm:-mx-5 max-sm:overflow-x-auto max-sm:px-5 max-sm:[scrollbar-width:none] sm:flex-wrap"
            >
              <For each={tags()} keyed={({ value }) => value}>
                {(tag) => {
                  const isOpen = () => search().tag === tag().value
                  return (
                    <li>
                      <button
                        type="button"
                        aria-pressed={isOpen() ? 'true' : 'false'}
                        class="whitespace-nowrap rounded-full border px-2.5 py-0.5 text-[0.8125rem] text-muted transition-colors hover:border-line-strong hover:text-foreground aria-pressed:border-primary aria-pressed:bg-primary aria-pressed:text-on-primary"
                        onClick={() => look({ tag: isOpen() ? undefined : tag().value })}
                      >
                        {tag().value}
                      </button>
                    </li>
                  )
                }}
              </For>
            </ul>
          </Show>
          <Show
            when={found().length > 0}
            fallback={
              <Empty title="Nothing fits" message="No piece has all of what you are looking for.">
                <Button
                  variant="outline"
                  onClick={() =>
                    look({ kind: undefined, tag: undefined, project: undefined, find: undefined })
                  }
                >
                  Show all pieces
                </Button>
              </Empty>
            }
          >
            <ul class="grid grid-cols-2 gap-3 sm:gap-4 md:grid-cols-[repeat(auto-fill,minmax(15.5rem,1fr))]">
              <For each={found()} keyed={(piece) => piece.number}>
                {(piece) => <Hanger piece={piece()} />}
              </For>
            </ul>
          </Show>
        </div>
      </div>
    </Show>
  )
}

/** Every section with how much hangs in it, and the ones that are still empty. */
function Sections(props: {
  pieces: PieceCard[]
  open: Wanted['kind']
  onOpen: (kind: Wanted['kind']) => void
}) {
  const counts = createMemo(
    () => new Map(counted(props.pieces.map(({ kind }) => kind)).map(({ value, count }) => [value, count])),
  )
  const entry =
    'group flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left text-sm text-muted transition-colors enabled:hover:bg-wash enabled:hover:text-foreground disabled:text-faint disabled:opacity-60 aria-pressed:bg-wash-strong aria-pressed:font-medium aria-pressed:text-foreground max-lg:w-auto max-lg:whitespace-nowrap'
  return (
    <ul
      aria-label="Sections"
      class="-mx-2.5 max-lg:flex max-lg:gap-1 max-lg:overflow-x-auto max-lg:[scrollbar-width:none]"
    >
      <li>
        <button
          type="button"
          aria-pressed={props.open ? 'false' : 'true'}
          class={entry}
          onClick={() => props.onOpen(undefined)}
        >
          <i class="icon-[lucide--shirt] size-4 shrink-0" aria-hidden="true" />
          Everything
          <span class="figures ml-auto font-normal text-faint group-aria-pressed:text-muted">
            {props.pieces.length}
          </span>
        </button>
      </li>
      <For each={kinds}>
        {({ kind, name, icon }) => (
          <li class={{ 'max-lg:hidden': !counts().get(kind) }}>
            <button
              type="button"
              aria-pressed={props.open === kind ? 'true' : 'false'}
              disabled={!counts().get(kind)}
              class={entry}
              onClick={() => props.onOpen(kind)}
            >
              <i class={[icon, 'size-4 shrink-0']} aria-hidden="true" />
              {name}
              <span class="figures ml-auto font-normal text-faint group-aria-pressed:text-muted">
                {counts().get(kind)}
              </span>
            </button>
          </li>
        )}
      </For>
    </ul>
  )
}

function Hanger(props: { piece: PieceCard }) {
  return (
    <li class="panel group overflow-hidden transition-colors focus-within:border-line-strong hover:border-line-strong">
      <Thumbnail piece={props.piece} class="aspect-[4/3] border-b" />
      <div class="px-3.5 pb-3 pt-2.5">
        <p class="flex items-center justify-between gap-2 text-[0.75rem] text-faint">
          <span class="code">{numbered(props.piece.number)}</span>
          <i class={[kindOf(props.piece.kind).icon, 'size-3.5']} aria-hidden="true" />
        </p>
        <h2 class="mt-0.5 truncate font-medium">
          <Link
            to="/vardrobe/$number"
            params={{ number: String(props.piece.number) }}
            class="outline-none after:absolute after:inset-0"
          >
            {props.piece.name}
          </Link>
        </h2>
        <p class="truncate text-[0.8125rem] text-muted">{props.piece.project[1]}</p>
      </div>
    </li>
  )
}

function HowToBegin() {
  return (
    <>
      <h1 class="display mb-7 text-[1.75rem]">Vardrobe</h1>
      <Empty
        title="Nothing hangs here yet"
        message="Collect the parts of your apps that you like. Open a project with your AI and say “vibe-sect this button”, or name any dialog, card or animation. It cuts the part out, and here you see it run on its own, ready to be used in the next project."
      />
    </>
  )
}
