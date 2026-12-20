import { test, expect } from './fixtures';
import { SettingsPage } from './pages/settings.page';

function withoutExportedAt(payload: Record<string, unknown>) {
	const next = JSON.parse(JSON.stringify(payload));
	delete next.exported_at;
	return next;
}

test('finance settings page loads', async ({ page }) => {
	const sp = new SettingsPage(page);
	await sp.goto();

	await expect(page.locator('h1')).toContainText('Settings');
	await expect(sp.getThemeSection()).toHaveCount(0);
	await expect(sp.getBackupSection()).toBeVisible();
	await expect(sp.getTransactionsExportSection()).toBeVisible();
	await expect(sp.getResetSection()).toBeVisible();
});

test('global settings theme selection persists across modules and header has no theme picker', async ({ page }) => {
	const sp = new SettingsPage(page);
	await sp.gotoGlobal();

	await expect(page.locator('h1')).toContainText('Settings');
	await expect(sp.getThemeSection()).toBeVisible();
	await expect(page.locator('nav [data-theme-picker]')).toHaveCount(0);

	await sp.getThemePicker().selectOption('cupcake');
	await expect(sp.getThemePicker()).toHaveValue('cupcake');
	await expect(page.locator('html')).toHaveAttribute('data-theme', 'cupcake');

	const storedTheme = await page.evaluate(() => window.localStorage.getItem('cashcompass-theme'));
	expect(storedTheme).toBe('cupcake');

	await page.reload();
	await expect(page.locator('html')).toHaveAttribute('data-theme', 'cupcake');
	await expect(sp.getThemePicker()).toHaveValue('cupcake');

	await page.goto('/scratchpad');
	await expect(page.locator('html')).toHaveAttribute('data-theme', 'cupcake');
	await expect(page.locator('nav [data-theme-picker]')).toHaveCount(0);
});

test('backup export returns canonical JSON', async ({ request }) => {
	const response = await request.get('/finance/settings/export/backup');

	expect(response.ok()).toBeTruthy();
	expect(response.headers()['content-type']).toContain('application/json');

	const payload = await response.json();
	expect(payload.format).toBe('cashcompass.backup');
	expect(payload.version).toBe(5);
	expect(payload.app).toEqual({ name: 'CashCompass' });
	expect(payload.schema).toEqual({ entities: ['accounts', 'categories', 'transactions', 'annual_incomes', 'monthly_budgets', 'budget_plans', 'monthly_budget_rollover'] });
	expect(payload.accounts[0].id).toMatch(/^acct_/);
	expect(payload.categories[0].id).toMatch(/^cat_/);
	expect(payload.transactions[0].id).toMatch(/^txn_/);
	expect(payload.annual_incomes).toEqual([]);
	expect(payload.monthly_budgets).toEqual([]);
	expect(payload.budget_plans).toEqual([]);
	expect(payload.monthly_budget_rollover).toEqual([]);
});

test('transactions export returns interoperability CSV', async ({ request }) => {
	const response = await request.get('/finance/settings/export/transactions.csv');

	expect(response.ok()).toBeTruthy();
	expect(response.headers()['content-type']).toContain('text/csv');

	const csv = await response.text();
	expect(csv).toContain('transaction_id,date,amount_cents,amount,label,account,account_type,category,archived_account');
	expect(csv).toContain('Weekly shop');
	expect(csv).toMatch(/txn_[a-f0-9]{32}/);
});

test('backup restore round-trip preserves archived and uncategorized data', async ({ request, page }) => {
	const initialResponse = await request.get('/finance/settings/export/backup');
	const initialBackup = await initialResponse.json();

	const savings = initialBackup.accounts.find((acct: any) => acct.label === 'Savings');
	const dailyExpenses = initialBackup.accounts.find((acct: any) => acct.label === 'Daily Expenses');
	const checking = initialBackup.accounts.find((acct: any) => acct.label === 'Checking');

	expect(savings).toBeTruthy();
	expect(dailyExpenses).toBeTruthy();
	expect(checking).toBeTruthy();

	const archiveResponse = await request.put(`/finance/accounts/${savings.legacy_numeric_id}/archive`);
	expect(archiveResponse.ok()).toBeTruthy();

	const uncategorizedResponse = await request.post('/finance/transactions?account_type=expenses', {
		form: {
			date: '2026-04-19',
			label: 'No category expense',
			amount: '11.11',
			amount_mode: 'debit',
			account_id: String(dailyExpenses.legacy_numeric_id),
			category_id: '0'
		}
	});
	expect(uncategorizedResponse.ok()).toBeTruthy();

	const netWorthResponse = await request.post('/finance/transactions?account_type=net_worth', {
		form: {
			date: '2026-04-19',
			label: 'Manual balance adjustment',
			amount: '1000.00',
			amount_mode: 'credit',
			account_id: String(checking.legacy_numeric_id),
			category_id: '0'
		}
	});
	expect(netWorthResponse.ok()).toBeTruthy();

	const incomeResponse = await request.post('/finance/income', {
		form: {
			tax_year: '2025',
			gross_income: '125000.00',
			federal_tax: '22000.00',
			state_tax: '7000.00',
			notes: 'Backup round-trip',
		},
	});
	expect(incomeResponse.ok()).toBeTruthy();

	const backupResponse = await request.get('/finance/settings/export/backup');
	const expectedBackup = await backupResponse.json();
	expect(expectedBackup.accounts.some((acct: any) => acct.is_archived)).toBe(true);
	expect(expectedBackup.transactions.some((txn: any) => txn.category_id === null)).toBe(true);
	expect(expectedBackup.transactions.some((txn: any) => txn.amount_cents === 100000)).toBe(true);
	expect(expectedBackup.annual_incomes.some((income: any) => income.tax_year === 2025)).toBe(true);
	expect(expectedBackup.accounts.some((acct: any) => acct.label.startsWith('Imported Expenses'))).toBe(false);

	const resetResponse = await request.post('/finance/settings/reset-database');
	expect(resetResponse.ok()).toBeTruthy();

	const restoreResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'cashcompass-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(expectedBackup))
			}
		}
	});
	expect(restoreResponse.ok()).toBeTruthy();
	await expect(restoreResponse.text()).resolves.toContain('Backup restored successfully.');

	const restoredResponse = await request.get('/finance/settings/export/backup');
	const restoredBackup = await restoredResponse.json();

	expect(withoutExportedAt(restoredBackup)).toEqual(withoutExportedAt(expectedBackup));
	expect(restoredBackup.accounts.some((acct: any) => acct.label.startsWith('Imported Expenses'))).toBe(false);

	const sp = new SettingsPage(page);
	await page.goto('/finance/settings?imported=backup');
	await expect(sp.getSuccessAlert()).toContainText('Backup restored successfully.');
});

test('backup import rejects unsupported version', async ({ request, page }) => {
	const response = await request.get('/finance/settings/export/backup');
	const payload = await response.json();
	payload.version = 999;

	const importResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'bad-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(payload))
			}
		}
	});

	expect(importResponse.ok()).toBeTruthy();
	await expect(importResponse.text()).resolves.toContain('Error: unsupported backup version');

	const sp = new SettingsPage(page);
	await page.goto('/finance/settings?error=unsupported+backup+version');
	await expect(sp.getErrorAlert()).toContainText('unsupported backup version');
});

test('backup import rejects unresolved references', async ({ request, page }) => {
	const response = await request.get('/finance/settings/export/backup');
	const payload = await response.json();
	payload.transactions[0].account_id = 'acct_missing';

	const importResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'bad-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(payload))
			}
		}
	});

	expect(importResponse.ok()).toBeTruthy();
	await expect(importResponse.text()).resolves.toContain('Error: transaction account_id does not resolve');

	const sp = new SettingsPage(page);
	await page.goto('/finance/settings?error=transaction+account_id+does+not+resolve%3A+acct_missing');
	await expect(sp.getErrorAlert()).toContainText('transaction account_id does not resolve');
});

test('backup import accepts legacy occurred_at timestamps and preserves their calendar dates', async ({ request }) => {
	const response = await request.get('/finance/settings/export/backup');
	const payload = await response.json();
	const firstId = payload.transactions[0].id;
	const secondId = payload.transactions[1].id;

	payload.transactions[0].occurred_at = '2026-04-01T10:00:00Z';
	payload.transactions[1].occurred_at = '2026-04-01T00:30:00+01:00';

	const importResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'legacy-timestamp-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(payload))
			}
		}
	});

	expect(importResponse.ok()).toBeTruthy();
	const restored = await (await request.get('/finance/settings/export/backup')).json();
	expect(restored.transactions.find((txn: any) => txn.id === firstId).occurred_at).toBe('2026-04-01');
	expect(restored.transactions.find((txn: any) => txn.id === secondId).occurred_at).toBe('2026-04-01');
});

test('backup import rejects malformed occurred_at timestamps', async ({ request }) => {
	const response = await request.get('/finance/settings/export/backup');
	const payload = await response.json();
	payload.transactions[0].occurred_at = '2026-04-01Tnot-a-timeZ';

	const importResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'invalid-timestamp-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(payload))
			}
		}
	});

	expect(importResponse.ok()).toBeTruthy();
	await expect(importResponse.text()).resolves.toContain("Error: invalid occurred_at: '2026-04-01Tnot-a-timeZ'");
});

test('legacy import and export endpoints are removed', async ({ request }) => {
	const endpoints = [
		['GET', '/finance/settings/export/expenses'],
		['POST', '/finance/settings/import/expenses'],
		['GET', '/finance/settings/export/accounts'],
		['POST', '/finance/settings/import/accounts']
	] as const;

	for (const [method, path] of endpoints) {
		const response = method === 'GET'
			? await request.get(path)
			: await request.post(path);
		expect(response.status(), `${method} ${path}`).toBe(404);
	}
});

test('dev-only reset flow clears backup data', async ({ request, page }) => {
	await request.post('/finance/budget/limits', { form: { month: '2024-02', limit_0: '50', limit_1: '100' } });
	await request.post('/finance/budget/categories/0', { form: { month: '2024-02', period: 'annual', amount: '500' } });
	await request.post('/finance/budget/categories/1', { form: { month: '2024-02', period: 'monthly', amount: '100', rollover: 'true' } });
	const response = await request.post('/finance/settings/reset-database');
	expect(response.ok()).toBeTruthy();

	const sp = new SettingsPage(page);
	await page.goto('/finance/settings?reset=1');
	await expect(sp.getSuccessAlert()).toContainText('Database reset successfully.');

	const exportResponse = await request.get('/finance/settings/export/backup');
	const payload = await exportResponse.json();
	expect(payload.accounts).toEqual([]);
	expect(payload.categories).toEqual([]);
	expect(payload.transactions).toEqual([]);
	expect(payload.annual_incomes).toEqual([]);
	expect(payload.monthly_budgets).toEqual([]);
	expect(payload.budget_plans).toEqual([]);
	expect(payload.monthly_budget_rollover).toEqual([]);
});

test('version 1 backups remain importable without annual income', async ({ request }) => {
	const response = await request.get('/finance/settings/export/backup');
	const payload = await response.json();
	payload.version = 1;
	payload.schema = { entities: ['accounts', 'categories', 'transactions'] };
	delete payload.annual_incomes;

	const importResponse = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'version-1-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(JSON.stringify(payload)),
			},
		},
	});

	expect(importResponse.ok()).toBeTruthy();
	const restored = await (await request.get('/finance/settings/export/backup')).json();
	expect(restored.version).toBe(5);
	expect(restored.annual_incomes).toEqual([]);
});
