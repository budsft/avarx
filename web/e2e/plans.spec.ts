import { expect, test } from './test'

test('a person writes a plan and watches an AI do it', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await page.goto('/boat/plans')
  await page.getByRole('link', { name: 'New plan' }).click()
  await page.getByLabel('What it is about').fill('Remember the stop')
  const text = page.getByRole('textbox', { name: 'Plan' })
  await text.fill('Riders lose their place.')
  await page.getByRole('button', { name: 'Add a step' }).click()
  await text.press('Control+End')
  await text.pressSequentially('Keep the last stop\nOffer it again\n\n')
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('0 of 2 steps')).toBeVisible()

  const read = await agent.call('plan_read', { project: 'boat' })
  const [plan] = /(?<=Plan )\d+/.exec(read) ?? []
  const [first, second] = [...read.matchAll(/⟦(\d+) todo⟧/g)].map(([, id]) => Number(id))
  const update = (step: number | undefined, state: string, note?: string) =>
    agent.call('plan_update', { project: 'boat', plan: Number(plan), steps: [{ step, state, note }] })
  await update(first, 'doing')
  await expect(page.getByText('Claude began just now')).toBeVisible()
  await expect(page.getByRole('radio', { name: 'Doing' })).toBeChecked()
  await update(first, 'done')
  await expect(page.getByRole('checkbox', { name: 'Keep the last stop' })).toBeChecked()
  await update(second, 'blocked', 'The design in `web/app.ts` is missing.')
  await expect(page.getByRole('link', { name: 'web/app.ts' })).toBeVisible()

  // It stands on the front page until the person has dealt with it.
  await page.getByRole('link', { name: 'Projects' }).click()
  await page.getByRole('link', { name: 'Offer it again' }).click()
  await page.getByRole('checkbox', { name: 'Offer it again' }).click()
  await expect(page.getByText('Finished just now')).toBeVisible()
  await page.getByRole('link', { name: 'Projects' }).click()
  await expect(page.getByRole('heading', { name: 'boat', exact: false }).first()).toBeVisible()
  await expect(page.getByText('Needs you')).toBeHidden()
})

test('an AI drafts a plan and the person makes it ready', async ({ page, avarx }) => {
  const agent = await avarx.mapped()
  await agent.call('plan_write', {
    project: 'boat',
    plans: [{ title: 'Show delays', text: 'Riders wait in the rain.\n\n- [ ] Read the feed' }],
  })
  await page.goto('/boat/plans')
  await expect(page.getByText('Drafted by Claude, for you to read')).toBeVisible()
  await page.getByRole('link', { name: 'Show delays' }).click()
  await expect(page.getByText('Drafted just now by Claude')).toBeVisible()
  await page.getByRole('radio', { name: 'Ready' }).check()
  await expect(page.getByText(/^Do plan \d+ in Avarx\.$/)).toBeVisible()
  await expect(page.getByText('Drafted just now by Claude')).toBeHidden()
  expect(await agent.call('plan_read', { project: 'boat' })).toContain('Read the feed ⟦')
})
