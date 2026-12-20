import { type Page } from '@playwright/test';

export class ScratchpadPage {
	constructor(private page: Page) {}

	async goto() {
		await this.page.goto('/scratchpad');
	}

	getEditor() {
		return this.page.getByTestId('scratchpad-editor');
	}

	getSaveButton() {
		return this.page.getByTestId('scratchpad-save');
	}

	getStatus() {
		return this.page.getByTestId('scratchpad-status');
	}
}
