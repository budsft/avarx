import { expect, expectConsole, test } from './test'

test('a person keeps a task, and watches an AI do it when asked', async ({ page, avarx, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const agent = await avarx.mapped()
  await page.goto('/boat')
  await page.getByRole('link', { name: 'Varkeep' }).click()
  await expect(page.getByText('There is nothing here yet.')).toBeVisible()
  await page.getByLabel('New task').fill('Remember the stop')
  await page.keyboard.press('Enter')
  const open = page.getByRole('list', { name: 'Open' })
  await expect(open.getByRole('heading', { name: 'Remember the stop' })).toBeVisible()
  await expect(page.getByLabel('New task')).toHaveValue('')
  await expect(page.getByRole('link', { name: 'Varkeep 1 open' })).toBeVisible()

  await open.getByRole('button', { name: 'Edit' }).click()
  await page.getByLabel('What your AI should know').fill('Riders lose their place, see `src/db.rs`.')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(open.getByRole('link', { name: 'src/db.rs' })).toBeVisible()
  await open.getByRole('button', { name: 'Do task 1' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Do task 1 from Avarx.')

  const update = (state: string, note?: string) =>
    agent.call('varkeep_update', { project: 'boat', number: 1, state, note })
  expect(await agent.call('varkeep_read', { project: 'boat', number: 1 })).toContain('Riders lose')
  await update('doing')
  await expect(open).toContainText('Claude began just now.')
  await update('done', 'It is kept in `src/db.rs`.')
  await expect(page.getByText('Everything is done.')).toBeVisible()
  await page.locator('summary', { hasText: 'Done' }).click()
  await expect(page.getByText('It is kept in')).toBeVisible()
  await page.getByText('What it said').click()
  await expect(page.getByText('Riders lose their place')).toBeVisible()
  await page.getByRole('button', { name: 'Open again' }).click()
  await open.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByText('There is nothing here yet.')).toBeVisible()
})

test('what an AI was asked to keep stands on the front page', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await page.goto('/')
  await expect(page.getByText('Lately')).toBeVisible()
  await expect(page.getByText('In the Varkeep')).toBeHidden()
  const tasks = [{ title: 'Show delays', text: 'Riders wait in the rain.' }, { title: 'Count night riders' }]
  await agent.call('varkeep_write', { project: 'boat', tasks })
  await expect(page.getByText('put 2 tasks into the Varkeep')).toBeVisible()
  await page.getByRole('link', { name: 'Show delays' }).click()
  await expect(page).toHaveURL(/\/boat\/varkeep#task-1$/)
  await expect(page.getByText('Riders wait in the rain.')).toBeVisible()

  // Plans became tasks with the same number.
  await page.goto('/boat/plans/2')
  await expect(page).toHaveURL(/\/boat\/varkeep#task-2$/)
  await page.goto('/boat/plans')
  await expect(page).toHaveURL(/\/boat\/varkeep$/)
})

test('nobody saves over a task they have not seen', async ({ page, avarx }) => {
  expectConsole('409')
  const agent = await avarx.mapped()
  const keep = (text: string, number?: number) =>
    agent.call('varkeep_write', { project: 'boat', tasks: [{ title: 'Show delays', text, number }] })
  await keep('On every stop.')
  await page.goto('/boat/varkeep')
  await page.getByRole('button', { name: 'Edit', exact: true }).click()
  await page.getByLabel('What your AI should know').fill('On big stops.')
  await keep('On every stop and boat.', 1)
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('dialog')).toContainText('On every stop and boat.')
  await page.getByRole('button', { name: 'Save mine' }).click()
  await expect(page.getByRole('list', { name: 'Open' })).toContainText('On big stops.')
})
