import { createFileRoute } from '@tanstack/solid-router'
import { MapPage } from '~/features/map/map-page'

export const Route = createFileRoute('/$project/')({ component: MapPage })
