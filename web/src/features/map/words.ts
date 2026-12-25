/** Icons for what files define. */
export const kindIcon = (kind: string) =>
  ({
    class: 'icon-[lucide--box]',
    struct: 'icon-[lucide--box]',
    trait: 'icon-[lucide--puzzle]',
    interface: 'icon-[lucide--puzzle]',
    enum: 'icon-[lucide--list]',
    type: 'icon-[lucide--shapes]',
    component: 'icon-[lucide--app-window]',
    constant: 'icon-[lucide--pin]',
    macro: 'icon-[lucide--wand]',
    test: 'icon-[lucide--flask-conical]',
  })[kind] ?? 'icon-[lucide--square-function]'

const languages: Record<string, string> = {
  rust: 'Rust',
  typescript: 'TypeScript',
  javascript: 'JavaScript',
  css: 'CSS',
  html: 'HTML',
  sql: 'SQL',
  qml: 'QML',
  yaml: 'YAML',
  php: 'PHP',
  docker: 'Docker',
  setup: 'Setup',
}

export const languageName = (language: string) =>
  languages[language] ?? language.charAt(0).toUpperCase() + language.slice(1)

/** `uses 3 times`, `calls`, `renders, uses`. */
export function linkWords(kinds: string[]) {
  const counts = new Map<string, number>()
  for (const kind of kinds) counts.set(kind, (counts.get(kind) ?? 0) + 1)
  return [...counts].map(([kind, count]) => (count > 1 ? `${kind} ×${count}` : kind)).join(', ')
}

/** Where a file can be read on the web, if its host is one we know. */
export function sourceLink(repo: string, commit: string, path: string, line?: number) {
  if (!repo || path.startsWith('outside:')) return null
  const at = commit || 'HEAD'
  const encoded = path.split('/').map(encodeURIComponent).join('/')
  const anchor = line ? `#L${line}` : ''
  const { host } = new URL(repo)
  if (host.includes('gitlab')) return `${repo}/-/blob/${at}/${encoded}${anchor}`
  if (host.includes('bitbucket')) return `${repo}/src/${at}/${encoded}`
  return `${repo}/blob/${at}/${encoded}${anchor}`
}
