import { expect, test } from './test'

test('a routine is written, an AI makes the round, and a person settles the rest', async ({
  page,
  avarx,
}) => {
  const agent = await avarx.mapped()
  await agent.call('start', { folder: '/code/tram', create: true, name: 'Tram' })
  await page.goto('/reports')
  await page.getByRole('link', { name: 'Write a routine' }).click()
  await page.getByRole('button', { name: 'Security alerts' }).click()
  await expect(page.getByLabel('What to do in each project')).toHaveValue(/dependabot\/alerts/)
  await page.getByRole('radio', { name: 'Only some' }).check()
  await page.getByRole('checkbox', { name: 'Boat' }).check()
  await page.getByRole('checkbox', { name: 'Tram' }).check()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('heading', { name: 'Security alerts' })).toBeVisible()
  await expect(page.getByText('Every day. Boat and Tram.')).toBeVisible()

  await page.getByRole('link', { name: 'Reports', exact: true }).last().click()
  await expect(page.getByText('Due')).toBeVisible()
  const round = await agent.call('routine_start', { routine: 'Security alerts' })
  const run = Number(/Run (\d+)/.exec(round)?.[1])
  const report = (project: string, state: string, summary: string) =>
    agent.call('routine_report', { run, results: [{ project, state, summary }] })
  await report('boat', 'fine', 'No open alerts.')
  await expect(page.getByText('Under way: 1 of 2 projects')).toBeVisible()
  await report('tram', 'attention', 'Raise Next.js to 17?')
  await expect(page.getByText('Under way')).toBeHidden()

  const waiting = page.getByRole('region', { name: 'Needs you' })
  await expect(waiting).toContainText('Raise Next.js to 17?')
  await expect(page.getByRole('link', { name: 'Reports 1 waiting' })).toBeVisible()
  await waiting.getByRole('button', { name: 'Dealt with' }).click()
  await expect(waiting).toBeHidden()
  await page.getByRole('button', { name: 'Undo' }).click()
  await expect(waiting).toBeVisible()

  // An older mark shows what was said then.
  const again = await agent.call('routine_start', { routine: 'Security alerts' })
  await agent.call('routine_report', {
    run: Number(/Run (\d+)/.exec(again)?.[1]),
    results: [{ project: 'tram', state: 'fixed', summary: 'Raised it.' }],
  })
  const line = page.getByRole('listitem').filter({ hasText: /^Tram/ })
  await expect(line).toContainText('Raised it.')
  await line.getByRole('button', { name: 'Needs you' }).click()
  await expect(line).toContainText('Raise Next.js to 17?')
  await expect(waiting).toBeHidden()
})
