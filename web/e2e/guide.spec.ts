import { expect, test } from './test'

test('rules reach an AI, and it can only suggest to change them', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await page.goto('/rules')
  await page.getByRole('button', { name: 'Write rules' }).click()
  await page.getByRole('textbox', { name: 'Rules for every project' }).fill('- Never push.')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('listitem').filter({ hasText: 'Never push.' })).toBeVisible()
  expect(await agent.call('start', { project: 'boat' })).toContain('- Never push.')

  const edits = [{ old: 'Never push.', new: 'Push only when asked.' }]
  await agent.call('suggest', { target: 'rules', edits, reason: 'You ask for it every evening.' })
  await expect(page.getByRole('link', { name: 'Rules 1 waiting' })).toBeVisible()
  await page.getByRole('link', { name: 'Suggestions' }).click()
  await expect(page.getByText('You ask for it every evening.')).toBeVisible()
  await expect(page.getByText('Taken out: - Never push.')).toBeVisible()
  await page.getByRole('button', { name: 'Correct it first' }).click()
  await page.getByLabel('Text to accept').fill('- Push only when I ask you to.')
  await page.getByRole('button', { name: 'Accept' }).click()
  await expect(page.getByText('Nothing to decide')).toBeVisible()
  expect(await agent.call('start', { project: 'boat' })).toContain('- Push only when I ask you to.')
})

test('a skill is written here and used by an AI', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await page.goto('/skills')
  await page.getByRole('link', { name: 'New skill' }).click()
  await page
    .getByLabel('Text of SKILL.md')
    .fill('---\nname: release\ndescription: Publish it.\n---\n\nTag it.')
  await page.getByRole('button', { name: 'Add a file' }).click()
  await page.getByLabel('File name').fill('words.md')
  await page.getByLabel('Text of words.md').fill('Say what is new.')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('heading', { name: 'release' })).toBeVisible()
  await expect(page.getByText('Say what is new.')).toBeVisible()
  expect(await agent.call('skill_read', { name: 'release', file: 'words.md' })).toBe('Say what is new.')

  await page.getByRole('button', { name: 'Delete' }).click()
  await page.getByRole('button', { name: 'Delete skill' }).click()
  await expect(page.getByText('None yet.')).toBeVisible()
  // What comes with Avarx can be read, but not changed.
  await page.getByRole('link', { name: 'vibemap' }).click()
  await expect(page.getByText('Part of Avarx')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Edit' })).toHaveCount(0)
})
