import { defineConfig, devices } from '@playwright/test'

/** Takes the pictures of the README. `bun run pictures` needs ffmpeg. */
export default defineConfig({
  testDir: '.',
  globalSetup: '../e2e/setup.ts',
  outputDir: '../test-results',
  fullyParallel: true,
  workers: 4,
  timeout: 120_000,
  reporter: 'line',
  use: {
    ...devices['Desktop Chrome'],
    viewport: { width: 1200, height: 750 },
    deviceScaleFactor: 1.5,
    locale: 'en-GB',
    // The full browser can draw with the graphics card. Without it, the clip stutters.
    channel: 'chromium',
    launchOptions: { args: ['--use-angle=gl-egl', '--ignore-gpu-blocklist'] },
  },
})
