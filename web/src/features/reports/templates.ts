import type { Every } from '~/api/types'

/** Routines that many people need, to begin with. */
export const templates: { name: string; about: string; every: Every; body: string }[] = [
  {
    name: 'Security alerts',
    about: 'Known holes in your packages, closed where that is safe.',
    every: 'day',
    body: `Look for known vulnerabilities, and close them where that is safe.

1. Ask GitHub for the open alerts:

   \`\`\`
   gh api "repos/{owner}/{repo}/dependabot/alerts?state=open" --jq '.[] | "#\\(.number) \\(.security_advisory.severity) \\(.dependency.package.name), fixed in \\(.security_vulnerability.first_patched_version.identifier)"'
   \`\`\`

   If alerts are switched off for the repository, report \`attention\` and say so.
2. See whether Dependabot has a pull request for it already: \`gh pr list --author app/dependabot\`.
3. Raise what can be raised without a new major version, on a branch of its own. Then run the tests and checks of the project.
4. If they pass, open one pull request for all of it. Do not merge it.

Report \`fine\` if nothing is open, and \`fixed\` with a link to the pull request. Report \`attention\` for what has no fix, or needs a new major version, with how severe it is.`,
  },
  {
    name: 'Failing checks',
    about: 'Whether the main branch still builds, and why not.',
    every: 'day',
    body: `See whether the checks of the main branch pass.

1. \`gh run list --limit 10 --json databaseId,headBranch,conclusion,workflowName,createdAt\`, and look at the latest run of each workflow on the main branch.
2. If one has failed, read why: \`gh run view <id> --log-failed\`.
3. If the reason is small and clear, such as a test that needs a new date, correct it on a branch and open a pull request.

Report \`fine\` if all of them pass or there are none. Otherwise begin with the reason, and link to the run.`,
  },
  {
    name: 'Packages out of date',
    about: 'Small updates in one pull request, large ones as a list.',
    every: 'week',
    body: `Keep the packages up to date without breaking anything.

1. List what is out of date with the package manager of the project, such as \`npm outdated\`, \`bun outdated\` or \`cargo update --dry-run\`.
2. Raise everything that does not change its major version, on a branch of its own. Run the tests and checks.
3. If they pass, open one pull request. If they fail, find out which package it is and leave that one out.

Report \`fixed\` with the pull request. Name packages with a new major version and what they change, in one line each, with \`attention\` only if the present version is not supported any more.`,
  },
  {
    name: 'Issues and pull requests',
    about: 'Who is waiting for an answer from you.',
    every: 'week',
    body: `Find out who is waiting for an answer.

1. \`gh issue list --state open --json number,title,author,updatedAt,comments\` and \`gh pr list --state open --json number,title,author,updatedAt,reviewDecision,isDraft\`.
2. Leave out drafts, and what the owner of the repository has answered last.

Do not answer, label or close anything. Report \`attention\` if somebody has waited for more than a week. Name what they want in a few words, with a link to each.`,
  },
  {
    name: 'Maps up to date',
    about: 'Describes what has changed since the map was drawn.',
    every: 'week',
    body: `Bring the map of the project in Avarx up to date.

Follow the skill \`vibemap\`. Leave out projects that have never been mapped, and report them as \`skipped\`.

Report \`fine\` if nothing has changed, and otherwise \`fixed\` with what is new in the project, in a sentence that somebody understands who does not read the code.`,
  },
]
