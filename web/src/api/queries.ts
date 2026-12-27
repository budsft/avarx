import { QueryClient, queryOptions } from '@tanstack/solid-query'
import { ApiError, get, post } from './client'
import type {
  Activity,
  Advice,
  Device,
  MapView,
  Offer,
  PageVersion,
  People,
  Piece,
  PieceCard,
  PlanCard,
  PlanView,
  Project,
  ProjectCard,
  Report,
  RoutineText,
  Rules,
  SkillCard,
  SkillText,
  Suggestion,
  Token,
  Waiting,
  Varchive,
  VarchivePage,
} from './types'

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

/**
 * For texts and what they refer to: what has changed is new as a whole, and not
 * merged into what is shown. With Solid 2.0.6, whatever is drawn in the moment of a
 * merge takes a list to be as long as it was before, and never hears of the rest.
 * The first path in a text would not lead to the map.
 */
const asAWhole = { reconcile: () => Symbol() }

/** An address below that of a project. */
export const projectPath = (slug: string, ...parts: (string | number)[]) =>
  ['/projects', slug, ...parts].map((part, index) => (index ? encodeURIComponent(part) : part)).join('/')

export const projectsQuery = () =>
  queryOptions({
    queryKey: ['projects'],
    queryFn: ({ signal }) => get<ProjectCard[]>('/projects', signal),
  })

export const projectQuery = (slug: string) =>
  queryOptions({
    queryKey: ['project', slug],
    queryFn: ({ signal }) => get<Project>(projectPath(slug), signal),
  })

export const mapQuery = (slug: string) =>
  queryOptions({
    queryKey: ['map', slug],
    queryFn: ({ signal }) => get<MapView>(projectPath(slug, 'map'), signal),
    // A new state of a map is compared as a whole, and not piece by piece.
    structuralSharing: false,
  })

export const varchiveQuery = (slug: string) =>
  queryOptions({
    queryKey: ['varchive', slug],
    queryFn: ({ signal }) => get<Varchive>(projectPath(slug, 'varchive'), signal),
    ...asAWhole,
  })

export const varchivePageQuery = (slug: string, page: string) =>
  queryOptions({
    queryKey: ['varchive', slug, page],
    queryFn: ({ signal }) => get<VarchivePage>(projectPath(slug, 'varchive', page), signal),
    ...asAWhole,
  })

export const pageVersionsQuery = (slug: string, page: string) =>
  queryOptions({
    queryKey: ['varchive', slug, page, 'versions'],
    queryFn: ({ signal }) => get<PageVersion[]>(projectPath(slug, 'varchive', page, 'versions'), signal),
  })

export const adviceQuery = (slug: string) =>
  queryOptions({
    queryKey: ['advice', slug],
    queryFn: ({ signal }) => get<Advice[]>(projectPath(slug, 'advice'), signal),
    ...asAWhole,
  })

export const plansQuery = (slug: string) =>
  queryOptions({
    queryKey: ['plans', slug],
    queryFn: ({ signal }) => get<PlanCard[]>(projectPath(slug, 'plans'), signal),
  })

export const planQuery = (slug: string, plan: number) =>
  queryOptions({
    queryKey: ['plans', slug, plan],
    queryFn: ({ signal }) => get<PlanView>(projectPath(slug, 'plans', plan), signal),
    ...asAWhole,
  })

/** The rules of a project, or without one those for all of them. */
export const rulesQuery = (slug?: string) =>
  queryOptions({
    queryKey: slug === undefined ? ['rules'] : ['rules', slug],
    queryFn: ({ signal }) => get<Rules>(slug === undefined ? '/rules' : projectPath(slug, 'rules'), signal),
  })

export const skillsQuery = () =>
  queryOptions({
    queryKey: ['skills'],
    queryFn: ({ signal }) => get<SkillCard[]>('/skills', signal),
  })

export const skillQuery = (name: string) =>
  queryOptions({
    queryKey: ['skills', name],
    queryFn: ({ signal }) => get<SkillText>(`/skills/${encodeURIComponent(name)}`, signal),
  })

export const suggestionsQuery = () =>
  queryOptions({
    queryKey: ['suggestions'],
    queryFn: ({ signal }) => get<Suggestion[]>('/suggestions', signal),
  })

export const vardrobeQuery = () =>
  queryOptions({
    queryKey: ['vardrobe'],
    queryFn: ({ signal }) => get<PieceCard[]>('/vardrobe', signal),
  })

export const pieceQuery = (number: number) =>
  queryOptions({
    queryKey: ['vardrobe', number],
    queryFn: ({ signal }) => get<Piece>(`/vardrobe/${number}`, signal),
  })

export const reportsQuery = () =>
  queryOptions({
    queryKey: ['reports'],
    queryFn: ({ signal }) => get<Report[]>('/reports', signal),
  })

export const reportQuery = (routine: string) =>
  queryOptions({
    queryKey: ['reports', routine],
    queryFn: ({ signal }) => get<Report>(`/reports/${encodeURIComponent(routine)}`, signal),
  })

export const routineQuery = (routine: string) =>
  queryOptions({
    queryKey: ['routines', routine],
    queryFn: ({ signal }) => get<RoutineText>(`/routines/${encodeURIComponent(routine)}`, signal),
  })

/** What needs a person, for the front page and the marks on the menu. */
export const waitingQuery = () =>
  queryOptions({
    queryKey: ['waiting'],
    queryFn: ({ signal }) => get<Waiting>('/waiting', signal),
  })

export const activityQuery = () =>
  queryOptions({
    queryKey: ['activity'],
    queryFn: ({ signal }) => get<Activity[]>('/activity', signal),
  })

/** Who is in the workspace, and who is invited. */
export const peopleQuery = () =>
  queryOptions({
    queryKey: ['people'],
    queryFn: ({ signal }) => get<People>('/people', signal),
  })

/** What a link to join is for, or nothing if it no longer works. */
export const offerQuery = (secret: string) =>
  queryOptions({
    queryKey: ['offer', secret],
    queryFn: () =>
      post<Offer>('/invitation', { secret }).catch((error: unknown) => {
        if (error instanceof ApiError && error.code === 'no_invitation') return null
        throw error
      }),
    staleTime: 0,
    gcTime: 0,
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
