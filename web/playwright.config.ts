// Browser tests of the web app in demo mode (no server needed): every page must
// update without a reload (Kees's standing rule).
import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "tests",
  timeout: 20_000,
  // CI shares kireserver with GPU and build jobs (load 20+): one retry there turns a timing flake
  // into a pass, a real failure still fails twice (KG-01). Locally a failure fails at once.
  retries: process.env.CI ? 1 : 0,
  // At most 4 browsers at once in CI: its PCs do other work too, and with 8 each test got so little of the
  // processor that a demo answer of 3 seconds took over 15 (2026-12-22).
  workers: process.env.CI ? 4 : undefined,
  reporter: [["list"]],
  use: { baseURL: "http://localhost:5173", trace: "off" },
  // A fake microphone (and no permission prompt) and audio that may play without a click,
  // for the voice tests.
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"], launchOptions: { args: [
    "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream", "--autoplay-policy=no-user-gesture-required",
  ] } } }],
  webServer: { command: "node build.mjs --serve", url: "http://localhost:5173", reuseExistingServer: false, timeout: 60_000 },
});
