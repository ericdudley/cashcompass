import { test, expect } from './fixtures';
import { TasksPage } from './pages/tasks.page';

test('tasks loads isolated with default list, collapsible scratchpad, and legacy /scratchpad redirect', async ({
	page,
}) => {
	const tp = new TasksPage(page);
	await tp.goto();

	await expect(page.locator('h1')).toContainText('Tasks');
	await expect(page.getByTestId('active-list-title')).toHaveText('My Tasks');
	await expect(tp.getScratchpadDrawer()).toBeHidden();
	await expect(page.getByTestId('module-nav-links')).toHaveCount(0);
	await expect(page.locator('link[href*="finance.css"]')).toHaveCount(0);
	await expect(page.locator('link[href*="/static/modules/tasks/tasks.css"]')).toHaveCount(1);
	await expect(page.locator('script[src*="/static/modules/tasks/tasks.js"]')).toHaveCount(1);

	await page.goto('/scratchpad');
	await expect(page).toHaveURL('/tasks?scratchpad=open');
	await expect(tp.getScratchpadDrawer()).toBeVisible();
});

test('create lists, rename, quick-add tasks, inline edit, move between lists, sort, and complete', async ({
	page,
}) => {
	const tp = new TasksPage(page);
	await tp.goto();

	// Create Groceries list
	await tp.createList('Groceries');
	await expect(page.getByTestId('active-list-title')).toHaveText('Groceries');

	// Add tasks with dates
	await tp.quickAdd('Buy milk', { dueDate: '2026-12-25', notes: 'Whole milk' });
	await expect(tp.getTaskRowByTitle('Buy milk')).toBeVisible();
	await expect(tp.getTaskRowByTitle('Buy milk')).toContainText('Whole milk');

	await tp.quickAdd('Apples', { dueDate: '2026-12-22' });
	await expect(tp.getTaskRowByTitle('Apples')).toBeVisible();

	// Sort by Title: Apples before Buy milk
	await page.getByTestId('list-sort-select').selectOption('title');
	const titles = page.getByTestId('tasks-incomplete-list').getByTestId('task-title');
	await expect(titles).toHaveText(['Apples', 'Buy milk']);

	// Inline edit "Buy milk" and move it to My Tasks
	await tp.getTaskRowByTitle('Buy milk').getByTestId('task-body').click();
	await expect(page.getByTestId('task-edit-form')).toBeVisible();
	await page.getByTestId('task-edit-title').fill('Buy oat milk');
	await page.getByTestId('task-edit-list').selectOption({ label: 'My Tasks' });
	await page.getByTestId('task-edit-save').click();

	await expect(tp.getTaskRowByTitle('Buy oat milk')).toHaveCount(0);

	// All Tasks shows both tasks with list badges
	await tp.selectAllTasks();
	await expect(page.getByTestId('active-list-title')).toHaveText('All Tasks');
	await expect(tp.getTaskRowByTitle('Apples').getByTestId('task-list-badge')).toHaveText('Groceries');
	await expect(tp.getTaskRowByTitle('Buy oat milk').getByTestId('task-list-badge')).toHaveText('My Tasks');

	// Complete Apples in Groceries list and delete all completed
	await tp.selectListByName('Groceries');
	await tp.getTaskRowByTitle('Apples').getByTestId('task-toggle').click();
	await expect(page.getByTestId('completed-section')).toBeVisible();
	await expect(page.getByTestId('completed-count-label')).toHaveText('Completed (1)');

	await page.getByTestId('delete-all-completed').click();
	await expect(page.getByTestId('completed-section')).toHaveCount(0);
});

test('completing a recurring task records completion and spawns next occurrence', async ({ page }) => {
	const tp = new TasksPage(page);
	await tp.goto();

	await tp.quickAdd('Water plants', {
		dueDate: '2026-12-20',
		recurrenceFreq: 'weekly',
		recurrenceInterval: '2',
	});

	const row = tp.getTaskRowByTitle('Water plants');
	await expect(row).toBeVisible();
	await expect(row.getByTestId('task-recurrence-badge')).toContainText('Every 2 weeks');

	await row.getByTestId('task-toggle').click();

	// Completed section has 1 completed instance AND incomplete list has the newly spawned occurrence
	await expect(page.getByTestId('completed-count-label')).toHaveText('Completed (1)');
	const nextRow = page.getByTestId('tasks-incomplete-list').getByTestId('task-row').filter({ hasText: 'Water plants' });
	await expect(nextRow).toHaveCount(1);
	await expect(nextRow.getByTestId('task-due-badge')).toContainText('Jan 03, 2027');
});

test('scratchpad drawer autosaves, persists across reload, and survives finance backup restore', async ({
	page,
	request,
}) => {
	const tp = new TasksPage(page);
	await tp.goto();
	await tp.openScratchpad();

	const note = 'Morning checklist:\n- Buy groceries\n- Water plants';
	await tp.getScratchpadEditor().fill(note);
	await expect(tp.getScratchpadStatus()).toHaveAttribute('data-save-state', 'saved', { timeout: 5000 });

	await page.reload();
	await expect(tp.getScratchpadDrawer()).toBeVisible();
	await expect(tp.getScratchpadEditor()).toHaveValue(note);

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

	await tp.goto('?scratchpad=open');
	await expect(tp.getScratchpadEditor()).toHaveValue(note);
});

test('multi-tab scratchpad version conflict offers load-latest and force-overwrite', async ({
	page,
	request,
}) => {
	const tp = new TasksPage(page);
	await tp.goto('?scratchpad=open');

	// Simulate another tab saving version 2 on the server while this tab is still on version 1
	const serverUpdate = await request.put('/tasks/scratchpad', {
		form: { content: 'Saved from Tab B', expected_version: '1' },
	});
	expect(serverUpdate.status()).toBe(200);

	// Now Tab A edits and clicks Save -> hits 409 Conflict
	await tp.getScratchpadEditor().fill('Local unsaved edit in Tab A');
	await tp.getScratchpadSaveButton().click();

	await expect(tp.getScratchpadConflict()).toBeVisible();
	await expect(page.getByTestId('scratchpad-server-preview')).toContainText('Saved from Tab B');

	// Resolve by overwriting with mine
	await page.getByTestId('scratchpad-force-save').click();
	await expect(tp.getScratchpadConflict()).toBeHidden();
	await expect(tp.getScratchpadStatus()).toHaveAttribute('data-save-state', 'saved');

	await page.reload();
	await expect(tp.getScratchpadEditor()).toHaveValue('Local unsaved edit in Tab A');
});

test('multi-tab inline task edit conflict shows server version and allows force save', async ({
	page,
	request,
}) => {
	const tp = new TasksPage(page);
	await tp.goto();

	await tp.quickAdd('Book dentist');
	const row = tp.getTaskRowByTitle('Book dentist');
	const taskId = await row.getAttribute('data-task-id');
	expect(taskId).toBeTruthy();

	// Open inline editor in Tab A (holds expected_version = 1)
	await row.getByTestId('task-body').click();
	await expect(page.getByTestId('task-edit-form')).toBeVisible();

	// Simulate Tab B updating the same task to version 2
	const resp = await request.put(`/tasks/items/${taskId}`, {
		headers: { Accept: 'application/json' },
		form: { title: 'Book dentist (Tab B)', expected_version: '1' },
	});
	expect(resp.status()).toBe(200);

	// Tab A tries to save stale edit -> gets 409 conflict UI inline
	await page.getByTestId('task-edit-title').fill('Book dentist (Tab A)');
	await page.getByTestId('task-edit-save').click();

	await expect(page.getByTestId('task-edit-conflict')).toBeVisible();
	await expect(page.getByTestId('task-edit-conflict')).toContainText('Book dentist (Tab B)');

	// Force save Tab A's edit
	await page.getByTestId('task-conflict-force').click();
	await expect(tp.getTaskRowByTitle('Book dentist (Tab A)')).toBeVisible();
});
