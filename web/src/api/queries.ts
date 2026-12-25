import { QueryClient, queryOptions } from '@tanstack/solid-query'
import { ApiError, get } from './client'
import type { Activity, Device, MapView, Project, ProjectCard, Token } from './types'

const MINUTE = 60_000

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // The server announces changes, so asking again is only a safety net.
      staleTime: 5 * MINUTE,
      gcTime: 30 * MINUTE,
      retry: (failures, error) =>
        failures < 2 && error instanceof ApiError && (error.status === 0 || error.status >= 500),
    },
  },
})

export const projectsQuery = () =>
  queryOptions({
    queryKey: ['projects'],
    queryFn: ({ signal }) => get<ProjectCard[]>('/projects', signal),
  })

export const projectQuery = (slug: string) =>
  queryOptions({
    queryKey: ['project', slug],
    queryFn: ({ signal }) => get<Project>(`/projects/${encodeURIComponent(slug)}`, signal),
  })

export const mapQuery = (slug: string) =>
  queryOptions({
    queryKey: ['map', slug],
    queryFn: ({ signal }) => get<MapView>(`/projects/${encodeURIComponent(slug)}/map`, signal),
    // A new state of a map is compared as a whole, and not piece by piece.
    structuralSharing: false,
  })

export const activityQuery = () =>
  queryOptions({
    queryKey: ['activity'],
    queryFn: ({ signal }) => get<Activity[]>('/activity', signal),
  })

export const devicesQuery = () =>
  queryOptions({
    queryKey: ['devices'],
    queryFn: ({ signal }) => get<Device[]>('/account/devices', signal),
    staleTime: 0,
  })

export const tokensQuery = () =>
  queryOptions({
    queryKey: ['tokens'],
    queryFn: ({ signal }) => get<Token[]>('/account/tokens', signal),
    staleTime: 0,
  })
