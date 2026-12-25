import { expect, test } from './test'

test('nothing is wider than a phone', async ({ page, avarx }) => {
  await avarx.mapped()
  for (const path of [
    '/',
    '/bus?at=src%2Fapi.rs',
    '/settings/look',
    '/settings/connect',
    '/settings/account',
  ]) {
    await page.goto(path)
    await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible()
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    expect(overflow, path).toBeLessThanOrEqual(0)
  }
})
