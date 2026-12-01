const { test, expect } = require('@playwright/test');

const pullsUrl = 'https://api.github.com/repos/willjasen/wallace-thrasher/pulls';

const suggestion = (overrides = {}) => ({
  title: '[Suggestion] Improve search results',
  state: 'open',
  merged_at: null,
  html_url: 'https://github.com/willjasen/wallace-thrasher/pull/301',
  created_at: '2026-11-30T12:00:00Z',
  number: 301,
  user: {
    login: 'alice',
    avatar_url: 'https://avatars.githubusercontent.com/u/1'
  },
  ...overrides
});

test('suggestion history displays statistics, contributors, and recent suggestions', async ({ page }) => {
  let requestUrl;
  await page.route(`${pullsUrl}**`, async (route) => {
    requestUrl = route.request().url();
    await route.fulfill({
      contentType: 'application/json',
      body: JSON.stringify([
        suggestion(),
        suggestion({
          title: '[Suggestion] Add a useful filter',
          state: 'closed',
          merged_at: '2026-11-29T12:00:00Z',
          html_url: 'https://github.com/willjasen/wallace-thrasher/pull/300',
          number: 300
        }),
        suggestion({
          title: '[Suggestion] Document keyboard shortcuts',
          state: 'open',
          html_url: 'https://github.com/willjasen/wallace-thrasher/pull/299',
          number: 299,
          user: {
            login: 'bob',
            avatar_url: 'https://avatars.githubusercontent.com/u/2'
          }
        }),
        suggestion({ title: 'Unrelated pull request', number: 298 })
      ])
    });
  });

  await page.goto('/suggestions/');

  await expect(page.locator('#suggestion-total')).toHaveText('3');
  await expect(page.locator('#suggestion-contributors')).toHaveText('2');
  await expect(page.locator('#suggestion-merged')).toHaveText('1');
  await expect(page.locator('#suggestion-open')).toHaveText('2');
  await expect(page.locator('#suggestion-updated')).toContainText('Updated ');
  await expect(page.locator('#contributor-list .contributor')).toHaveCount(2);
  await expect(page.locator('#contributor-list .contributor-person').first()).toContainText('@alice');
  await expect(page.locator('#contributor-list .contributor-count').first()).toHaveText('2 changes');
  await expect(page.locator('#suggestion-list .suggestion')).toHaveCount(3);
  await expect(page.locator('#suggestion-list')).toContainText('Improve search results');
  await expect(page.locator('#suggestion-list .suggestion-status').nth(1)).toHaveText('merged');
  expect(requestUrl).toContain(`${pullsUrl}?state=all&per_page=100&sort=updated&direction=desc`);
});

test('suggestion history explains when there are no suggestions', async ({ page }) => {
  await page.route(`${pullsUrl}**`, route => route.fulfill({
    contentType: 'application/json',
    body: JSON.stringify([])
  }));

  await page.goto('/suggestions/');

  await expect(page.locator('#suggestion-total')).toHaveText('0');
  await expect(page.locator('#suggestion-contributors')).toHaveText('0');
  await expect(page.locator('#suggestion-merged')).toHaveText('0');
  await expect(page.locator('#suggestion-open')).toHaveText('0');
  await expect(page.locator('#contributor-list')).toContainText('No suggestions have been submitted yet.');
  await expect(page.locator('#suggestion-list')).toContainText('No suggestions have been submitted yet.');
});

test('suggestion history links to GitHub when the API request fails', async ({ page }) => {
  await page.route(`${pullsUrl}**`, route => route.fulfill({
    status: 503,
    contentType: 'application/json',
    body: JSON.stringify({ message: 'Unavailable in browser tests' })
  }));

  await page.goto('/suggestions/');

  await expect(page.locator('#contributor-list .suggestions-error'))
    .toContainText('Suggestion history is temporarily unavailable.');
  await expect(page.locator('#contributor-list .suggestions-error a'))
    .toHaveAttribute('href', 'https://github.com/willjasen/wallace-thrasher/pulls?q=is%3Apr+%5BSuggestion%5D');
  await expect(page.locator('#suggestion-list')).toBeEmpty();
});

test('suggestion history renders untrusted GitHub values as text', async ({ page }) => {
  const title = '<img src=x onerror="window.__suggestionXss = true">';
  const login = 'alice<img src=x onerror="window.__suggestionXss = true">';

  await page.route(`${pullsUrl}**`, route => route.fulfill({
    contentType: 'application/json',
    body: JSON.stringify([
      suggestion({
        title: `[Suggestion] ${title}`,
        user: {
          login,
          avatar_url: 'https://avatars.githubusercontent.com/u/1'
        }
      })
    ])
  }));

  await page.goto('/suggestions/');

  await expect(page.locator('.suggestion-title')).toHaveText(title);
  await expect(page.locator('.suggestion-author')).toContainText(`@${login}`);
  await expect(page.locator('.contributor-person')).toContainText(`@${login}`);
  await expect(page.locator('#suggestion-list img')).toHaveCount(1);
  await expect(page.locator('#suggestion-list [onerror], #contributor-list [onerror]')).toHaveCount(0);
  expect(await page.evaluate(() => window.__suggestionXss)).toBeUndefined();
});
