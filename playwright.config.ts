import { defineConfig, devices } from '@playwright/test';

const TEST_PORT = 18082;
const TEST_DB = '/tmp/cashcompass_test.db';

export default defineConfig({
	webServer: {
		command: `CASHCOMPASS_DB_PATH=${TEST_DB} CASHCOMPASS_PORT=${TEST_PORT} CASHCOMPASS_DEV=true ./target/release/cashcompass`,
		port: TEST_PORT,
		reuseExistingServer: false,
		timeout: 30000,
	},
	testDir: 'e2e-tests',
	testMatch: /(.+\.)?(test|spec)\.[jt]s/,
	workers: 1,
	use: { baseURL: `http://localhost:${TEST_PORT}` },
	projects: [
		{
			name: 'desktop',
			use: { ...devices['Desktop Chrome'] },
		},
		{
			name: 'mobile',
			use: { ...devices['Pixel 5'] },
		},
	],
});
