import { useQuery } from '@tanstack/solid-query'
import { Link, useNavigate, useParams } from '@tanstack/solid-router'
import * as Tabs from '@ui-sdk/solid/tabs'
import { createMemo, createSignal, For, Show } from 'solid-js'
import { remove } from '~/api/client'
import { pieceQuery, queryClient, vardrobeQuery } from '~/api/queries'
import type { Piece, PieceCard, Stage } from '~/api/types'
import { Confirm } from '~/components/confirm'
import { Path } from '~/components/path'
import { Prose } from '~/components/prose'
import { Async, Page, Skeleton } from '~/components/shell/page'
import { Button } from '~/components/ui/button'
import { Copyable } from '~/components/ui/copyable'
import { now } from '~/lib/clock'
import { since } from '~/lib/dates'
import { notify } from '~/lib/notify'
import { mayEdit } from '~/lib/session'
import { EditPiece } from './edit-piece'
import { kindOf, numbered } from './kinds'
import { LivePreview } from './preview'
import { useTitle } from '~/lib/title'

export function PiecePage() {
  const params = useParams({ from: '/vardrobe/$number' })
  return (
    <Page class="max-w-[76rem]">
      <Async problem="This piece could not be opened" fallback={<Skeleton class="h-96" />}>
        <Opened number={Number(params().number)} />
      </Async>
    </Page>
  )
}

const link = 'underline decoration-line-strong underline-offset-4 hover:decoration-foreground'

function Opened(props: { number: number }) {
  const query = useQuery(() => pieceQuery(props.number))
  useTitle(() => [query.data.name, 'Vardrobe'])
  const navigate = useNavigate()
  const [open, setOpen] = createSignal<'nothing' | 'edit' | 'delete'>('nothing')
  const deletePiece = async () => {
    const { name } = query.data
    await remove(`/vardrobe/${props.number}`)
    await navigate({ to: '/vardrobe' })
    await queryClient.invalidateQueries({ queryKey: ['vardrobe'] })
    notify(`“${name}” is thrown away`)
  }
  return (
    <>
      <Neighbours number={props.number} />
      <Showcase piece={query.data} />
      <div class="mt-8 grid gap-x-14 gap-y-10 lg:grid-cols-[minmax(0,1fr)_17.5rem]">
        <header>
          <p class="flex items-center gap-2 text-sm text-muted">
            <span class="code text-faint">No. {numbered(props.number)}</span>
            <Link
              to="/vardrobe"
              search={{ kind: query.data.kind }}
              class="flex items-center gap-1.5 hover:text-foreground"
            >
              <i class={[kindOf(query.data.kind).icon, 'size-4']} aria-hidden="true" />
              {kindOf(query.data.kind).name}
            </Link>
          </p>
          <h1 class="display mt-1.5 text-[1.75rem]">{query.data.name}</h1>
          <Show when={query.data.summary}>
            <p class="mt-3 max-w-[44rem] text-[1.0625rem] text-muted">{query.data.summary}</p>
          </Show>
          <Show when={query.data.tags.length > 0}>
            <ul aria-label="Tags" class="mt-4 flex flex-wrap gap-1.5">
              <For each={query.data.tags}>
                {(tag) => (
                  <li>
                    <Link
                      to="/vardrobe"
                      search={{ tag }}
                      class="inline-block rounded-full border px-2.5 py-0.5 text-[0.8125rem] text-muted transition-colors hover:border-line-strong hover:text-foreground"
                    >
                      {tag}
                    </Link>
                  </li>
                )}
              </For>
            </ul>
          </Show>
        </header>
        <aside class="grid content-start gap-6 text-sm lg:row-span-2" aria-label="About this piece">
          <section>
            <h2 class="mb-2 font-medium">Use it</h2>
            <Copyable text={`Use No. ${props.number} from the Vardrobe here.`} label="what to say" />
            <p class="mt-2 text-[0.8125rem] text-muted">Say this to your AI in another project.</p>
          </section>
          <Origin piece={query.data} />
          <Show when={mayEdit()}>
            <div class="-ml-3 flex gap-0.5">
              <Button variant="ghost" size="sm" onClick={() => setOpen('edit')}>
                Edit
              </Button>
              <Button variant="ghost" size="sm" onClick={() => setOpen('delete')}>
                Throw away
              </Button>
            </div>
          </Show>
        </aside>
        <div class="min-w-0">
          <Show when={query.data.howTo}>
            <section class="mb-10 max-w-[44rem]">
              <h2 class="display mb-3 text-xl">How to use it</h2>
              <Prose text={query.data.howTo} />
            </section>
          </Show>
          <Code piece={query.data} />
        </div>
      </div>
      <EditPiece
        piece={query.data}
        open={open() === 'edit'}
        onOpenChange={(isOpen) => setOpen(isOpen ? 'edit' : 'nothing')}
      />
      <Confirm
        open={open() === 'delete'}
        onOpenChange={(isOpen) => setOpen(isOpen ? 'delete' : 'nothing')}
        title="Throw this piece away?"
        message={`“${query.data.name}” and its code will be gone for good. No. ${props.number} stays empty.`}
        action="Throw away"
        onConfirm={deletePiece}
      />
    </>
  )
}

/** The way back, and to the pieces on both sides. */
function Neighbours(props: { number: number }) {
  const query = useQuery(() => vardrobeQuery())
  // The list has the newest first, and a collection counts upwards.
  const before = createMemo(() => query.data.find(({ number }) => number < props.number))
  const after = createMemo(() => query.data.findLast(({ number }) => number > props.number))
  const step =
    'code inline-flex items-center gap-1 rounded-md px-2 py-1 text-muted hover:bg-wash hover:text-foreground'
  return (
    <nav aria-label="Vardrobe" class="mb-4 flex items-center justify-between text-sm">
      <Link to="/vardrobe" class="inline-flex items-center gap-1.5 text-muted hover:text-foreground">
        <i class="icon-[lucide--arrow-left] size-4" aria-hidden="true" />
        Vardrobe
      </Link>
      <span class="flex gap-1">
        <Show when={before()}>
          {(piece) => (
            <Link
              to="/vardrobe/$number"
              params={{ number: String(piece().number) }}
              title={piece().name}
              class={step}
            >
              <i class="icon-[lucide--chevron-left] size-4" aria-hidden="true" />
              {numbered(piece().number)}
            </Link>
          )}
        </Show>
        <Show when={after()}>
          {(piece) => (
            <Link
              to="/vardrobe/$number"
              params={{ number: String(piece().number) }}
              title={piece().name}
              class={step}
            >
              {numbered(piece().number)}
              <i class="icon-[lucide--chevron-right] size-4" aria-hidden="true" />
            </Link>
          )}
        </Show>
      </span>
    </nav>
  )
}

/** The piece alive, with what one may want to try on it. */
function Showcase(props: { piece: PieceCard }) {
  const [stage, setStage] = createSignal<Stage>(() => props.piece.stage)
  const [narrow, setNarrow] = createSignal(false)
  const [run, setRun] = createSignal(0)
  return (
    <section aria-label="Preview" class="panel overflow-hidden">
      <LivePreview piece={props.piece} stage={stage()} narrow={narrow()} run={run()} />
      <Show when={props.piece.runs}>
        <div class="flex justify-end gap-1 border-t px-2 py-1.5">
          <Button variant="ghost" size="sm" onClick={() => setRun((number) => number + 1)}>
            <i class="icon-[lucide--rotate-ccw] size-4" aria-hidden="true" />
            Again
          </Button>
          <Button
            variant="ghost"
            size="sm"
            class="max-md:hidden"
            aria-pressed={narrow() ? 'true' : 'false'}
            onClick={() => setNarrow((is) => !is)}
          >
            <i
              class={[narrow() ? 'icon-[lucide--monitor]' : 'icon-[lucide--smartphone]', 'size-4']}
              aria-hidden="true"
            />
            {narrow() ? 'Full width' : 'As on a phone'}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => setStage((current) => (current === 'dark' ? 'light' : 'dark'))}
          >
            <i
              class={[stage() === 'dark' ? 'icon-[lucide--sun]' : 'icon-[lucide--moon]', 'size-4']}
              aria-hidden="true"
            />
            {stage() === 'dark' ? 'Light ground' : 'Dark ground'}
          </Button>
        </div>
      </Show>
    </section>
  )
}

function Origin(props: { piece: Piece }) {
  return (
    <dl class="grid grid-cols-[5.5rem_1fr] gap-x-3 gap-y-2 [&_dd]:min-w-0 [&_dt]:text-muted">
      <dt>From</dt>
      <dd>
        <Show when={props.piece.project[0]} fallback={props.piece.project[1]}>
          {(slug) => (
            <Link to="/$project" params={{ project: slug() }} class={link}>
              {props.piece.project[1]}
            </Link>
          )}
        </Show>
        <Show when={props.piece.sourcePath}>
          <Show
            when={props.piece.project[0]}
            fallback={
              <p class="text-muted">
                <Path path={props.piece.sourcePath} />
              </p>
            }
          >
            {(slug) => (
              <Link
                to="/$project"
                params={{ project: slug() }}
                search={{ at: props.piece.sourcePath }}
                title="Show it on the map"
                class="block text-muted hover:text-foreground"
              >
                <Path path={props.piece.sourcePath} />
              </Link>
            )}
          </Show>
        </Show>
      </dd>
      <dt>Taken by</dt>
      <dd>
        <For
          each={props.piece.usedIn}
          keyed={([slug]) => slug}
          fallback={<span class="text-muted">nobody yet</span>}
        >
          {(used, index) => (
            <>
              <Show when={index() > 0}>, </Show>
              <Link to="/$project" params={{ project: used()[0] }} class={link}>
                {used()[1]}
              </Link>
            </>
          )}
        </For>
      </dd>
      <dt>Since</dt>
      <dd>
        {since(props.piece.createdAt, now())}
        {props.piece.via || props.piece.who ? `, by ${props.piece.via || props.piece.who}` : ''}
      </dd>
    </dl>
  )
}

/** Everything it is made of, one part at a time. */
function Code(props: { piece: Piece }) {
  const parts = createMemo(() =>
    [
      { name: 'HTML', text: props.piece.html },
      { name: 'CSS', text: props.piece.css },
      { name: 'JavaScript', text: props.piece.js },
      ...props.piece.files.map(({ path, content }) => ({ name: path, text: content })),
    ].filter(({ text }) => text),
  )
  return (
    <Show when={parts().length > 0}>
      <section>
        <h2 class="display mb-3 text-xl">Code</h2>
        <Tabs.Tabs defaultValue={parts()[0]!.name}>
          <Tabs.TabsList aria-label="Code" class="flex gap-5 overflow-x-auto border-b [scrollbar-width:none]">
            <For each={parts()} keyed={({ name }) => name}>
              {(part) => (
                <Tabs.TabsTab
                  value={part().name}
                  class="relative whitespace-nowrap py-2 text-sm font-medium text-muted transition-colors after:absolute after:inset-x-0 after:bottom-0 after:h-0.5 after:bg-mark after:opacity-0 hover:text-foreground data-selected:text-foreground data-selected:after:opacity-100"
                >
                  {part().name.split('/').at(-1)}
                </Tabs.TabsTab>
              )}
            </For>
          </Tabs.TabsList>
          <For each={parts()} keyed={({ name }) => name}>
            {(part) => (
              <Tabs.TabsPanel value={part().name} class="pt-4 outline-none">
                <Show when={part().name.includes('/')}>
                  <p class="code mb-2 text-muted">{part().name}</p>
                </Show>
                <Copyable text={part().text} label={part().name} class="[&_pre]:max-h-[32rem]" />
              </Tabs.TabsPanel>
            )}
          </For>
        </Tabs.Tabs>
      </section>
    </Show>
  )
}
