/** How many things wait for a person. */
export const Count = (props: { of: number; class?: string }) => (
  <span
    class={[
      'figures inline-flex h-4.5 min-w-4.5 items-center justify-center rounded-full bg-mark px-1 text-[0.6875rem] font-semibold leading-none text-on-mark',
      props.class,
    ]}
  >
    {props.of}
    <span class="sr-only"> waiting</span>
  </span>
)
