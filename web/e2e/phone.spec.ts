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
  const plan = await avarx.post<number>('/projects/boat/plans', {
    title: long,
    body: `- [ ] ${long}\n  - [ ] ${long}`,
  })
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

  for (const [path, title] of [
    ['/', 'Projects'],
    ['/boat?at=src%2Fapi.rs', 'Boat'],
    ['/boat/varchive', 'Varchive – Boat'],
    [`/boat/varchive/${long.slice(0, 60)}`, `${long} – Boat`],
    ['/boat/varchive/new', 'New page'],
    ['/boat/plans', 'Plans – Boat'],
    [`/boat/plans/${plan}`, `${long} – Boat`],
    ['/boat/plans/new', 'New plan'],
    ['/boat/advice', 'Advice – Boat'],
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
    ['/settings/account', 'Settings'],
  ] as const) {
    await page.goto(path)
    await expect(page).toHaveTitle(`${title} – Avarx`)
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)
    expect(overflow, path).toBeLessThanOrEqual(0)
  }
})
