import type { Report, ResultState, Run, RunResult } from '~/api/types'

/** One project with what was said about it in each run. Not every run has it. */
export type Row = {
  slug: string
  name: string
  cells: { run: Run; result: RunResult | null }[]
  /** The last run that said something. */
  latest: RunResult | null
}

/** Results by project, in the order of the runs. */
export function rowsOf({ runs, results }: Report): Row[] {
  const rows = new Map<string, Row>()
  for (const { project } of results) {
    const [slug, name] = project
    if (!rows.has(slug))
      rows.set(slug, { slug, name, cells: runs.map((run) => ({ run, result: null })), latest: null })
  }
  for (const result of results) {
    const row = rows.get(result.project[0])!
    const cell = row.cells.find(({ run }) => run.id === result.run)
    if (cell) cell.result = result
    if (result.state !== 'waiting') row.latest = result
  }
  return [...rows.values()]
}

/** How often each state is in a run, worst first. */
export function countStates(results: RunResult[]): { state: ResultState; count: number }[] {
  const order: ResultState[] = ['attention', 'fixed', 'fine', 'skipped', 'waiting']
  return order
    .map((state) => ({ state, count: results.filter((result) => result.state === state).length }))
    .filter(({ count }) => count > 0)
}
