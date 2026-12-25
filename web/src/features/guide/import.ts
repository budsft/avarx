import type { SkillFile } from '~/api/types'

type Picked = Pick<File, 'name' | 'webkitRelativePath' | 'size' | 'text'>

/** More than this is no text that an AI should read. */
const MOST = 200_000

/**
 * The files of a skill, from a folder that somebody has chosen. Their paths
 * begin where its SKILL.md is, wherever that is in the folder.
 */
export async function filesOf(picked: Picked[]): Promise<SkillFile[]> {
  const path = (file: Picked) => file.webkitRelativePath || file.name
  const mains = picked.map(path).filter((name) => /(^|\/)SKILL\.md$/.test(name))
  const [main] = mains.sort((a, b) => a.split('/').length - b.split('/').length)
  if (main === undefined) throw new Error('There is no SKILL.md in this folder.')
  if (mains.length > 1 && mains[1]!.split('/').length === main.split('/').length)
    throw new Error('There are several skills in this folder. Import them one by one.')
  const base = main.slice(0, -'SKILL.md'.length)
  const files: SkillFile[] = []
  for (const file of picked) {
    const name = path(file)
    if (!name.startsWith(base) || /(^|\/)\./.test(name.slice(base.length))) continue
    if (file.size > MOST) throw new Error(`${name} is too large for a skill.`)
    // eslint-disable-next-line no-await-in-loop
    const content = await file.text()
    if (content.includes('\0')) throw new Error(`${name} is not a text. Take it out of the folder first.`)
    files.push({ path: name.slice(base.length), content })
  }
  return files.sort(
    (a, b) => +(b.path === 'SKILL.md') - +(a.path === 'SKILL.md') || a.path.localeCompare(b.path),
  )
}
