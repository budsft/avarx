import { expect, test } from './test'

test('an AI is connected with a pasted command, and can be cut off again', async ({
  page,
  avarx,
  playwright,
}) => {
  await page.goto('/')
  await page.getByRole('link', { name: 'Connect an AI' }).click()
  await page.getByLabel('Name').fill('Claude on my laptop')
  await page.getByRole('button', { name: 'Create token' }).click()
  const setup = page.getByRole('region', { name: 'Tell your AI about it' }).locator('pre')
  await expect(setup).toContainText('Bearer avx_')
  const command = await setup.innerText()
  expect(command).toContain(`${avarx.url}/mcp`)
  const [, secret] = /Bearer (avx_\w+)/.exec(command) ?? []
  await expect(page.getByText('Waiting for its first visit')).toBeVisible()

  // The page notices by itself when the AI comes in.
  const headers = { authorization: `Bearer ${secret}` }
  const ai = await playwright.request.newContext({ baseURL: avarx.url, extraHTTPHeaders: headers })
  const call = () => ai.post('/api/v1/tools/start', { data: { folder: '/code/boat', create: true } })
  expect((await call()).ok()).toBe(true)
  await expect(page.getByText('last here just now')).toBeVisible()

  await page.getByRole('link', { name: 'Projects' }).click()
  await expect(page.getByRole('heading', { name: 'boat' })).toBeVisible()
  await expect(page.getByText('added the project')).toBeVisible()

  await page.goto('/settings/connect')
  const revoke = page.getByRole('button', { name: 'Revoke Claude on my laptop' })
  await revoke.click()
  await revoke.click()
  await expect(page.getByText('None yet.')).toBeVisible()
  expect((await call()).status()).toBe(401)
  await ai.dispose()
})

test('a project can be added by hand', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Add a project' }).click()
  await page.getByLabel('Name').fill('Trolley')
  await page.getByLabel('Repository').fill('git@github.com:my-org/trolley.git')
  await page.getByRole('button', { name: 'Add project' }).click()
  await expect(page.getByRole('heading', { name: 'Trolley' })).toBeVisible()
  await expect(page.getByText('vibemap this')).toBeVisible()
  expect(page.url()).toContain('/trolley')
})
