import type { CreatedInvitation } from '../src/api/types'
import { expect, test } from './test'

test('nothing is wider than a phone', async ({ page, avarx }) => {
  test.slow()
  const agent = await avarx.mapped()
  const long = 'a-word-without-any-place-to-break-it-that-is-wider-than-a-phone'
  const body = `See ${long}.\n\n| One | Two | Three | Four |\n| --- | --- | --- | --- |\n| ${long} | ${long} | c | d |\n\n\`\`\`\nrun --${long}\n\`\`\``
  await agent.call('varchive_write', { project: 'boat', title: long, body })
  await agent.call('advice_write', {
    project: 'boat',
    advice: [{ weight: 'fix', title: long, text: body, places: ['src/db.rs', 'src/api.rs#router'] }],
  })
  const kept = [
    { title: long, text: body },
    { title: `${long}-2`, text: body },
  ]
  await agent.call('varkeep_write', { project: 'boat', tasks: kept })
  await agent.call('varkeep_update', { project: 'boat', number: 1, state: 'done', note: long })
  await avarx.api.put('/api/rules', { data: { body, updatedAt: null } })
  await agent.call('suggest', { target: 'rules', body: `${body}\n\nMore.`, reason: long })
  await agent.call('vardrobe_save', {
    project: 'boat',
    name: long.slice(0, 60),
    kind: 'button',
    tags: ['one', 'two', 'three'],
    html: `<button>${long}</button>`,
    source_path: `web/${long}.ts`,
  })
  await avarx.post('/routines', {
    name: long,
    body,
    every: 'day',
    enabled: true,
    projects: null,
    updatedAt: null,
  })
  const round = await agent.call('routine_start', { routine: long })
  const run = Number(/Run (\d+)/.exec(round)?.[1])
  await agent.call('routine_report', {
    run,
    results: [{ project: 'boat', state: 'attention', summary: long }],
  })

  const { link } = await avarx.post<CreatedInvitation>('/people/invitations', {
    role: 'editor',
    note: `${long} ${long}`.slice(0, 80),
  })
  const mustFit = async (what: string) => {
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    expect(overflow, what).toBeLessThanOrEqual(0)
  }

  for (const [path, title] of [
    ['/', 'Projects'],
    ['/boat?at=src%2Fapi.rs', 'Boat'],
    ['/boat/varchive', 'Varchive – Boat'],
    [`/boat/varchive/${long.slice(0, 60)}`, `${long} – Boat`],
    ['/boat/varchive/new', 'New page'],
    ['/boat/advice', 'Advice – Boat'],
    ['/boat/varkeep#task-1', 'Varkeep – Boat'],
    ['/boat/rules', 'Rules – Boat'],
    ['/vardrobe', 'Vardrobe'],
    ['/vardrobe/1', `${long.slice(0, 60)} – Vardrobe`],
    ['/reports', 'Reports'],
    [`/routines/${long.slice(0, 60)}`, `${long} – Reports`],
    ['/routines/new', 'New routine'],
    ['/rules', 'Rules'],
    ['/skills', 'Skills'],
    ['/skills/vibemap', 'vibemap – Skills'],
    ['/skills/new', 'New skill'],
    ['/suggestions', 'Suggestions'],
    ['/settings/look', 'Settings'],
    ['/settings/connect', 'Settings'],
    ['/settings/people', 'Settings'],
    ['/settings/account', 'Settings'],
    [link.slice(avarx.url.length), 'Invitation'],
  ] as const) {
    await page.goto(path)
    await expect(page).toHaveTitle(`${title} – Avarx`)
    await mustFit(path)
  }

  // Signed out, the same link shows its form.
  await page.context().clearCookies()
  await page.reload()
  await expect(page.getByRole('button', { name: 'Join' })).toBeVisible()
  await mustFit('joining')
})
