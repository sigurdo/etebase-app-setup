import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: {
    // In a subdirectory, as on GitHub Pages
    baseURL: "http://localhost:4173/dist/",
  },
  webServer: [
    {
      command: "scripts/test-server.sh",
      url: "http://localhost:3735/api/v1/authentication/is_etebase/",
      timeout: 120_000,
    },
    {
      command: "python3 -m http.server 4173 --bind localhost",
      url: "http://localhost:4173/dist/",
    },
  ],
});
