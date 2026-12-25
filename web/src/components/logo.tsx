/** An X made of places and the ways between them. The marked one is where you are. */
export function Logo(props: { class?: string }) {
  return (
    <svg viewBox="4 4 24 24" class={props.class} aria-hidden="true">
      <g stroke="currentColor" stroke-width="2.4" stroke-linecap="round">
        <path d="M9 9 23 23M9 23l7-7" />
        <path d="m16 16 7-7" stroke="var(--mark)" />
      </g>
      <g fill="currentColor">
        <circle cx="9" cy="9" r="3" />
        <circle cx="9" cy="23" r="3" />
        <circle cx="23" cy="23" r="3" />
        <circle cx="16" cy="16" r="2.3" />
      </g>
      <circle cx="23" cy="9" r="3.6" fill="var(--mark)" />
    </svg>
  )
}
