import type { Browser } from '@playwright/test'
import type { CreatedInvitation } from '../src/api/types'
import { type Avarx, expect, expectConsole, test } from './test'

const password = 'correct horse'

/** A browser in which nobody is signed in. */
const strangerIn = async (browser: Browser, avarx: Avarx) =>
  (await browser.newContext({ baseURL: avarx.url, storageState: { cookies: [], origins: [] } })).newPage()

test('somebody is invited, joins, gets another role and is removed', async ({ page, avarx, browser }) => {
  test.slow()
  await avarx.mapped()
  await page.goto('/settings/people')
  // Whoever is alone here can neither leave nor give up their role.
  await expect(page.getByText('demo (you)')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Leave the workspace' })).toHaveCount(0)

  await page.getByLabel('For whom').fill('Mona')
  await page.getByRole('button', { name: 'Create link' }).click()
  const link = (await page.getByText('/join#').textContent())?.trim() ?? ''
  await expect(page.getByText('This link only works on this computer')).toBeVisible()
  await expect(page.getByText('Editor, invited by demo')).toBeVisible()

  const guest = await strangerIn(browser, avarx)
  await guest.goto(link)
  await expect(guest.getByText('demo invites you to the workspace demo as editor')).toBeVisible()
  await guest.getByLabel('Name').fill('demo')
  await guest.getByLabel('Password').fill(password)
  await guest.getByRole('button', { name: 'Join' }).click()
  await expect(guest.getByRole('alert')).toContainText('taken')
  await guest.getByLabel('Name').fill('mona')
  await guest.getByRole('button', { name: 'Join' }).click()
  await guest.getByRole('link', { name: 'Boat', exact: true }).first().click()
  await guest.getByRole('link', { name: 'Plans' }).click()
  await expect(guest.getByRole('link', { name: 'New plan' }).first()).toBeVisible()

  // The page of the owner hears of all this by itself.
  await expect(page.getByText('mona', { exact: true })).toBeVisible()
  await expect(page.getByText('Open invitations')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Create link' })).toBeVisible()

  // And so does the page of whoever gets another role.
  await page.getByRole('combobox', { name: 'Role of mona' }).click()
  await page.getByRole('option', { name: 'Viewer' }).click()
  await expect(guest.getByRole('link', { name: 'New plan' })).toHaveCount(0)

  await page.getByRole('button', { name: 'Remove mona' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Remove' }).click()
  await expect(page.getByRole('button', { name: 'Remove mona' })).toHaveCount(0)
  // Her page hears of it too, or at the latest when it may not listen any more.
  await expect(guest.getByRole('heading', { name: 'Sign in to Avarx' })).toBeVisible({ timeout: 15_000 })

  await guest.goto(link)
  await expect(guest.getByRole('heading', { name: 'This invitation no longer works' })).toBeVisible()
  await guest.context().close()
})

test('an owner steps down once there is another one, and is asked first', async ({
  page,
  avarx,
  browser,
}) => {
  const { link } = await avarx.post<CreatedInvitation>('/people/invitations', { role: 'owner', note: '' })
  // Whoever is signed in sees that the link works, and does not use it up.
  await page.goto(link)
  await expect(page.getByRole('heading', { name: 'This invitation works' })).toBeVisible()
  const guest = await strangerIn(browser, avarx)
  await guest.goto(link)
  await guest.getByLabel('Name').fill('mona')
  await guest.getByLabel('Password').fill(password)
  await guest.getByRole('button', { name: 'Join' }).click()
  await expect(guest.getByRole('link', { name: 'Settings' })).toBeVisible()
  await guest.context().close()

  await page.goto('/settings/people')
  await page.getByRole('combobox', { name: 'Role of demo' }).click()
  await page.getByRole('option', { name: 'Editor' }).click()
  const question = page.getByRole('dialog', { name: 'Stop being an owner?' })
  await question.getByRole('button', { name: 'Cancel' }).click()
  await expect(page.getByRole('combobox', { name: 'Role of demo' })).toContainText('Owner')
  await page.getByRole('combobox', { name: 'Role of demo' }).click()
  await page.getByRole('option', { name: 'Editor' }).click()
  await question.getByRole('button', { name: 'Become editor' }).click()
  // Editors see who is here, and nothing to press.
  await expect(page.getByText('mona', { exact: true })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Create link' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Remove mona' })).toHaveCount(0)
})

test('an invitation can be taken back', async ({ page, avarx }) => {
  const { link } = await avarx.post<CreatedInvitation>('/people/invitations', {
    role: 'viewer',
    note: 'Igor',
  })
  await page.goto('/settings/people')
  await page.getByRole('button', { name: 'Take back the invitation: Igor' }).click()
  await expect(page.getByText('Open invitations')).toHaveCount(0)
  expectConsole('404')
  await page.goto(link)
  await expect(page.getByRole('heading', { name: 'This invitation no longer works' })).toBeVisible()
})
