import type { Role } from '~/api/types'

/** What somebody can do in a workspace, to go on after "can". */
export const roles: readonly { value: Role; label: string; can: string }[] = [
  { value: 'viewer', label: 'Viewer', can: 'read everything except sensitive pages' },
  { value: 'editor', label: 'Editor', can: 'read and write everything, including rules and plans for AIs' },
  { value: 'owner', label: 'Owner', can: 'do everything, also delete projects and decide who is here' },
]

export const roleOf = (role: Role) => roles.find(({ value }) => value === role)!
