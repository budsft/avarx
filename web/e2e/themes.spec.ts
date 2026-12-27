import type { Page } from '@playwright/test'
import { expect, test } from './test'

/** How many different colours a part of the map has. A blank one has a single one. */
async function colours(page: Page) {
  const shot = await page.getByRole('application').screenshot()
  return page.evaluate(async (data) => {
    const image = new Image()
    image.src = `data:image/png;base64,${data}`
    await image.decode()
    const canvas = new OffscreenCanvas(120, 80)
    const pen = canvas.getContext('2d')!
    pen.drawImage(image, 0, 0, 120, 80)
    const { data: pixels } = pen.getImageData(0, 0, 120, 80)
    const found = new Set<number>()
    for (let at = 0; at < pixels.length; at += 4) {
      found.add(((pixels[at]! >> 4) << 8) | ((pixels[at + 1]! >> 4) << 4) | (pixels[at + 2]! >> 4))
    }
    return found.size
  }, shot.toString('base64'))
}

for (const theme of ['default', 'atlas', 'cyberpunk'] as const) {
  test(`the map is drawn in the theme ${theme}`, async ({ page, avarx }) => {
    test.slow()
    await avarx.mapped()
    await avarx.api.put('/api/account/look', { data: { theme, mode: 'light', ambience: false } })
    await page.goto('/boat?at=src%2Fapi.rs')
    await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
    await expect(page.getByRole('complementary', { name: 'Details' })).toContainText('Knows every address.')
    await expect.poll(() => colours(page), { timeout: 20_000 }).toBeGreaterThan(24)
  })
}

test('changing the theme keeps the map and what is selected', async ({ page, avarx }) => {
  test.slow()
  await avarx.mapped()
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.goto('/boat?at=src%2Fdb.rs')
  await expect(page.getByRole('heading', { name: 'Storage' })).toBeVisible()
  await page.getByRole('link', { name: 'Settings' }).click()
  await page.getByRole('radio', { name: 'Cyberpunk' }).check()
  await page.goBack()
  await expect(page.getByRole('heading', { name: 'Storage' })).toBeVisible()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'cyberpunk')
})
