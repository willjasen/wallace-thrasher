/* Browser bindings for the Rust LPC file resolver. */
(function (root, factory) {
  var api = factory(root);
  if (typeof module === 'object' && module.exports) module.exports = api;
  root.LpcFileResolver = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function (root) {
  'use strict';

  var script = root.document && root.document.currentScript;
  var scriptUrl = script ? new URL(script.src) : null;
  var wasmUrl = scriptUrl ? new URL('../wasm/lpc-file-resolver.wasm', scriptUrl) : null;
  if (wasmUrl) wasmUrl.search = scriptUrl.search;
  var wasm = null;
  var loading = null;

  async function initialize(bytes) {
    var instance = await WebAssembly.instantiate(bytes);
    var exports = instance.instance.exports;
    if (!exports.memory || !exports.allocate || !exports.deallocate || !exports.resolve) {
      throw new Error('Invalid LPC file resolver WebAssembly module');
    }
    wasm = exports;
  }

  function ready() {
    if (wasm) return Promise.resolve();
    if (!loading) {
      loading = (async function () {
        if (!wasmUrl) throw new Error('LPC file resolver WebAssembly URL is unavailable');
        var response = await root.fetch(wasmUrl.href);
        if (!response.ok) throw new Error('Unable to load LPC file resolver WebAssembly (' + response.status + ')');
        await initialize(await response.arrayBuffer());
      })().catch(function (error) {
        loading = null;
        throw error;
      });
    }
    return loading;
  }

  // Use the browser's locale and Unicode behavior, just as the original resolver did.
  function normalize(value) {
    return String(value == null ? '' : value)
      .normalize('NFKD')
      .replace(/[\u0300-\u036f]/g, '')
      .replace(/[\u2018\u2019\u201B]/g, "'")
      .replace(/[\u2010-\u2015]/g, '-')
      .trim()
      .toLocaleLowerCase()
      .replace(/\s+/g, ' ');
  }

  function loose(value) {
    return normalize(value).replace(/[^a-z0-9]/g, '');
  }

  function resolve(fileMap, albumDirectory, filename) {
    if (!fileMap || !albumDirectory || !filename) return null;

    var expected = 'LPC USB/' + albumDirectory + '/' + filename;
    if (fileMap[expected]) return fileMap[expected];
    if (!wasm) throw new Error('LPC file resolver WebAssembly is not initialized');

    var entries = Object.entries(fileMap).filter(function (entry) {
      return entry[0].includes('/');
    });
    var fields = [normalize(albumDirectory), normalize(filename), loose(albumDirectory), loose(filename)];
    entries.forEach(function (entry) {
      var parts = entry[0].split('/');
      var album = parts[parts.length - 2];
      var file = parts[parts.length - 1];
      fields.push(normalize(album), normalize(file), loose(album), loose(file));
    });

    // UTF-16 code units preserve JavaScript string equality, including lone surrogates.
    var size = 4;
    fields.forEach(function (field) { size += 4 + field.length * 2; });
    size += entries.length * 4;
    var ptr = wasm.allocate(size);
    try {
      var view = new DataView(wasm.memory.buffer, ptr, size);
      var offset = 0;
      view.setUint32(offset, entries.length, true);
      offset += 4;
      fields.forEach(function (field, fieldIndex) {
        view.setUint32(offset, field.length, true);
        offset += 4;
        for (var i = 0; i < field.length; i++) {
          view.setUint16(offset, field.charCodeAt(i), true);
          offset += 2;
        }
        if (fieldIndex >= 4 && (fieldIndex - 4) % 4 === 3) {
          view.setUint32(offset, entries[(fieldIndex - 4) / 4 | 0][1] ? 1 : 0, true);
          offset += 4;
        }
      });
      var index = wasm.resolve(ptr, size);
      if (index === -1) return null;
      if (index < 0 || index >= entries.length) throw new Error('LPC file resolver returned an invalid result');
      return entries[index][1];
    } finally {
      wasm.deallocate(ptr, size);
    }
  }

  return { resolve: resolve, normalize: normalize, ready: ready, initialize: initialize };
});
