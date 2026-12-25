import { Link } from '@tanstack/solid-router'
import { buttonVariants } from '~/components/ui/button'
import { Page } from './page'

export function NotFound() {
  return (
    <Page class="py-24">
      <h1 class="display text-4xl">Nothing at this address</h1>
      <p class="mt-4 text-muted">The page may have moved, or the link is incomplete.</p>
      <Link to="/" class={buttonVariants({ variant: 'outline', class: 'mt-8' })}>
        Go to the projects
      </Link>
    </Page>
  )
}
