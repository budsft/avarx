import { execFileSync } from 'node:child_process'
import { app, root } from './paths'

const run = (command: string, args: string[], options: { cwd?: string; mode?: string } = {}) =>
  execFileSync(command, args, {
    cwd: options.cwd ?? root,
    env: { ...process.env, ...(options.mode && { NODE_ENV: options.mode }) },
    stdio: ['ignore', 'ignore', 'inherit'],
  })

/**
 * Builds the server, and the web app for development, so that Solid warns
 * about mistakes.
 */
export default function setup() {
  const mode = 'development'
  const options = ['--mode', mode, '--outDir', app, '--emptyOutDir', '--logLevel', 'error']
  run('bunx', ['vite', 'build', ...options], { cwd: `${root}web`, mode })
  run('cargo', ['build', '--quiet', '--bin', 'avarx'])
}
