import { expect, test } from 'vitest'
import { filesOf } from './import'

const file = (path: string, text = path) => ({
  name: path.split('/').at(-1)!,
  webkitRelativePath: path,
  size: text.length,
  text: () => Promise.resolve(text),
})

test('a skill is taken from the folder its SKILL.md is in', async () => {
  const files = await filesOf([
    file('skills/release/notes/tags.md'),
    file('skills/release/SKILL.md'),
    file('skills/release/.git/config'),
    file('skills/readme.md'),
  ])
  expect(files.map(({ path }) => path)).toEqual(['SKILL.md', 'notes/tags.md'])
})

test('what cannot be a skill is refused with a reason', async () => {
  await expect(filesOf([file('a/readme.md')])).rejects.toThrow('no SKILL.md')
  await expect(filesOf([file('x/a/SKILL.md'), file('x/b/SKILL.md')])).rejects.toThrow('one by one')
  await expect(filesOf([file('a/SKILL.md'), file('a/logo.png', 'P\0NG')])).rejects.toThrow('not a text')
})
