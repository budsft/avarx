import { expect, expectConsole, test } from './test'

test('a page is written, and what an AI adds meanwhile is not lost', async ({ page, avarx }) => {
  expectConsole('409')
  const agent = await avarx.mapped()
  await page.goto('/boat')
  await page.getByRole('link', { name: 'Varchive' }).click()
  await page.getByRole('link', { name: 'New page' }).click()
  await page.getByLabel('Title').fill('Deployment')
  const text = page.getByRole('textbox', { name: 'Text' })
  await text.fill('Starts in @src/main.rs. Then see [[Backups]].')
  // Leaving would lose it, so there is a question first.
  await page.getByRole('link', { name: 'Varkeep' }).click()
  await page.getByRole('button', { name: 'Go on writing' }).click()
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('heading', { name: 'Deployment' })).toBeVisible()

  // A page that does not exist yet is written from the link to it.
  await page.getByRole('link', { name: 'Backups' }).click()
  await expect(page.getByLabel('Title')).toHaveValue('Backups')
  await text.fill('Every night.')
  await page.getByRole('button', { name: 'Cancel' }).click()
  await page.getByRole('button', { name: 'Leave' }).click()
  await page.getByRole('link', { name: 'Deployment' }).first().click()

  await page.getByRole('button', { name: 'Edit', exact: true }).click()
  await text.fill('Mine.')
  await agent.call('varchive_write', { project: 'boat', page: 'Deployment', body: 'From the AI.' })
  await page.keyboard.press('Control+s')
  const question = page.getByRole('dialog', { name: 'Somebody else has changed this' })
  await expect(question).toContainText('From the AI.')
  await question.getByRole('button', { name: 'Save mine' }).click()
  await expect(page.locator('.prose')).toHaveText('Mine.')

  await page.getByRole('button', { name: 'History' }).click()
  await page.getByRole('button', { name: /^Claude changed it/ }).click()
  await page.getByRole('button', { name: 'Go back to this' }).click()
  await expect(page.locator('.prose')).toHaveText('From the AI.')
})

test('a page and the map lead to each other', async ({ page, avarx }) => {
  test.slow()
  const agent = await avarx.mapped()
  await page.goto('/boat/varchive')
  // It appears while somebody looks at the list.
  await expect(page.getByText('Nothing written yet')).toBeVisible()
  await agent.call('varchive_write', { project: 'boat', title: 'Storage', body: 'One file.' })
  await page.getByRole('listitem').getByRole('heading').getByRole('link', { name: 'Storage' }).click()
  await expect(page.locator('.prose')).toHaveText('One file.')
  await agent.call('varchive_write', { project: 'boat', page: 'Storage', body: 'One file, see @src/db.rs.' })
  await page.getByRole('link', { name: 'src/db.rs' }).click()
  const details = page.getByRole('complementary', { name: 'Details' })
  await expect(details.getByRole('heading', { name: 'Storage' })).toBeVisible()
  await details.getByRole('link', { name: 'Storage' }).click()
  await expect(page.locator('.prose')).toHaveText('One file, see src/db.rs.')
})

test('links from when it was called wiki still lead to it', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await agent.call('varchive_write', { project: 'boat', title: 'Storage', body: 'One file.' })
  await page.goto('/boat/wiki/storage')
  await expect(page).toHaveURL(/\/boat\/varchive\/storage$/)
  await expect(page.locator('.prose')).toHaveText('One file.')
  await page.goto('/boat/wiki')
  await expect(page).toHaveURL(/\/boat\/varchive$/)
  await expect(page.getByRole('listitem').getByRole('link', { name: 'Storage' }).first()).toBeVisible()
})
