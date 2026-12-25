import { QueryClientProvider } from '@tanstack/solid-query'
import { createRouter, RouterProvider } from '@tanstack/solid-router'
import { render } from '@solidjs/web'
import { queryClient } from './api/queries'
import { NotFound } from './components/shell/not-found'
import { loadSession } from './lib/session'
import { routeTree } from './routeTree.gen'
import './styles/app.css'

const router = createRouter({
  routeTree,
  defaultPreload: 'intent',
  // Queries keep their own freshness, so routes never serve older data.
  defaultPreloadStaleTime: 0,
  scrollRestoration: true,
  defaultNotFoundComponent: NotFound,
})

declare module '@tanstack/solid-router' {
  interface Register {
    router: typeof router
  }
}

const root = document.getElementById('app')!

loadSession().then(
  () =>
    render(
      () => (
        <QueryClientProvider client={queryClient}>
          <RouterProvider router={router} />
        </QueryClientProvider>
      ),
      root,
    ),
  (error: unknown) => {
    root.textContent = error instanceof Error ? error.message : 'Avarx could not start.'
  },
)
