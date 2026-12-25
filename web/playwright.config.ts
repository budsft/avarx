import { defineConfig, devices } from '@playwright/test'

export default defineConfig({
  testDir: './e2e',
  globalSetup: './e2e/setup.ts',
  outputDir: './test-results',
  fullyParallel: true,
  // Every test runs its own server, so more would only slow each other down.
  workers: 4,
  timeout: 20_000,
  expect: { timeout: 4000 },
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['html', { open: 'never' }]] : 'line',
  use: { trace: 'retain-on-failure', colorScheme: 'light', locale: 'en-GB' },
  projects: [
    { name: 'desktop', testIgnore: 'phone.spec.ts', use: { ...devices['Desktop Chrome'] } },
    { name: 'phone', testMatch: 'phone.spec.ts', use: { ...devices['Pixel 7'] } },
  ],
})
