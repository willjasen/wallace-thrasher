const { test, expect } = require('@playwright/test');

const trackPath = '/tracks/longmont-potion-castle-8/tough-shed/';

test('subtitle search finds the Tough Shed track and links to its matching line', async ({ page }) => {
  test.setTimeout(60_000);
  await page.goto('/subtitles/');
  await page.waitForFunction(() => window.dataLoaded === true);
  await page.locator('#subtitles-search-input').fill('Monroe at Tough Shed');

  const result = page.locator('#subtitles-search-results');
  const trackLink = result.locator('a.subtitle-search-result__track', { hasText: 'Tough Shed' });
  await expect(trackLink).toHaveAttribute('href', trackPath);
  await expect(result).toContainText('Monroe at Tough Shed');
});

test('track editing reports submission errors without losing the suggested change', async ({ page }) => {
  await page.addInitScript(() => {
    sessionStorage.setItem('wt-identity', JSON.stringify({
      login: 'e2e-reviewer',
      avatar_url: `${window.location.origin}/assets/img/loading.gif`,
      exp: Date.now() + 60_000
    }));
  });

  let submittedBody;
  await page.route('**/.netlify/functions/suggest-edit', async (route) => {
    submittedBody = route.request().postDataJSON();
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ ok: false, error: 'Test submission failed' })
    });
  });

  await page.goto(trackPath);
  await page.getByRole('button', { name: /Suggest edits/ }).click();

  const textInput = page.locator('.sub-text-input').first();
  await textInput.fill(`${await textInput.inputValue()} (e2e edit)`);
  await expect(page.locator('.suggest-edit-count')).toHaveText('1 change');

  const submit = page.getByRole('button', { name: 'Submit suggestions' });
  await expect(submit).toBeEnabled();
  await submit.click();

  await expect(page.locator('.suggest-edit-result')).toHaveText('Error: Test submission failed');
  expect(submittedBody).toMatchObject({
    edit_type: 'Track',
    album_slug: 'longmont-potion-castle-8',
    track_slug: 'tough-shed'
  });
  expect(submittedBody.edits).toHaveLength(1);
  await expect(textInput).toHaveValue(/e2e edit/);
  await expect(submit).toBeEnabled();
});

test('transcription monitor shows API errors to the user', async ({ page }) => {
  await page.route('**/api/transcriptions', (route) => route.fulfill({
    status: 503,
    contentType: 'application/json',
    body: JSON.stringify({ error: 'Unavailable in browser tests' })
  }));

  await page.goto('/transcriptions/');

  await expect(page.locator('#connection-label')).toHaveText('Monitor is unavailable');
  await expect(page.locator('#connection-detail')).toHaveText('Status request failed (503)');
});

test('wiki archive loads a track and explains when a search has no matches', async ({ page }) => {
  await page.goto('/wiki-data/');

  await expect(page.locator('#vault-status')).toContainText('Data ready');
  await expect(page.locator('#vault-track-panel')).toBeVisible();
  await expect(page.locator('#vault-track-title')).not.toBeEmpty();

  await page.locator('#vault-search').fill('lpc-e2e-no-such-dialogue-94831');
  await expect(page.locator('#vault-alignment-list')).toContainText('No lines match this view.');
});

test('transcription archive reports an empty search result', async ({ page }) => {
  await page.goto('/transcription-data/');

  await expect(page.locator('#merge-status')).toContainText('Archive ready');
  await expect(page.locator('#merge-detail')).toBeVisible();

  await page.locator('#merge-search').fill('lpc-e2e-no-such-dialogue-94831');
  await expect(page.locator('#merge-lines')).toContainText('No lines match this view.');
});

test('persistent playback controls survive soft navigation', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'showDirectoryPicker', {
      configurable: true,
      value: async () => ({})
    });
  });

  await page.goto('/about/');
  const audioFab = page.getByRole('button', { name: 'Listen to track' });
  await expect(audioFab).toBeVisible();

  await page.evaluate(() => {
    const audio = document.getElementById('audioPlayer');
    Object.defineProperty(audio, 'duration', { configurable: true, value: 120 });
    Object.defineProperty(audio, 'currentTime', { configurable: true, value: 42 });
    window.__audioPlayerBeforeNavigation = audio;
    audio.dispatchEvent(new Event('timeupdate'));
  });
  await expect(page.locator('#audioFabTime')).toHaveText('0:42');

  await page.locator('a[href="/albums/"]').first().dispatchEvent('click');
  await expect(page).toHaveURL(/\/albums\/$/);
  expect(await page.evaluate(() =>
    document.getElementById('audioPlayer') === window.__audioPlayerBeforeNavigation
  )).toBe(true);
  await expect(page.locator('#audioFabTime')).toHaveText('0:42');
});
