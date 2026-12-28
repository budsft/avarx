import { account, expect, expectConsole, test } from './test'

test.describe('signed out', () => {
  test.use({ storageState: { cookies: [], origins: [] } })

  test('only the right password opens the app', async ({ page }) => {
    expectConsole('400')
    await page.goto('/settings/account')
    await page.getByLabel('Name').fill(account.username)
    await page.getByLabel('Password').fill('not the password')
    await page.getByRole('button', { name: 'Sign in' }).click()
    await expect(page.getByRole('alert')).toContainText('do not match')
    await page.getByLabel('Password').fill(account.password)
    await page.getByRole('button', { name: 'Sign in' }).click()
    // The page that was asked for, not a fixed first page.
    await expect(page.getByRole('heading', { name: 'Devices' })).toBeVisible()
    expect(page.url()).toContain('/settings/account')
  })
})

test('signing out ends the session in every tab', async ({ page, context }) => {
  expectConsole('401')
  const other = await context.newPage()
  await other.goto('/')
  await expect(other.getByRole('link', { name: 'Settings' })).toBeVisible()
  await page.goto('/settings/account')
  await page.getByRole('button', { name: 'Sign out', exact: true }).click()
  await expect(page.getByRole('heading', { name: 'Sign in to Avarx' })).toBeVisible()
  // The server closes its connection, and refuses it when the browser asks again.
  await expect(other.getByRole('heading', { name: 'Sign in to Avarx' })).toBeVisible({ timeout: 12_000 })
})

test('a theme changes the app at once and is there on the next visit', async ({ page }) => {
  await page.goto('/settings/look')
  await expect(page.getByRole('radio', { name: 'Default' })).toBeChecked()
  await page.getByRole('radio', { name: 'Atlas' }).check()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'atlas')
  // Only the default theme is also light.
  await expect(page.getByRole('group', { name: 'Light or dark' })).toHaveCount(0)
  await page.goto('/')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'atlas')
})
