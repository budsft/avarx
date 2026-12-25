import { For, Show } from 'solid-js'

/** A path from code, which may break after each slash and nowhere else. */
export function Path(props: { path: string }) {
  return (
    <span class="code break-words">
      <For each={props.path.split('/')} keyed={false}>
        {(part, index) => (
          <>
            <Show when={index > 0}>
              /<wbr />
            </Show>
            {part()}
          </>
        )}
      </For>
    </span>
  )
}
