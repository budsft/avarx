import { expect, test } from './test'

// Without a graphics card, drawing takes its time.
test.slow()

test('a file is found, and leads to what it is linked to', async ({ page, avarx }) => {
  await avarx.mapped()
  await page.goto('/')
  await page.getByRole('link', { name: 'Boat' }).first().click()
  const contents = page.getByRole('region', { name: 'Contents' })
  await expect(contents.getByText('4 files')).toBeVisible()
  await expect(contents.getByRole('button', { name: 'Server 3' })).toBeVisible()

  await contents.getByRole('searchbox').fill('every address')
  await contents.getByRole('button', { name: 'Routes' }).click()
  const details = page.getByRole('complementary', { name: 'Details' })
  await expect(details.getByRole('heading', { name: 'Routes' })).toBeVisible()
  await expect(details.getByText('src/api.rs')).toBeVisible()

  // The link that only an AI could see, with its reason.
  const caller = details.getByRole('listitem').filter({ hasText: 'Form' })
  await expect(caller).toContainText('calls')
  await expect(caller).toHaveAttribute('title', 'POST /save')
  await caller.getByRole('button').click()
  await expect(details.getByRole('heading', { name: 'Form' })).toBeVisible()
  await page.goBack()
  await expect(details.getByRole('heading', { name: 'Routes' })).toBeVisible()

  // A class and its method, by an address that can be shared.
  await page.goto('/boat?at=src%2Fdb.rs%23Db')
  await expect(details.getByRole('button', { name: 'Db::open' })).toBeVisible()
  await page.getByRole('application').press('Escape')
  await expect(details).toHaveCount(0)
})

test('pressing the map selects what is there', async ({ page, avarx }) => {
  await avarx.mapped()
  await page.goto('/boat?at=src%2Fdb.rs')
  const details = page.getByRole('complementary', { name: 'Details' })
  await expect(details.getByRole('heading', { name: 'Storage' })).toBeVisible()
  const map = page.getByRole('application', { name: 'Map of Boat' })
  await page.waitForTimeout(700)
  const box = (await map.boundingBox())!
  // Next to the edge there is only empty ground.
  await map.click({ position: { x: box.width * 0.5, y: box.height - 8 } })
  await expect(details).toHaveCount(0)
  await page.getByRole('button', { name: 'Whole map' }).click()
  await page.waitForTimeout(900)
  await map.click({ position: { x: box.width * 0.5 + 100, y: box.height * 0.5 } })
  await expect(details).toBeVisible()
})

test('a person corrects a description, and open pages follow', async ({ page, avarx, context }) => {
  const agent = await avarx.mapped()
  const other = await context.newPage()
  await other.goto('/boat?at=web%2Fapp.ts')
  await expect(other.getByRole('heading', { name: 'Form' })).toBeVisible()

  await page.goto('/boat?at=web%2Fapp.ts')
  const details = page.getByRole('complementary', { name: 'Details' })
  await details.getByRole('button', { name: 'Edit' }).click()
  await details.getByLabel('Name').fill('Letter form')
  await details.getByRole('button', { name: 'Save' }).click()
  await expect(details.getByRole('heading', { name: 'Letter form' })).toBeVisible()
  await expect(other.getByRole('heading', { name: 'Letter form' })).toBeVisible()

  await agent.call('map_write', { project: 'boat', files: ['web/app.ts | app | Post | Sends letters.'] })
  await expect(other.getByRole('heading', { name: 'Post' })).toBeVisible()
})
