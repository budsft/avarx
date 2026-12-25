export type DiffLine = { kind: 'same' | 'old' | 'new'; text: string }
/** Unchanged lines that are left out. */
export type DiffGap = { kind: 'gap'; count: number }

/** What was taken out of a text and what was put in, line by line. */
export function diffLines(before: string, after: string): DiffLine[] {
  const [a, b] = [before.split('\n'), after.split('\n')]
  let start = 0
  while (start < a.length && start < b.length && a[start] === b[start]) start += 1
  let end = 0
  while (end < a.length - start && end < b.length - start && a.at(-1 - end) === b.at(-1 - end)) end += 1
  const [oldPart, newPart] = [a.slice(start, a.length - end), b.slice(start, b.length - end)]

  // How many lines two rests have in common, from each pair of positions on.
  const width = newPart.length + 1
  const common = new Uint32Array((oldPart.length + 1) * width)
  for (let i = oldPart.length - 1; i >= 0; i -= 1) {
    for (let j = newPart.length - 1; j >= 0; j -= 1) {
      common[i * width + j] =
        oldPart[i] === newPart[j]
          ? common[(i + 1) * width + j + 1]! + 1
          : Math.max(common[(i + 1) * width + j]!, common[i * width + j + 1]!)
    }
  }
  const same = (text: string): DiffLine => ({ kind: 'same', text })
  const lines = a.slice(0, start).map(same)
  let [i, j] = [0, 0]
  while (i < oldPart.length || j < newPart.length) {
    if (i < oldPart.length && j < newPart.length && oldPart[i] === newPart[j]) {
      lines.push(same(oldPart[i]!))
      i += 1
      j += 1
    } else if (
      i < oldPart.length &&
      (j === newPart.length || common[(i + 1) * width + j]! >= common[i * width + j + 1]!)
    ) {
      lines.push({ kind: 'old', text: oldPart[i]! })
      i += 1
    } else {
      lines.push({ kind: 'new', text: newPart[j]! })
      j += 1
    }
  }
  return [...lines, ...a.slice(a.length - end).map(same)]
}

/** Only the changes and a few lines around them. */
export function shortened(lines: DiffLine[], around = 3): (DiffLine | DiffGap)[] {
  const near = lines.map(() => false)
  lines.forEach(({ kind }, index) => {
    if (kind !== 'same') near.fill(true, Math.max(0, index - around), index + around + 1)
  })
  const parts: (DiffLine | DiffGap)[] = []
  let skipped: DiffLine[] = []
  const close = () => {
    // A gap of one line would take as much room as the line.
    if (skipped.length > 1) parts.push({ kind: 'gap', count: skipped.length })
    else parts.push(...skipped)
    skipped = []
  }
  lines.forEach((line, index) => {
    if (!near[index]) {
      skipped.push(line)
      return
    }
    close()
    parts.push(line)
  })
  close()
  return parts
}
