import assert from 'node:assert/strict';
import test from 'node:test';

import { MmioBus } from '../src/mmio.mjs';

test('MMIO registration snapshots own handlers without invoking accessors or proxies', () => {
  const bus = new MmioBus();
  const normalHandlers = { read32: () => 0, write32() {} };
  let calls = 0;
  const accessor = { ...normalHandlers, get read32() { calls++; return () => 0; } };
  const proxy = new Proxy(normalHandlers, { ownKeys() { calls++; return []; } });

  assert.throws(() => bus.map(0, 4, accessor), /data properties/);
  assert.throws(() => bus.map(0, 4, proxy), /plain data record/);
  assert.throws(() => bus.map(0, 4, Object.create(normalHandlers)), /plain data record/);
  assert.equal(calls, 0);

  bus.map(0, 4, normalHandlers);
  normalHandlers.read32 = () => 9;
  assert.equal(bus.read32(0), 0);
});

test('MMIO callbacks receive only the offset and word, and bus words canonicalize zero', () => {
  const bus = new MmioBus();
  let word = 7;
  bus.map(-0, 4, {
    read32(offset) {
      assert.equal(this, undefined);
      assert.equal(offset, 0);
      return word;
    },
    write32(offset, value) {
      assert.equal(this, undefined);
      assert.equal(offset, 0);
      assert.equal(value, 0);
      word = value;
    },
  });
  bus.write32(-0, -0);
  assert.equal(bus.read32(-0), 0);
});

test('same-bus reentrancy is rejected and a throwing transfer releases the guard', () => {
  const bus = new MmioBus();
  const handlers = { read32: () => 5, write32() {} };
  bus.map(0, 4, {
    read32() { return bus.read32(4); },
    write32() { bus.map(8, 4, handlers); },
  });
  bus.map(4, 4, handlers);
  assert.throws(() => bus.read32(0), /active transfer/);
  assert.throws(() => bus.write32(0, 1), /active transfer/);
  assert.throws(() => bus.read32(8), /unmapped/);
  assert.equal(bus.read32(4), 5);
});

test('MMIO requires synchronous handlers and validates their return values', () => {
  const bus = new MmioBus();
  let calls = 0;
  const read32 = () => 0;
  const asyncWriter = async () => { calls++; };
  for (const write32 of [asyncWriter, asyncWriter.bind(undefined), function* () {}]) {
    assert.throws(() => bus.map(0, 4, { read32, write32 }), /synchronous/);
  }
  assert.equal(calls, 0);

  bus.map(0, 4, { read32: () => Promise.resolve(0), write32: () => Promise.resolve() });
  assert.throws(() => bus.read32(0), /read value must be an unsigned 32-bit integer/);
  assert.throws(() => bus.write32(0, 0), /must return undefined synchronously/);
});
