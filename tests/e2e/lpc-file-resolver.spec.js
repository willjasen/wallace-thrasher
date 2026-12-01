const { test, expect } = require('@playwright/test');

async function mockUsb(page, restore = false) {
  await page.addInitScript(restoreHandle => {
    const track = {
      kind: 'file',
      getFile: async () => new File(['audio'], 'TOUGH SHED.MP3', { type: 'audio/mpeg' })
    };
    const album = {
      kind: 'directory',
      async *entries() { yield ['TOUGH SHED.MP3', track]; }
    };
    const handle = {
      queryPermission: async () => 'granted',
      async *entries() { yield ['2011 – LONGMONT POTION CASTLE 8', album]; }
    };
    window.showDirectoryPicker = async () => handle;
    const db = {
      transaction() {
        const tx = {
          objectStore() {
            return {
              get() {
                const request = {};
                setTimeout(() => { request.result = restoreHandle ? handle : null; request.onsuccess(); }, 0);
                return request;
              },
              put() { setTimeout(() => tx.oncomplete(), 0); }
            };
          }
        };
        return tx;
      }
    };
    Object.defineProperty(window, 'indexedDB', {
      value: {
        open() {
          const request = {};
          setTimeout(() => { request.result = db; request.onsuccess({ target: request }); }, 0);
          return request;
        }
      }
    });
  }, restore);
}

test('loads WASM before resolving a selected USB track on the production page', async ({ page }) => {
  await mockUsb(page);
  const errors = [];
  page.on('pageerror', error => errors.push(error.message));
  await page.goto('/tracks/longmont-potion-castle-8/tough-shed/');
  await page.locator('#audioFab').click();
  await page.locator('#selectLpcBtn').click();
  await expect(page.locator('#selectLpcBtn')).toBeDisabled();
  await expect.poll(() => page.evaluate(() => window.lpcPlayer.resolveTrackUrl(
    '2011 - Longmont Potion Castle 8', 'Tough Shed.mp3'
  ))).toMatch(/^blob:/);
  await expect.poll(() => page.locator('#audioPlayer').getAttribute('src')).toMatch(/^blob:/);
  expect(errors).toEqual([]);
});

test('restores a permitted USB collection after WASM initializes', async ({ page }) => {
  await mockUsb(page, true);
  await page.goto('/tracks/longmont-potion-castle-8/tough-shed/');
  await expect.poll(() => page.evaluate(() => window.lpcPlayer && window.lpcPlayer.isLoaded())).toBe(true);
  await expect.poll(() => page.locator('#audioPlayer').getAttribute('src')).toMatch(/^blob:/);
});

test('a failed WASM download does not mark the USB loaded and can be retried', async ({ page }) => {
  await mockUsb(page);
  let requests = 0;
  const errors = [];
  page.on('console', message => {
    if (message.type() === 'error') errors.push(message.text());
  });
  await page.route('**/assets/wasm/lpc-file-resolver.wasm?*', route => {
    requests++;
    return requests === 1 ? route.abort('failed') : route.continue();
  });
  await page.goto('/tracks/longmont-potion-castle-8/tough-shed/');
  await page.locator('#audioFab').click();
  await page.locator('#selectLpcBtn').click();
  await expect.poll(() => requests).toBe(1);
  await expect.poll(() => errors.some(error => /Failed to fetch|ERR_FAILED/.test(error))).toBe(true);
  await expect(page.locator('#selectLpcBtn')).toBeEnabled();
  expect(await page.evaluate(() => window.lpcPlayer.isLoaded())).toBe(false);
  await page.locator('#selectLpcBtn').click();
  await expect(page.locator('#selectLpcBtn')).toBeDisabled();
  await expect.poll(() => page.evaluate(() => window.lpcPlayer.isLoaded())).toBe(true);
  expect(requests).toBe(2);
});
