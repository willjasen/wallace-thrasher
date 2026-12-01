const { test, expect } = require('@playwright/test');
const AxeBuilder = require('@axe-core/playwright').default;

function expectNoAccessibilityViolations(results) {
  expect(results.violations.map(violation => ({
    id: violation.id,
    impact: violation.impact,
    help: violation.help,
    helpUrl: violation.helpUrl,
    nodes: violation.nodes.map(node => ({
      target: node.target,
      html: node.html,
      failureSummary: node.failureSummary
    }))
  }))).toEqual([]);
}

async function scan(page, context) {
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
    .analyze();

  try {
    expectNoAccessibilityViolations(results);
  } catch (error) {
    throw new Error(`${context}\n${error.message}`);
  }
}

for (const path of ['/about/', '/albums/', '/subtitles/', '/tracks/longmont-potion-castle-8/tough-shed/']) {
  test(`representative page passes axe checks: ${path}`, async ({ page }) => {
    await page.goto(path);
    await scan(page, `Accessibility violations at ${path}`);
  });
}

test('search menu and subtitle search are usable with the keyboard', async ({ page }) => {
  await page.goto('/about/');

  const searchMenu = page.getByRole('button', { name: 'Search menu' });
  await searchMenu.focus();
  await page.keyboard.press('Enter');
  await expect(searchMenu).toHaveAttribute('aria-expanded', 'true');

  const firstSearchLink = page.locator('.dropdown-menu .page-link').first();
  await firstSearchLink.focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/aliases\/$/);

  await page.goto('/subtitles/');
  await page.waitForFunction(() => window.dataLoaded === true);
  const searchInput = page.locator('#subtitles-search-input');
  await searchInput.focus();
  await page.keyboard.type('Monroe');
  await expect(searchInput).toHaveValue('Monroe');

  const trackLink = page.locator('#subtitles-search-results a.subtitle-search-result__track').first();
  await expect(trackLink).toBeVisible();
  await trackLink.focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/tracks\/.+\/.+\/$/);

  await page.goto('/subtitles/');
  await page.waitForFunction(() => window.dataLoaded === true);
  await page.locator('#subtitles-search-input').fill('Monroe');
  await scan(page, 'Accessibility violations in the subtitles search results state');
});

test('mobile navigation is keyboard operable', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/about/');

  const navTrigger = page.locator('#nav-trigger');
  const navLabel = page.locator('label[for="nav-trigger"]');
  await navLabel.focus();
  await page.keyboard.press('Enter');
  await expect(navTrigger).toBeChecked();

  const searchMenu = page.getByRole('button', { name: 'Search menu' });
  await searchMenu.focus();
  await page.keyboard.press('Enter');
  await expect(searchMenu).toHaveAttribute('aria-expanded', 'true');

  const speakersLink = page.getByRole('link', { name: 'Speakers' });
  await speakersLink.focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/speakers\/$/);
  await expect(navTrigger).not.toBeChecked();
});
