import test from 'node:test';
import assert from 'node:assert/strict';
import {selectedFiles} from './selection.js';
const items = [{id: 0, date: null, bytes: 1}, {id: 1, date: 200, bytes: 2}, {id: 2, date: 100, bytes: 3}, {id: 3, date: 200, bytes: 4}];
test('date ordering is stable and unknown dates always come last', () => {
  assert.deepEqual(selectedFiles({items}, '0', 'newest').map(x => x.id), [1, 3, 2, 0]);
  assert.deepEqual(selectedFiles({items}, '0', 'oldest').map(x => x.id), [2, 1, 3, 0]);
  assert.deepEqual(items.map(x => x.id), [0, 1, 2, 3]);
});
test('catalog mode preserves the phone order', () => {
  assert.deepEqual(selectedFiles({items}, '10', 'catalog'), items);
});
test('batch limit applies after sorting and all includes every file', () => {
  const catalog = {items: Array.from({length: 60}, (_, id) => ({id, date: id}))};
  assert.deepEqual(selectedFiles(catalog, '10', 'newest').map(x => x.id), Array.from({length: 10}, (_, i) => 59-i));
  assert.equal(selectedFiles(catalog, '50', 'oldest').length, 50);
  assert.equal(selectedFiles(catalog, '0', 'newest').length, 60);
});
test('missing catalogs and empty libraries do not produce a selection', () => {
  assert.deepEqual(selectedFiles(null, '10', 'newest'), []);
  assert.deepEqual(selectedFiles({items: []}, '0', 'oldest'), []);
});
