import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import type { Look, MapView } from '../src/api/types'
import { root } from '../e2e/paths'
import { type Agent, type Avarx, expect, expectConsole, test } from '../e2e/test'
import { opened, partsOf, tasks } from './avarx'
import { pieces } from './pieces'

const pictures = `${root}docs/pictures/`
mkdirSync(pictures, { recursive: true })

const ffmpeg = (...args: string[]) =>
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', ...args], { stdio: ['ignore', 'inherit', 'inherit'] })

async function take(page: Page, name: string) {
  const shot = test.info().outputPath('shot.png')
  await page.screenshot({ path: shot })
  ffmpeg('-i', shot, '-quality', '86', `${pictures}${name}.webp`)
}

/** Scans this repository, as an AI would do it in its folder. Gives the paths of its files. */
async function scan(avarx: Avarx, agent: Agent) {
  const command = await agent.call('map_scan', { project: 'avarx' })
  const address = /--to (\S+)/.exec(command)?.[1] ?? ''
  execFileSync(`${root}target/debug/avarx`, ['scan', root, '--to', address], { stdio: 'ignore' })
  const map = (await (await avarx.api.get('/api/projects/avarx/map')).json()) as MapView
  return map.places.map(({ key }) => key)
}

async function begin(avarx: Avarx, look: Look) {
  // Solid warns that the map reads a lot at once, which it is meant to.
  expectConsole('HUGE_FAN_IN')
  const agent = await avarx.agent()
  await agent.call('start', { folder: '/code/avarx', create: true, name: 'Avarx' })
  await avarx.api.put('/api/account/look', { data: look })
  return agent
}

const map = (page: Page) => page.getByRole('application')

/** The camera and the labels take a moment to come to rest. */
const settle = (page: Page) => page.waitForTimeout(3500)

for (const [name, look] of Object.entries({
  default: { theme: 'default', mode: 'light', ambience: false },
  'default-dark': { theme: 'default', mode: 'dark', ambience: false },
  atlas: { theme: 'atlas', mode: 'dark', ambience: false },
  cyberpunk: { theme: 'cyberpunk', mode: 'dark', ambience: false },
} satisfies Record<string, Look>)) {
  test(`the map in ${name}`, async ({ page, avarx }) => {
    const agent = await begin(avarx, look)
    const { parts, last } = partsOf(await scan(avarx, agent))
    for (const { input } of parts) await agent.call('map_write', { project: 'avarx', ...input })
    const told = await agent.call('map_write', { project: 'avarx', ...last })
    expect(told).toContain('Every file has a description')
    await page.goto('/avarx')
    await expect(map(page)).toBeVisible()
    await settle(page)
    await take(page, name)
  })
}

/**
 * Lays a terminal over the list of contents. It shows what the test does at
 * that moment, which is what an AI would do.
 */
async function openTerminal(page: Page) {
  await page.evaluate(() => {
    const terminal = document.createElement('div')
    terminal.id = 'terminal'
    Object.assign(terminal.style, {
      position: 'fixed',
      inset: '64px auto 12px 96px',
      width: '272px',
      padding: '14px 16px',
      zIndex: '99',
      pointerEvents: 'none',
      whiteSpace: 'pre-wrap',
      overflow: 'hidden',
      font: '12.5px/1.75 "JetBrains Mono Variable", monospace',
      color: '#b9c0d8',
      background: '#090915',
      border: '1px solid #2b2f4d',
      borderRadius: '6px',
    } satisfies Partial<CSSStyleDeclaration>)
    document.body.append(terminal)
  })
  const add = (text: string, color = '') =>
    page.evaluate(
      ([text, color]) => {
        const piece = document.createElement('span')
        piece.textContent = text!
        piece.style.color = color!
        document.getElementById('terminal')!.append(piece)
      },
      [text, color],
    )
  return {
    say: async (text: string) => {
      await add('> ', '#ff4fb4')
      for (const letter of text) {
        await add(letter, '#ffffff')
        await page.waitForTimeout(60)
      }
      await add('\n\n')
    },
    call: async (tool: string, about: string) => {
      await add(tool, '#4fe3e3')
      await add(` ${about}\n`)
    },
    answer: (text: string) => add(`\n${text}\n`, '#ffffff'),
  }
}

test('vibemap this', async ({ page, avarx }) => {
  const agent = await begin(avarx, { theme: 'cyberpunk', mode: 'dark', ambience: false })
  await page.setViewportSize({ width: 1280, height: 720 })
  await page.goto('/avarx')
  await page.waitForTimeout(500)
  const terminal = await openTerminal(page)

  const frames: { at: number; file: string }[] = []
  let isFilming = true
  const film = (async () => {
    while (isFilming) {
      const at = performance.now()
      const file = test.info().outputPath(`${String(frames.length).padStart(4, '0')}.jpg`)
      await page.screenshot({ path: file, type: 'jpeg', quality: 95, scale: 'css' })
      frames.push({ at, file })
    }
  })()

  await terminal.say('vibemap this')
  await page.waitForTimeout(400)
  const { parts, last } = partsOf(await scan(avarx, agent))
  const files = parts.reduce((sum, { count }) => sum + count, 0)
  await terminal.call('map_scan', `${files} files\n`)
  await expect(map(page)).toBeVisible()
  await page.waitForTimeout(2500)
  for (const { name, input } of parts) {
    await agent.call('map_write', { project: 'avarx', ...input })
    await terminal.call('map', name)
    // The map grows and shrinks while regions form.
    await page.getByRole('button', { name: 'Whole map' }).click()
    await page.waitForTimeout(500)
  }
  await agent.call('map_write', { project: 'avarx', ...last })
  await page.getByRole('button', { name: 'Whole map' }).click()
  await terminal.answer('The map is ready.')
  await page.waitForTimeout(3000)
  await page.getByPlaceholder('Find a file or name').fill(opened)
  await page.keyboard.press('Enter')
  await page.waitForTimeout(3500)
  isFilming = false
  await film

  const list = test.info().outputPath('frames.txt')
  const lasting = frames.map(({ at, file }, index) => {
    const next = frames[index + 1]?.at ?? at + 2500
    return `file '${file}'\nduration ${((next - at) / 1000).toFixed(3)}`
  })
  writeFileSync(list, lasting.join('\n'))
  const video = ['-f', 'concat', '-safe', '0', '-i', list, '-loop', '0']
  ffmpeg(
    ...video,
    '-vf',
    'setpts=PTS/1.8,fps=15,scale=1000:-1:flags=lanczos',
    '-c:v',
    'libwebp_anim',
    '-quality',
    '62',
    '-compression_level',
    '5',
    `${pictures}vibemap.webp`,
  )
})

test.describe(() => {
  // A larger scale does not reach into the frames of the pieces.
  test.use({ deviceScaleFactor: 1 })
  test('the Vardrobe', async ({ page, avarx }) => {
    const agent = await begin(avarx, { theme: 'default', mode: 'light', ambience: false })
    for (const piece of pieces) await agent.call('vardrobe_save', { project: 'avarx', ...piece })
    await page.goto('/vardrobe')
    await expect(page.locator('iframe')).toHaveCount(pieces.length)
    await page.waitForTimeout(1500)
    await take(page, 'vardrobe')
  })
})

test('the Varkeep', async ({ page, avarx }) => {
  const agent = await begin(avarx, { theme: 'default', mode: 'light', ambience: false })
  await agent.call('varkeep_write', { project: 'avarx', tasks })
  await agent.call('varkeep_update', { project: 'avarx', number: 3, state: 'doing' })
  await page.goto('/avarx/varkeep')
  await expect(page.getByText('Claude began just now')).toBeVisible()
  await take(page, 'taskeep')
})

test('the card that links to the repository show', async ({ page, avarx }) => {
  const agent = await begin(avarx, { theme: 'atlas', mode: 'dark', ambience: false })
  const { parts } = partsOf(await scan(avarx, agent))
  for (const { input } of parts) await agent.call('map_write', { project: 'avarx', ...input })
  // GitHub asks for 1280 by 640. The frame of the app is left out.
  await page.setViewportSize({ width: 1280 + 90, height: 640 + 56 })
  await page.goto('/avarx')
  await expect(map(page)).toBeVisible()
  await settle(page)
  await page.evaluate(() => {
    const isFrame = '[aria-label="Contents"], [aria-label="View"]'
    for (const part of document.querySelectorAll<HTMLElement>(isFrame)) part.style.visibility = 'hidden'
    const card = document.createElement('div')
    Object.assign(card.style, {
      position: 'fixed',
      left: '146px',
      top: '230px',
      width: '270px',
      zIndex: '99',
      textShadow: '0 2px 12px #000',
    } satisfies Partial<CSSStyleDeclaration>)
    const logo = document.querySelector('nav svg, .rail svg')!.cloneNode(true) as SVGElement
    Object.assign(logo.style, { width: '84px', height: '84px' })
    const name = document.createElement('p')
    name.className = 'display'
    name.textContent = 'Avarx'
    Object.assign(name.style, { fontSize: '76px', lineHeight: '1.1' })
    const line = document.createElement('p')
    line.textContent = 'The place your AI maps and reports to.'
    Object.assign(line.style, { fontSize: '25px', lineHeight: '1.3' })
    card.append(logo, name, line)
    document.body.append(card)
  })
  const box = (await map(page).boundingBox())!
  const shot = test.info().outputPath('shot.png')
  await page.screenshot({ path: shot, scale: 'css', clip: { ...box, width: 1280, height: 640 } })
  ffmpeg('-i', shot, '-q:v', '2', `${pictures}social.jpg`)
})
