import { test, expect } from './fixtures';

test('hub home loads with module cards and no finance nav bleed', async ({ page }) => {
	await page.goto('/');
	await expect(page.locator('nav')).toBeVisible();
	await expect(page.locator('nav a[href="/"]').first()).toContainText('Cash Compass');
	await expect(page.getByTestId('hub-module-card-finance')).toBeVisible();
	await expect(page.getByTestId('hub-module-card-scratchpad')).toBeVisible();
	await expect(page.getByTestId('module-nav-links')).toHaveCount(0);
	await expect(page.locator('nav a[href="/finance/accounts"]')).toHaveCount(0);
});

test('nav links to finance subpages from finance dashboard', async ({ page }) => {
	await page.goto('/finance/dashboard');
	const hamburger = page.locator('[onclick*="mobile-nav"]');
	if (await hamburger.isVisible()) {
		await hamburger.click();
		await expect(page.locator('#mobile-nav a[href="/finance/accounts"]')).toBeVisible();
		await expect(page.locator('#mobile-nav a[href="/finance/categories"]')).toBeVisible();
		await expect(page.locator('#mobile-nav a[href="/finance/flow"]')).toBeVisible();
		await expect(page.locator('#mobile-nav a[href="/finance/budget"]')).toBeVisible();
		await expect(page.locator('#mobile-nav a[href="/finance/income"]')).toBeVisible();
	} else {
		await expect(page.locator('nav a[href="/finance/accounts"]').first()).toBeVisible();
		await expect(page.locator('nav a[href="/finance/categories"]').first()).toBeVisible();
		await expect(page.locator('nav a[href="/finance/flow"]').first()).toBeVisible();
		await expect(page.locator('nav a[href="/finance/budget"]').first()).toBeVisible();
		await expect(page.locator('nav a[href="/finance/income"]').first()).toBeVisible();
	}
});

test('accounts link is active on accounts page', async ({ page }) => {
	await page.goto('/finance/accounts');
	const accountsLink = page.locator('nav a[href="/finance/accounts"]').first();
	await expect(accountsLink).toHaveClass(/text-primary/);
	await expect(accountsLink).toHaveClass(/font-semibold/);
	const categoriesLink = page.locator('nav a[href="/finance/categories"]').first();
	await expect(categoriesLink).not.toHaveClass(/font-semibold/);
});

test('categories link is active on categories page', async ({ page }) => {
	await page.goto('/finance/categories');
	const categoriesLink = page.locator('nav a[href="/finance/categories"]').first();
	await expect(categoriesLink).toHaveClass(/text-primary/);
	await expect(categoriesLink).toHaveClass(/font-semibold/);
	const accountsLink = page.locator('nav a[href="/finance/accounts"]').first();
	await expect(accountsLink).not.toHaveClass(/font-semibold/);
});

test('nav brand link navigates back to hub home', async ({ page }) => {
	await page.goto('/finance/accounts');
	await page.locator('nav a[href="/"]').first().click();
	await expect(page).toHaveURL('/');
	await expect(page.getByTestId('hub-module-grid')).toBeVisible();
});

test('breadcrumb module switcher jumps between finance, scratchpad, and hub home cleanly', async ({ page }) => {
	await page.goto('/');
	await page.getByTestId('hub-module-card-finance').click();
	await expect(page).toHaveURL('/finance/dashboard');
	await expect(page.getByTestId('module-switcher-trigger')).toContainText('Finance');

	await page.getByTestId('module-switcher-trigger').click();
	await expect(page.getByTestId('module-switcher-menu')).toBeVisible();
	await page.locator('[data-module-link="scratchpad"]').click();

	await expect(page).toHaveURL('/scratchpad');
	await expect(page.getByTestId('module-switcher-trigger')).toContainText('Scratchpad');
	await expect(page.getByTestId('module-nav-links')).toHaveCount(0);
	await expect(page.locator('nav a[href="/finance/accounts"]')).toHaveCount(0);

	await page.getByTestId('module-switcher-trigger').click();
	await page.getByTestId('module-switcher-home').click();
	await expect(page).toHaveURL('/');
});

test('nav accounts link navigates to accounts within finance', async ({ page }) => {
	await page.goto('/finance/dashboard');
	const hamburger = page.locator('[onclick*="mobile-nav"]');
	if (await hamburger.isVisible()) {
		await hamburger.click();
		await page.locator('#mobile-nav a[href="/finance/accounts"]').click();
	} else {
		await page.locator('nav a[href="/finance/accounts"]').first().click();
	}
	await expect(page).toHaveURL('/finance/accounts');
});

test('legacy finance bookmarks redirect cleanly with query strings preserved', async ({ page }) => {
	await page.goto('/transactions?account_type=net_worth');
	await expect(page).toHaveURL('/finance/transactions?account_type=net_worth');

	await page.goto('/accounts');
	await expect(page).toHaveURL('/finance/accounts');
});

test('global settings is reachable from navbar without a header theme dropdown', async ({ page }) => {
	await page.goto('/finance/dashboard');
	await expect(page.locator('nav [data-theme-picker]')).toHaveCount(0);

	const desktopSettings = page.getByTestId('hub-settings-link');
	if (await desktopSettings.isVisible()) {
		await desktopSettings.click();
	} else {
		await page.locator('[onclick*="mobile-nav"]').click();
		await page.getByTestId('mobile-hub-settings-link').click();
	}

	await expect(page).toHaveURL('/settings');
	await expect(page.getByTestId('hub-settings-theme-section')).toBeVisible();
	await expect(page.getByTestId('module-nav-links')).toHaveCount(0);
});
