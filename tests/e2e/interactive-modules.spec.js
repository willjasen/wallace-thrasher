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

test('mobile navigation closes its dropdown when a submenu link is selected', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/about/');

  const navTrigger = page.locator('#nav-trigger');
  await expect(navTrigger).not.toBeChecked();
  await page.locator('label[for="nav-trigger"]').click();
  await expect(navTrigger).toBeChecked();

  await page.getByRole('button', { name: 'Search menu' }).click();
  await expect(page.locator('.nav-dropdown')).toHaveClass(/open/);
  await page.locator('.dropdown-menu .page-link', { hasText: 'Speakers' }).click();

  await expect(page).toHaveURL(/\/speakers\/$/);
  await expect(navTrigger).not.toBeChecked();
  await expect(page.locator('.nav-dropdown')).not.toHaveClass(/open/);
});

test('theme toggle persists the selected theme when initialized again', async ({ page }) => {
  await page.goto('/about/');
  await page.evaluate(() => localStorage.removeItem('theme'));

  const fixture = `<!doctype html>
    <html><body><button id="theme-toggle">Switch to Dark Mode</button>
    <script src="/assets/js/theme-toggle.js"></script></body></html>`;
  await page.setContent(fixture);

  const toggle = page.locator('#theme-toggle');
  await expect(toggle).toHaveText('Switch to Dark Mode');
  await toggle.click();
  await expect(page.locator('body')).toHaveClass(/dark/);
  await expect(toggle).toHaveText('Switch to Light Mode');
  expect(await page.evaluate(() => localStorage.getItem('theme'))).toBe('dark');

  await page.setContent(fixture);
  await expect(page.locator('body')).toHaveClass(/dark/);
  await expect(page.locator('#theme-toggle')).toHaveText('Switch to Light Mode');
});

test('table of contents navigates to headings and tracks the active section', async ({ page }) => {
  await page.goto('/about/');
  await page.setContent(`<!doctype html>
    <html><body>
      <main class="post-content">
        <h3>First section ✨</h3>
        <h3>Second section</h3>
        <h3>Third section</h3>
      </main>
      <script src="/assets/js/toc.js" data-toc-id="e2e-toc" data-toc-title="E2E contents"></script>
    </body></html>`);

  const toc = page.locator('#e2e-toc');
  await expect(toc).toBeVisible();
  await expect(toc).toContainText('E2E contents');
  await expect(toc.locator('a')).toHaveText([
    'First section',
    'Second section',
    'Third section'
  ]);
  expect(await page.locator('h3').first().getAttribute('id')).toBe('first-section');

  await page.evaluate(() => {
    const headings = [...document.querySelectorAll('h3')];
    Object.defineProperty(document.documentElement, 'scrollHeight', {
      configurable: true,
      value: 2000
    });
    headings.forEach((heading, index) => {
      heading.getBoundingClientRect = () => ({ top: index === 1 ? 40 : 400 });
      heading.scrollIntoView = () => { heading.dataset.scrolledIntoView = 'true'; };
    });
    window.dispatchEvent(new Event('scroll'));
  });
  const secondLink = toc.locator('a').nth(1);
  await expect(secondLink).toHaveClass(/active/);
  await secondLink.click();
  await expect(page.locator('h3').nth(1)).toHaveAttribute('data-scrolled-into-view', 'true');
});

test('browser calling connects with a mocked device and sends keypad digits', async ({ page }) => {
  await page.addInitScript(() => {
    window.Twilio = {
      Device: class {
        constructor() {
          window.__mockDevice = this;
          this.handlers = {};
        }

        on(event, handler) {
          this.handlers[event] = handler;
        }

        async connect() {
          window.__mockCall = {
            handlers: {},
            digits: [],
            on(event, handler) {
              this.handlers[event] = handler;
            },
            mute(value) {
              this.muted = value;
            },
            sendDigits(value) {
              this.digits.push(value);
            },
            disconnect() {
              this.handlers.disconnect();
            }
          };
          return window.__mockCall;
        }

        destroy() {}
      }
    };
  });
  await page.route('**/assets/vendor/twilio-voice.min.js', route => route.fulfill({
    contentType: 'application/javascript',
    body: ''
  }));
  await page.route('https://stretchie.net/api/web-call-token**', route => route.fulfill({
    contentType: 'application/json',
    body: JSON.stringify({ token: 'browser-test-token' })
  }));

  await page.goto('/about/');
  await page.getByRole('button', { name: 'call', exact: true }).click();
  await expect(page.locator('#web-call-panel')).toBeVisible();
  await page.getByRole('button', { name: /call stretchie/ }).click();

  const keypad = page.locator('.web-call__keypad');
  await expect(keypad).toBeVisible();
  await expect(page.locator('.web-call__start')).toHaveText('hang up');
  expect(await page.evaluate(() => window.__mockCall.muted)).toBe(true);

  await keypad.locator('[data-digit="5"]').click();
  expect(await page.evaluate(() => window.__mockCall.digits)).toEqual(['5']);
  await page.locator('.web-call__start').click();
  await expect(keypad).toBeHidden();
  await expect(page.locator('.web-call__start')).toHaveText('📞 call stretchie 📞');
});

test('browser calling explains token-service failures and allows retry', async ({ page }) => {
  await page.addInitScript(() => {
    window.Twilio = { Device: class { on() {} } };
  });
  await page.route('**/assets/vendor/twilio-voice.min.js', route => route.fulfill({
    contentType: 'application/javascript',
    body: ''
  }));
  await page.route('https://stretchie.net/api/web-call-token**', route => route.fulfill({
    status: 503,
    contentType: 'application/json',
    body: JSON.stringify({ message: 'Calling is temporarily unavailable.' })
  }));

  await page.goto('/about/');
  await page.getByRole('button', { name: 'call', exact: true }).click();
  await page.getByRole('button', { name: /call stretchie/ }).click();

  await expect(page.locator('.web-call__status')).toHaveText('Calling is temporarily unavailable.');
  await expect(page.locator('.web-call__start')).toBeEnabled();
  await expect(page.locator('.web-call__keypad')).toBeHidden();
});

test('speaker Wikipedia preview displays a mocked article summary', async ({ page }) => {
  await page.route('https://en.wikipedia.org/api/rest_v1/page/summary/**', route => route.fulfill({
    contentType: 'application/json',
    body: JSON.stringify({
      title: 'Alex Trebek',
      thumbnail: { source: 'data:image/gif;base64,R0lGODlhAQABAAD/ACwAAAAAAQABAAACADs=' }
    })
  }));

  await page.goto('/tracks/longmont-potion-castle-12/alaska-shakes/');
  const speakerLink = page.getByRole('link', { name: 'Alex Trebek on Wikipedia' }).first();
  await speakerLink.hover();

  const preview = page.locator('#speaker-wikipedia-preview');
  await expect(preview).toBeVisible();
  await expect(preview).toContainText('Alex Trebek · Wikipedia');
  await expect(speakerLink).toHaveAttribute('aria-describedby', 'speaker-wikipedia-preview');
});

test('speaker Wikipedia preview stays hidden when the summary request fails', async ({ page }) => {
  await page.route('https://en.wikipedia.org/api/rest_v1/page/summary/**', route => route.fulfill({
    status: 503,
    contentType: 'application/json',
    body: JSON.stringify({ error: 'Unavailable in browser tests' })
  }));

  await page.goto('/tracks/longmont-potion-castle-12/alaska-shakes/');
  const speakerLink = page.getByRole('link', { name: 'Alex Trebek on Wikipedia' }).first();
  await speakerLink.hover();

  await expect(page.locator('#speaker-wikipedia-preview')).toBeHidden();
  await expect(speakerLink).not.toHaveAttribute('aria-describedby', 'speaker-wikipedia-preview');
});
