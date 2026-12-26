import type { JSX } from '@solidjs/web'
import { Link } from '@tanstack/solid-router'
import { createContext, createMemo, For, Show, useContext } from 'solid-js'
import type { Mentions } from '~/api/types'
import { cn } from '~/lib/cn'
import {
  isSafeLink,
  type PageToken,
  parse,
  parseLine,
  type PlaceToken,
  placeOf,
  type StepToken,
  type Token,
  type Tokens,
} from '~/lib/markdown'
import { mayEdit } from '~/lib/session'
import { Copyable } from './ui/copyable'

/** Where a text belongs, which decides what its links mean. */
type Place = {
  project?: string
  mentions?: Mentions
  /** Draws a step of a plan: its text, and what is listed below it. */
  step?: (id: number, text: JSX.Element, below: JSX.Element) => JSX.Element
}

const PlaceContext = createContext<() => Place>(() => ({}))

/** Markdown as people read it. */
export function Prose(
  props: Place & {
    text: string
    /** A text to sit down with, which some themes begin with a large letter. */
    chapter?: boolean
    class?: string
  },
) {
  const tokens = createMemo(() => parse(props.text))
  // Out of a path or a link, no letter can be taken.
  const beginsWithWords = () => (tokens()[0] as Tokens.Paragraph | undefined)?.tokens?.[0]?.type === 'text'
  const place = (): Place => ({ project: props.project, mentions: props.mentions, step: props.step })
  return (
    <PlaceContext value={place}>
      <div class={cn('prose', props.chapter && beginsWithWords() && 'chapter', props.class)}>
        <Parts tokens={tokens()} />
      </div>
    </PlaceContext>
  )
}

/** A line within other text, such as a note. Without a project, it belongs where that text does. */
export function Phrase(props: Pick<Place, 'project' | 'mentions'> & { text: string }) {
  const around = useContext(PlaceContext)
  const tokens = createMemo(() => parseLine(props.text))
  const place = () => (props.project ? { project: props.project, mentions: props.mentions } : around())
  return (
    <PlaceContext value={place}>
      <span class="prose">
        <Parts tokens={tokens()} />
      </span>
    </PlaceContext>
  )
}

/** Every token is drawn once, because a changed text has new ones. */
function Parts(props: { tokens: Token[] | undefined }) {
  return <For each={props.tokens ?? []}>{(token) => <>{drawn(token)}</>}</For>
}

const heading = ['h2', 'h2', 'h3', 'h4', 'h5', 'h6'] as const

function drawn(token: Token): JSX.Element {
  switch (token.type) {
    case 'space':
    case 'def':
    case 'checkbox':
      return null
    case 'heading': {
      const { depth, tokens } = token as Tokens.Heading
      const level = heading[depth - 1] ?? 'h6'
      const text = <Parts tokens={tokens} />
      if (level === 'h2') return <h2>{text}</h2>
      if (level === 'h3') return <h3>{text}</h3>
      return <h4>{text}</h4>
    }
    case 'paragraph':
      return (
        <p>
          <Parts tokens={(token as Tokens.Paragraph).tokens} />
        </p>
      )
    case 'blockquote':
      return (
        <blockquote>
          <Parts tokens={(token as Tokens.Blockquote).tokens} />
        </blockquote>
      )
    case 'code': {
      const { text } = token as Tokens.Code
      return <Copyable text={text} label="the code" />
    }
    case 'hr':
      return <hr />
    case 'list':
      return <List list={token as Tokens.List} />
    case 'table':
      return <Table table={token as Tokens.Table} />
    case 'strong':
      return (
        <strong>
          <Parts tokens={(token as Tokens.Strong).tokens} />
        </strong>
      )
    case 'em':
      return (
        <em>
          <Parts tokens={(token as Tokens.Em).tokens} />
        </em>
      )
    case 'del':
      return (
        <del>
          <Parts tokens={(token as Tokens.Del).tokens} />
        </del>
      )
    case 'codespan':
      return <Code text={(token as Tokens.Codespan).text} />
    case 'br':
      return <br />
    case 'link': {
      const { href, tokens } = token as Tokens.Link
      const text = <Parts tokens={tokens} />
      if (!isSafeLink(href)) return text
      return href.startsWith('/') || href.startsWith('#') ? (
        <a href={href}>{text}</a>
      ) : (
        <a href={href} target="_blank" rel="noreferrer">
          {text}
        </a>
      )
    }
    case 'image': {
      // Pictures from elsewhere would tell their server who reads this.
      const { href, text } = token as Tokens.Image
      if (!isSafeLink(href)) return text
      return (
        <a href={href} target="_blank" rel="noreferrer">
          {text || 'Picture'}
        </a>
      )
    }
    case 'page':
      return <PageLink token={token as unknown as PageToken} />
    case 'place':
      return <PlaceLink token={token as unknown as PlaceToken} />
    case 'step':
      return null
    default: {
      const { tokens, raw } = token as Tokens.Generic
      return tokens ? <Parts tokens={tokens} /> : (token as Tokens.Text).text || raw
    }
  }
}

function List(props: { list: Tokens.List }) {
  const items = () => <For each={props.list.items}>{(item) => <Item item={item} />}</For>
  return (
    <Show when={props.list.ordered} fallback={<ul>{items()}</ul>}>
      <ol start={Number(props.list.start) || 1}>{items()}</ol>
    </Show>
  )
}

function Item(props: { item: Tokens.ListItem }) {
  const place = useContext(PlaceContext)
  const split = createMemo(() => {
    const parts = props.item.tokens.filter(({ type }) => type !== 'checkbox')
    const [first, ...below] = parts as (Token & { tokens?: Token[] })[]
    const number = first?.tokens?.find((token) => token.type === 'step') as StepToken | undefined
    return { parts, first, below, id: number?.id }
  })
  const step = () => (split().id === undefined ? undefined : place().step)
  return (
    <Show
      when={step()}
      fallback={
        <li class={{ 'list-none': props.item.task }}>
          <Show when={props.item.task}>
            <input
              type="checkbox"
              checked={props.item.checked}
              disabled
              class="mr-2 align-[-0.1em]"
              aria-label="Done"
            />
          </Show>
          <Parts tokens={split().parts} />
        </li>
      }
    >
      {(draw) => (
        <>
          {draw()(
            split().id!,
            <Parts tokens={split().first?.tokens} />,
            <Show when={split().below.length > 0}>
              <Parts tokens={split().below} />
            </Show>,
          )}
        </>
      )}
    </Show>
  )
}

function Table(props: { table: Tokens.Table }) {
  return (
    <div class="overflow-x-auto">
      <table>
        <thead>
          <tr>
            <For each={props.table.header}>
              {(cell) => (
                <th scope="col" style={{ 'text-align': cell.align ?? undefined }}>
                  <Parts tokens={cell.tokens} />
                </th>
              )}
            </For>
          </tr>
        </thead>
        <tbody>
          <For each={props.table.rows}>
            {(row) => (
              <tr>
                <For each={row}>
                  {(cell) => (
                    <td style={{ 'text-align': cell.align ?? undefined }}>
                      <Parts tokens={cell.tokens} />
                    </td>
                  )}
                </For>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  )
}

/** Leads to a page, or to writing it if it does not exist yet. */
function PageLink(props: { token: PageToken }) {
  const place = useContext(PlaceContext)
  const slug = () => place().mentions?.pages.find(([name]) => name === props.token.name)?.[1]
  return (
    <Show when={place().project} fallback={props.token.raw}>
      {(project) => (
        <Show
          when={slug()}
          fallback={
            <Show when={mayEdit()} fallback={props.token.name}>
              <Link
                to="/$project/varchive/new"
                params={{ project: project() }}
                search={{ title: props.token.name }}
                title="This page does not exist yet. Write it."
                class="text-muted decoration-dashed"
              >
                {props.token.name}
              </Link>
            </Show>
          }
        >
          {(page) => (
            <Link to="/$project/varchive/$page" params={{ project: project(), page: page() }}>
              {props.token.name}
            </Link>
          )}
        </Show>
      )}
    </Show>
  )
}

/** Code in a sentence, which leads to the map if it is a path that is there. */
function Code(props: { text: string }) {
  const place = useContext(PlaceContext)
  const code = () => <code>{props.text}</code>
  return (
    <Show when={place().mentions?.places.includes(props.text) && place().project} fallback={code()}>
      {(project) => (
        <Link
          to="/$project"
          params={{ project: project() }}
          search={{ at: props.text }}
          title="Show it on the map"
        >
          {code()}
        </Link>
      )}
    </Show>
  )
}

/** Leads to a file or name on the map, if it is there. */
function PlaceLink(props: { token: PlaceToken }) {
  const place = useContext(PlaceContext)
  const found = createMemo(() => placeOf(props.token.spelled, place().mentions?.places ?? []))
  return (
    <Show when={place().project && found()} fallback={props.token.raw}>
      {(parts) => (
        <>
          <Link
            to="/$project"
            params={{ project: place().project! }}
            search={{ at: parts()[0] }}
            class="code"
            title="Show it on the map"
          >
            {parts()[0]}
          </Link>
          {parts()[1]}
        </>
      )}
    </Show>
  )
}
