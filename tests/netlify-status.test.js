'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const {
  createNetlifyStatusController,
} = require('../jekyll/assets/js/netlify-status');

function createHarness(initialVisibility = 'visible') {
  const document = { visibilityState: initialVisibility };
  const timers = [];
  let clearedIntervals = [];
  let fetchCount = 0;
  const badge = { hidden: true };
  const badgeImage = {
    dataset: { src: 'https://api.netlify.com/deploy-status' },
    removeAttribute() {},
  };
  const window = {
    setInterval(callback, interval) {
      timers.push({ callback, interval });
      return timers.length;
    },
    clearInterval(timer) {
      clearedIntervals.push(timer);
    },
    clearTimeout() {},
    setTimeout() {},
  };
  const fetch = async () => {
    fetchCount++;
    return {
      ok: true,
      json: async () => [{ id: 'deploy-1', state: 'ready' }],
    };
  };
  const controller = createNetlifyStatusController({
    document,
    window,
    fetch,
    badge,
    badgeImage,
  });

  return {
    document,
    timers,
    controller,
    badge,
    fetchCount: () => fetchCount,
    clearedIntervals,
  };
}

test('visible pages poll Netlify every 15 seconds', () => {
  const harness = createHarness();

  harness.controller.startPolling();

  assert.equal(harness.timers.length, 1);
  assert.equal(harness.timers[0].interval, 15000);
});

test('hidden pages stop polling and do not update', async () => {
  const harness = createHarness();
  harness.controller.startPolling();
  harness.document.visibilityState = 'hidden';

  harness.controller.handleVisibilityChange();
  await harness.controller.update();

  assert.equal(harness.fetchCount(), 0);
  assert.equal(harness.clearedIntervals.length, 1);
  assert.equal(harness.timers.length, 1);
});

test('becoming visible refreshes immediately and restarts polling', async () => {
  const harness = createHarness('hidden');
  harness.document.visibilityState = 'visible';

  harness.controller.handleVisibilityChange();
  await Promise.resolve();
  await Promise.resolve();

  assert.equal(harness.fetchCount(), 1);
  assert.equal(harness.timers.length, 1);
  assert.equal(harness.timers[0].interval, 15000);
});

test('interval callback does not request status while hidden', async () => {
  const harness = createHarness();
  harness.controller.startPolling();
  harness.document.visibilityState = 'hidden';

  await harness.timers[0].callback();

  assert.equal(harness.fetchCount(), 0);
});
