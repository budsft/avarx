import { expect, test } from './test'

const storage = {
  weight: 'fix',
  title: 'Keep the data folder out of git',
  text: 'A `git add .` would commit it. See `src/db.rs`.',
  places: ['src/db.rs'],
}

test('advice gets a number, leads to the map, and is carried out when asked for', async ({
  page,
  avarx,
  context,
}) => {
  test.slow()
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const agent = await avarx.mapped()
  await page.goto('/boat/advice')
  await expect(page.getByText('No advice yet')).toBeVisible()
  const know = { weight: 'know', title: 'Everything leans on the storage', text: 'Change it with care.' }
  await agent.call('advice_write', { project: 'boat', advice: [know, storage] })

  const fixing = page.getByRole('region', { name: 'Worth fixing' })
  await expect(fixing.getByRole('listitem').first()).toContainText('Advice 2')
  // What is only good to know does not count as something to do.
  await expect(page.getByRole('link', { name: 'Advice 1 open' })).toBeVisible()
  await fixing.getByRole('button', { name: 'Look into advice 2' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('Look into advice 2 from Avarx.')

  await fixing.getByRole('link', { name: 'Storage' }).click()
  const details = page.getByRole('complementary', { name: 'Details' })
  await details.getByRole('link', { name: storage.title }).click()
  await expect(page).toHaveURL(/\/boat\/advice#advice-2$/)

  const update = (state: string, note?: string) =>
    agent.call('advice_update', { project: 'boat', advice: [{ number: 2, state, note }] })
  await update('doing')
  await expect(fixing).toContainText('Claude began just now.')
  await update('done', 'It ignores itself now, because of `src/db.rs`.')
  await expect(fixing).toBeHidden()
  await page.getByText('Settled').click()
  await expect(page.getByText('It ignores itself now')).toBeVisible()
  await page.locator('details').getByRole('link', { name: 'src/db.rs' }).click()
  await expect(details.getByRole('heading', { name: 'Storage' })).toBeVisible()
})

test('a person settles advice, and can take that back', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await agent.call('advice_write', { project: 'boat', advice: [storage] })
  await page.goto('/boat/advice')
  await page.getByRole('button', { name: 'Not worth it' }).click()
  await expect(page.getByText('All of it is settled.')).toBeVisible()
  await page.getByRole('button', { name: 'Undo' }).click()
  await page.getByRole('button', { name: 'Done' }).click()
  const settled = page.locator('summary')
  await settled.click()
  await page.getByRole('button', { name: 'Open again' }).click()
  await expect(page.getByRole('region', { name: 'Worth fixing' })).toBeVisible()
  await page.getByRole('button', { name: 'Not worth it' }).click()
  await settled.click()
  await page.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Delete' }).click()
  await expect(page.getByText('No advice yet')).toBeVisible()
})
