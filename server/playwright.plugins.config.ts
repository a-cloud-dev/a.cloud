import { defineConfig, devices } from '@playwright/test'
import { FIRST_PORT, PORTS } from './resources/e2e-plugins/ports.ts'

export default defineConfig({
  testDir: 'resources/e2e-plugins',
  testMatch: process.env.MEASURE ? '*.measure.ts' : '*.spec.ts',
  fullyParallel: false,
  workers: 1,
  retries: process.env.CI ? 1 : 0,
  reporter: [['list']],
  timeout: 180_000,
  expect: { timeout: 20_000 },
  use: { locale: 'en-US', baseURL: `http://localhost:${FIRST_PORT + Number(process.env.TEST_PARALLEL_INDEX ?? 0)}`, trace: 'retain-on-failure', viewport: { width: 1440, height: 900 } },
  webServer: PORTS.map((port) => ({ command: 'node resources/mock/server.ts', env: { PORT: String(port) }, url: `http://localhost:${port}/up`, reuseExistingServer: false, timeout: 30_000 })),
  projects: [
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport: { width: 1440, height: 900 }, channel: 'chromium' } },
    { name: 'firefox', use: { ...devices['Desktop Firefox'], viewport: { width: 1440, height: 900 }, trace: 'off' } },
    { name: 'webkit', use: { ...devices['Desktop Safari'], viewport: { width: 1440, height: 900 } } },
  ],
})
