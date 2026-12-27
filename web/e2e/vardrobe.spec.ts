import { expect, test } from './test'

const button = {
  project: 'boat',
  name: 'Ghost button',
  kind: 'button',
  tags: ['ghost'],
  summary: 'Only its edge is there.',
  html: '<button class="ghost">Next stop</button>',
  css: '.ghost { padding: 10px }',
  js: "document.querySelector('.ghost').onclick = (event) => { event.target.textContent = 'Stopping' }",
  source_path: 'web/app.ts',
}

test('a piece appears, runs on its own, and is found again', async ({ page, avarx }) => {
  // It also opens a map, which takes its time without a graphics card.
  test.slow()
  const agent = await avarx.mapped()
  await page.goto('/vardrobe')
  await expect(page.getByText('Nothing hangs here yet')).toBeVisible()
  await agent.call('vardrobe_save', button)
  await agent.call('vardrobe_save', { ...button, name: 'Dial', kind: 'input', tags: ['round'] })
  await expect(page.getByText('2 pieces from 1 project')).toBeVisible()

  await page.getByRole('button', { name: 'Buttons' }).click()
  await expect(page.getByRole('link', { name: 'Dial' })).toHaveCount(0)
  await page.getByRole('searchbox', { name: 'Find a piece' }).fill('dial')
  await page.getByRole('button', { name: 'Show all pieces' }).click()
  await page.getByRole('link', { name: 'Ghost button' }).click()

  const piece = page.frameLocator('iframe[title="Ghost button, running"]')
  await piece.getByRole('button', { name: 'Next stop' }).click()
  await expect(piece.getByRole('button', { name: 'Stopping' })).toBeVisible()
  await page.getByRole('button', { name: 'Again' }).click()
  await expect(piece.getByRole('button', { name: 'Next stop' })).toBeVisible()

  await agent.call('vardrobe_get', { number: 1, into: 'boat' })
  await expect(page.getByRole('complementary', { name: 'About this piece' })).toContainText('Taken byBoat')
  await page.getByRole('button', { name: 'Edit' }).click()
  await page.getByLabel('Name').fill('Quiet button')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByRole('heading', { name: 'Quiet button' })).toBeVisible()
  // From the piece to its place on the map, and back.
  await page.getByRole('link', { name: 'web/app.ts' }).click()
  await page.getByRole('link', { name: 'Quiet button' }).click()
  await page.getByRole('button', { name: 'Throw away' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Throw away' }).click()
  await expect(page.getByText('1 piece from 1 project')).toBeVisible()
})

test('a preview cannot reach the app around it', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  const js = `
    const out = document.querySelector('p')
    try { parent.document.title; out.textContent = 'in' } catch { out.textContent = 'shut in' }
    fetch('/api/projects').then(() => out.append(', reached'), () => out.append(', alone'))
  `
  await agent.call('vardrobe_save', { ...button, html: '<p></p>', js })
  // The browser says that it has refused the request, which is what we want.
  test.info().annotations.push({ type: 'console', description: 'Content Security Policy' })
  test.info().annotations.push({ type: 'console', description: 'Fetch API cannot load' })
  await page.goto('/vardrobe/1')
  const piece = page.frameLocator('iframe[title="Ghost button, running"]')
  await expect(piece.locator('p')).toHaveText('shut in, alone')
})

// 24 by 16 pixels, as `avifenc` and `cjxl` write them.
const pictures = {
  AVIF: 'AAAAIGZ0eXBhdmlmAAAAAGF2aWZtaWYxbWlhZk1BMUEAAADrbWV0YQAAAAAAAAAhaGRscgAAAAAAAAAAcGljdAAAAAAAAAAAAAAAAAAAAAAOcGl0bQAAAAAAAQAAAB5pbG9jAAAAAEQAAAEAAQAAAAEAAAETAAAAJwAAAChpaW5mAAAAAAABAAAAGmluZmUCAAAAAAEAAGF2MDFDb2xvcgAAAABqaXBycAAAAEtpcGNvAAAAFGlzcGUAAAAAAAAAGAAAABAAAAAQcGl4aQAAAAADCAgIAAAADGF2MUOBIAAAAAAAE2NvbHJuY2x4AAEADQAGgAAAABdpcG1hAAAAAAAAAAEAAQQBAoMEAAAAL21kYXQSAAoIOBDv7SAhoNIyGReCYwTCSSSTKAAAAFfXHYrJTw5SDkiSBHY=',
  'JPEG XL': '/woDBwATiAIAlAC1n+AljM32wiAh4Qxl26wjQc2H9oCHH8PbLLCUDOESyDVXlSQA',
}

test('a part that no browser can run is shown as a small picture', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  for (const [name, picture] of Object.entries(pictures)) {
    await agent.call('vardrobe_save', { project: 'boat', name, kind: 'other', picture })
  }
  for (const [index, name] of Object.keys(pictures).entries()) {
    await page.goto(`/vardrobe/${index + 1}`)
    const image = page.getByRole('img', { name, exact: true })
    await expect(image).toHaveJSProperty('naturalWidth', 24)
  }
})
