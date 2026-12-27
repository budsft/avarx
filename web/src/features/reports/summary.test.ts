import { expect, test } from 'vitest'
import type { Report, ResultState, RunResult } from '~/api/types'
import { countStates, rowsOf } from './summary'

const run = (id: number) => ({ id, startedAt: id, finishedAt: id, who: 'vera', via: '' })
const result = (run: number, project: string, state: ResultState): RunResult => ({
  id: run * 10,
  run,
  project: [project.toLowerCase(), project],
  state,
  summary: `${project} in ${run}`,
  links: [],
  at: run,
  settledAt: null,
})

test('results stand by project, below the run they are from', () => {
  const report: Report = {
    routine: { slug: 'a', name: 'A', every: 'day', enabled: true, isDue: false },
    runs: [run(1), run(2), run(3)],
    // Tram was added after the first run, and nobody has looked at it in the last one.
    results: [
      result(1, 'Boat', 'attention'),
      result(2, 'Boat', 'fixed'),
      result(3, 'Boat', 'fine'),
      result(2, 'Tram', 'fine'),
      result(3, 'Tram', 'waiting'),
    ],
  }
  const rows = rowsOf(report)
  expect(rows.map(({ cells }) => cells.map(({ result }) => result?.state ?? null))).toEqual([
    ['attention', 'fixed', 'fine'],
    [null, 'fine', 'waiting'],
  ])
  expect(rows.map(({ latest }) => latest?.summary)).toEqual(['Boat in 3', 'Tram in 2'])
  expect(countStates(report.results)).toEqual([
    { state: 'attention', count: 1 },
    { state: 'fixed', count: 1 },
    { state: 'fine', count: 2 },
    { state: 'waiting', count: 1 },
  ])
})
