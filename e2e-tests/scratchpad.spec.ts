import { test, expect } from './fixtures';
import { ScratchpadPage } from './pages/scratchpad.page';

test('scratchpad loads isolated with no finance nav or assets', async ({ page }) => {
	const sp = new ScratchpadPage(page);
	await sp.goto();

	await expect(page.locator('h1')).toContainText('Scratchpad');
	await expect(sp.getEditor()).toBeVisible();
	await expect(sp.getEditor()).toHaveValue('');
	await expect(sp.getStatus()).toHaveText('Saved');
	await expect(page.getByTestId('module-nav-links')).toHaveCount(0);
	await expect(page.locator('link[href*="finance.css"]')).toHaveCount(0);
	await expect(page.locator('script[src*="/static/modules/finance/"]')).toHaveCount(0);
	await expect(page.locator('script[src*="/static/modules/scratchpad/scratchpad.js"]')).toHaveCount(1);
});

test('scratchpad autosaves edits after pause and persists across reload', async ({ page }) => {
	const sp = new ScratchpadPage(page);
	await sp.goto();

	const note = 'Morning checklist:\n- Review budget\n- Ship modular hub';
	await sp.getEditor().fill(note);
	await expect(sp.getStatus()).toHaveAttribute('data-save-state', 'saved', { timeout: 5000 });
	await expect(sp.getStatus()).toHaveText('Saved');

	await page.reload();
	await expect(sp.getEditor()).toHaveValue(note);
});

test('scratchpad explicit save and clearing note persist immediately', async ({ page }) => {
	const sp = new ScratchpadPage(page);
	await sp.goto();

	await sp.getEditor().fill('Immediate save note');
	await sp.getSaveButton().click();
	await expect(sp.getStatus()).toHaveAttribute('data-save-state', 'saved');

	await page.reload();
	await expect(sp.getEditor()).toHaveValue('Immediate save note');

	await sp.getEditor().fill('');
	await sp.getSaveButton().click();
	await expect(sp.getStatus()).toHaveAttribute('data-save-state', 'saved');

	await page.reload();
	await expect(sp.getEditor()).toHaveValue('');
});

test('finance backup restore does not overwrite scratchpad note', async ({ page, request }) => {
	const sp = new ScratchpadPage(page);
	await sp.goto();

	await sp.getEditor().fill('Persistent scratchpad note');
	await sp.getSaveButton().click();
	await expect(sp.getStatus()).toHaveAttribute('data-save-state', 'saved');

	const backupResp = await request.get('/finance/settings/export/backup');
	expect(backupResp.ok()).toBeTruthy();
	const backupPayload = await backupResp.text();

	const restoreResp = await request.post('/finance/settings/import/backup', {
		multipart: {
			file: {
				name: 'cashcompass-backup.json',
				mimeType: 'application/json',
				buffer: Buffer.from(backupPayload),
			},
		},
	});
	expect(restoreResp.ok()).toBeTruthy();

	await sp.goto();
	await expect(sp.getEditor()).toHaveValue('Persistent scratchpad note');
});
