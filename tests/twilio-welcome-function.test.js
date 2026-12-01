'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { handler } = require('../twilio/welcome-function');

class MockGather {
  constructor(owner, attributes) {
    this.owner = owner;
    this.attributes = attributes;
  }

  say(attributes, text) {
    this.owner.steps.push({ type: 'Say', attributes, text });
  }
}

class MockVoiceResponse {
  constructor() {
    this.steps = [];
  }

  say(attributes, text) {
    this.steps.push({ type: 'Say', attributes, text });
  }

  play(attributes, url) {
    this.steps.push({ type: 'Play', attributes, url });
  }

  gather(attributes) {
    this.steps.push({ type: 'Gather', attributes, children: [] });
    return new MockGather(this, attributes);
  }

  pause(attributes) {
    this.steps.push({ type: 'Pause', attributes });
  }

  hangup() {
    this.steps.push({ type: 'Hangup' });
  }

  reject(attributes) {
    this.steps.push({ type: 'Reject', attributes });
  }
}

function setupSync({ previous = null, mapFetchError = null } = {}) {
  const updates = [];
  const creates = [];
  let activeItemData = previous && previous.data ? previous.data : null;
  const map = {
    fetch: async () => {
      if (mapFetchError) throw mapFetchError;
      return {};
    },
    syncMapItems: (key) => ({
      fetch: async () => {
        if (activeItemData) return { key, data: activeItemData };
        const error = new Error('missing');
        error.status = 404;
        throw error;
      },
      update: async ({ data }) => {
        updates.push({ key, data });
        activeItemData = data;
        return { key, data };
      },
    }),
  };
  map.syncMapItems.create = async ({ key, data }) => {
    creates.push({ key, data });
    activeItemData = data;
    return { key, data };
  };

  const context = {
    getTwilioClient: () => ({
      sync: {
        v1: {
          services: () => {
            const syncMaps = () => map;
            syncMaps.create = async () => {
              throw Object.assign(new Error('not needed'), { status: 409 });
            };
            return { syncMaps };
          },
        },
      },
    }),
  };

  return {
    context,
    updates,
    creates,
    setData: (data) => { activeItemData = data; },
  };
}

function invoke(context, event = {}) {
  const originalTwilio = global.Twilio;
  const originalConsoleError = console.error;
  global.Twilio = {
    twiml: { VoiceResponse: MockVoiceResponse },
  };
  console.error = () => {};
  return new Promise((resolve, reject) => {
    handler(context, {
      From: '+18185550123',
      CallSid: 'CA123',
      ...event,
    }, (error, response) => {
      global.Twilio = originalTwilio;
      console.error = originalConsoleError;
      if (error) reject(error);
      else resolve(response);
    });
  });
}

function sayText(response) {
  return response.steps
    .filter(step => step.type === 'Say')
    .map(step => step.text)
    .join('\n');
}

test('new call records caller state and starts the ambient introduction menu', async () => {
  const sync = setupSync();
  const response = await invoke(sync.context);
  const text = sayText(response);

  assert.match(text, /Thank you for calling stretchy/);
  assert.match(text, /Bangkok Sod Center automated shipment support line/);
  assert.match(text, /Press 1 for shipment status/);
  assert.ok(response.steps.some(step => step.type === 'Play'));
  assert.equal(response.steps.at(-1).type, 'Hangup');
  assert.equal(sync.creates.length, 1);
  assert.ok(sync.creates[0].data.lastCallAt);
  assert.deepEqual(sync.creates[0].data.recentCalls, [sync.creates[0].data.lastCallAt]);
  assert.equal(sync.creates[0].data.activeCallSid, 'CA123');
});

test('second call within ten seconds rejects as busy', async () => {
  const now = Date.now();
  const sync = setupSync({
    previous: { data: { lastCallAt: now - 2000, recentCalls: [now - 2000], activeCallSid: 'CAold' } },
  });
  const response = await invoke(sync.context);

  assert.deepEqual(response.steps, [{ type: 'Reject', attributes: { reason: 'busy' } }]);
  assert.equal(sync.updates.length, 1);
  assert.ok(sync.updates[0].data.lastCallAt >= now - 100);
});

test('third call within one minute plays frequent-call ban and records block', async () => {
  const now = Date.now();
  const sync = setupSync({
    previous: {
      data: {
        lastCallAt: now - 11000,
        recentCalls: [now - 50000, now - 20000],
        activeCallSid: 'CAold',
        activeCallStartedAt: now - 60000,
      },
    },
  });
  const response = await invoke(sync.context);
  const text = sayText(response);

  assert.match(text, /calling too, too much/i);
  assert.equal(response.steps.at(-1).type, 'Hangup');
  assert.equal(sync.updates.length, 1);
  assert.ok(sync.updates[0].data.blockedUntil > now);
  assert.equal(sync.updates[0].data.banNoticePlayed, true);
});

test('active ban plays one notice then rejects subsequent calls', async () => {
  const now = Date.now();
  const first = setupSync({
    previous: { data: { blockedUntil: now + 600000, banNoticePlayed: false } },
  });
  const firstResponse = await invoke(first.context);
  assert.match(sayText(firstResponse), /calling too, too much/i);
  assert.equal(first.updates.length, 1);
  assert.equal(first.updates[0].data.banNoticePlayed, true);

  const second = setupSync({
    previous: { data: { blockedUntil: now + 600000, banNoticePlayed: true } },
  });
  const secondResponse = await invoke(second.context);
  assert.deepEqual(secondResponse.steps, [{ type: 'Reject', attributes: { reason: 'busy' } }]);
  assert.equal(second.updates.length, 0);
});

test('menu selections generate the correct answer and replay prompt', async () => {
  const sync = setupSync();
  const response = await invoke(sync.context, { menu: '1', round: '1', Digits: '2' });
  const text = sayText(response);

  assert.match(text, /one thousand nine hundred and forty-nine dollars even/);
  assert.match(text, /digital signature/);
  assert.match(response.steps.find(step => step.type === 'Gather').attributes.action,
    /replay=1&round=2&attempt=1/);
  assert.ok(response.steps.some(step => step.type === 'Play'));
  assert.equal(response.steps.at(-1).type, 'Hangup');
});

test('all five menu selections return their dedicated answer', async () => {
  const answers = {
    '1': 'currently listed as four trucks of sod',
    '2': 'one thousand nine hundred and forty-nine dollars even',
    '3': 'digital signature for a large, colorful bundle of sod',
    '4': 'approximately forty two hundred pounds',
    '5': 'Artie Yamamoto is the only supervisor',
  };

  for (const [digit, answer] of Object.entries(answers)) {
    const sync = setupSync();
    const response = await invoke(sync.context, { menu: '1', round: '1', Digits: digit });
    assert.match(sayText(response), new RegExp(answer, 'i'), `menu selection ${digit}`);
  }
});

test('unavailable menu selections are reported without a call answer', async () => {
  const sync = setupSync();
  const response = await invoke(sync.context, { menu: '1', round: '1', Digits: '8' });

  assert.match(sayText(response), /That selection is not available/);
  assert.equal(response.steps.find(step => step.type === 'Gather').attributes.action,
    '/welcome?replay=1&round=2&attempt=1');
});

test('round five menu responses end with a farewell', async () => {
  const sync = setupSync();
  const response = await invoke(sync.context, { menu: '1', round: '5', Digits: '1' });

  assert.match(sayText(response), /currently listed as four trucks of sod/);
  assert.match(sayText(response), /Thank you for your interest and support/);
  assert.equal(response.steps.filter(step => step.type === 'Gather').length, 0);
  assert.equal(response.steps.at(-1).type, 'Hangup');
});

test('replay protocol nine returns to the menu', async () => {
  const sync = setupSync();
  const response = await invoke(sync.context, {
    replay: '1',
    round: '3',
    attempt: '2',
    Digits: '9',
  });

  const gather = response.steps.find(step => step.type === 'Gather');
  assert.equal(gather.attributes.action, '/welcome?menu=1&round=3');
  assert.match(sayText(response), /Goodbye/);
  assert.equal(response.steps.at(-1).type, 'Hangup');
});

test('replay attempts advance up to the third retry and then end', async () => {
  const sync = setupSync();
  const first = await invoke(sync.context, {
    replay: '1',
    round: '2',
    attempt: '1',
    Digits: '1',
  });
  assert.match(sayText(first), /protocol is not available/);
  assert.equal(first.steps.find(step => step.type === 'Gather').attributes.action,
    '/welcome?replay=1&round=2&attempt=2');

  const third = await invoke(sync.context, {
    replay: '1',
    round: '2',
    attempt: '3',
    Digits: '1',
  });
  assert.match(sayText(third), /Protocol nine must be enforced/);
  assert.equal(third.steps.filter(step => step.type === 'Gather').length, 0);
  assert.match(sayText(third), /Goodbye/);
});

test('menu call longer than five minutes gets banned and terminated', async () => {
  const now = Date.now();
  const sync = setupSync({
    previous: {
      data: {
        activeCallSid: 'CA123',
        activeCallStartedAt: now - 301000,
      },
    },
  });
  const response = await invoke(sync.context, { menu: '1', round: '1', Digits: '1' });
  const text = sayText(response);

  assert.match(text, /extremely busy here/i);
  assert.match(text, /call back later/i);
  assert.equal(response.steps.at(-1).type, 'Hangup');
  assert.equal(sync.updates.length, 1);
  assert.ok(sync.updates[0].data.blockedUntil > now);
  assert.equal(sync.updates[0].data.banNoticePlayed, true);
});
