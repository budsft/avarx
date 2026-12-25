import { Empty, Page } from '~/components/shell/page'

export function MapPage() {
  return (
    <Page>
      <Empty
        title="Not mapped yet"
        message="Open this project with your AI and say “vibemap this”. The map appears here while it works."
      />
    </Page>
  )
}
