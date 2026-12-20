import { type Page } from '@playwright/test';

export class TasksPage {
	constructor(private page: Page) {}

	async goto(query = '') {
		await this.page.goto(query ? `/tasks${query}` : '/tasks');
	}

	async openScratchpad() {
		const drawer = this.page.getByTestId('scratchpad-drawer');
		if (!(await drawer.isVisible())) {
			await this.page.getByTestId('scratchpad-toggle').click();
		}
	}

	getScratchpadDrawer() {
		return this.page.getByTestId('scratchpad-drawer');
	}

	getScratchpadEditor() {
		return this.page.getByTestId('scratchpad-editor');
	}

	getScratchpadSaveButton() {
		return this.page.getByTestId('scratchpad-save');
	}

	getScratchpadStatus() {
		return this.page.getByTestId('scratchpad-status');
	}

	getScratchpadConflict() {
		return this.page.getByTestId('scratchpad-conflict');
	}

	async createList(name: string) {
		await this.page.getByTestId('new-list-name').fill(name);
		await this.page.getByTestId('create-list-submit').click();
	}

	async selectListByName(name: string) {
		await this.page.locator(`[data-list-name="${name}"]`).click();
	}

	async selectAllTasks() {
		await this.page.getByTestId('nav-view-all').click();
	}

	async quickAdd(
		title: string,
		opts: { dueDate?: string; recurrenceFreq?: string; recurrenceInterval?: string; notes?: string } = {},
	) {
		await this.page.getByTestId('quick-add-title').fill(title);
		if (opts.dueDate || opts.recurrenceFreq || opts.notes) {
			const toggle = this.page.getByTestId('quick-add-details-toggle');
			const dueInput = this.page.getByTestId('quick-add-due-date');
			if (!(await dueInput.isVisible())) {
				await toggle.click();
			}
			if (opts.dueDate) {
				await dueInput.fill(opts.dueDate);
			}
			if (opts.recurrenceFreq) {
				await this.page.getByTestId('quick-add-recurrence-freq').selectOption(opts.recurrenceFreq);
			}
			if (opts.recurrenceInterval) {
				await this.page.getByTestId('quick-add-recurrence-interval').fill(opts.recurrenceInterval);
			}
			if (opts.notes) {
				await this.page.getByTestId('quick-add-notes').fill(opts.notes);
			}
		}
		await this.page.getByTestId('quick-add-submit').click();
	}

	getTaskRowByTitle(title: string) {
		return this.page.getByTestId('task-row').filter({ hasText: title });
	}
}
