import { expect, test } from './test'

test('nothing is wider than a phone', async ({ page }) => {
  for (const path of ['/', '/settings/look', '/settings/connect', '/settings/account']) {
    await page.goto(path)
    await expect(page.getByRole('navigation', { name: 'Main' })).toBeVisible()
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    expect(overflow, path).toBeLessThanOrEqual(0)
  }
})
