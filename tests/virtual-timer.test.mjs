import assert from 'node:assert/strict';
import test from 'node:test';

import { createVirtualTimer, TIMER_BASE, TIMER_COMMAND, TIMER_REGISTER } from '../examples/virtual-timer.mjs';
import { MmioBus } from '../src/mmio.mjs';

const LOAD = TIMER_BASE + TIMER_REGISTER.LOAD;
const CONTROL = TIMER_BASE + TIMER_REGISTER.CONTROL;
const STATUS = TIMER_BASE + TIMER_REGISTER.STATUS;
const COUNT = TIMER_BASE + TIMER_REGISTER.COUNT;
const { ARM, ACKNOWLEDGE } = TIMER_COMMAND;

test('MMIO arms the compiled timer, which latches IRQ until an acknowledgement edge', () => {
  const { bus, clock } = createVirtualTimer();
  const sample = () => [bus.read32(COUNT), bus.read32(STATUS)];

  bus.write32(LOAD, 3);
  bus.write32(CONTROL, ARM);
  assert.deepEqual(sample(), [0, 0]);
  for (const expected of [[3, 0], [2, 0], [1, 0], [0, 1], [0, 1]]) {
    clock.step();
    assert.deepEqual(sample(), expected);
  }
  bus.write32(CONTROL, ACKNOWLEDGE);
  assert.deepEqual(sample(), [0, 1]);
  clock.step();
  assert.deepEqual(sample(), [0, 0]);
  assert.equal(clock.cycle, 6n);
});

test('arm captures LOAD and expiry wins over acknowledgement on the same edge', () => {
  const { bus, clock, device } = createVirtualTimer();
  bus.write32(LOAD, 1);
  bus.write32(CONTROL, ARM);
  bus.write32(LOAD, 0xffffffff);
  clock.step();
  assert.equal(bus.read32(COUNT), 1);
  assert.equal(bus.read32(LOAD), 0xffffffff);

  bus.write32(CONTROL, ACKNOWLEDGE);
  clock.step();
  assert.equal(bus.read32(STATUS), 1);

  bus.write32(CONTROL, ARM);
  clock.step();
  assert.equal(bus.read32(COUNT), 0xffffffff);
  assert.equal(bus.read32(STATUS), 0);

  bus.write32(CONTROL, ARM);
  device.pulseInput('reset');
  clock.step();
  assert.equal(bus.read32(COUNT), 0);
  assert.equal(bus.read32(STATUS), 0);
  clock.step();
  assert.equal(bus.read32(COUNT), 0);
});

test('invalid MMIO transfers leave the timer and bus mappings unchanged', () => {
  const { bus, clock } = createVirtualTimer();
  assert.throws(() => bus.write32(LOAD + 1, 2), /aligned/);
  assert.throws(() => bus.write32(LOAD, 0x100000000), /32-bit integer/);
  assert.throws(() => bus.write32(LOAD, -1), /32-bit integer/);
  assert.throws(() => bus.write32(CONTROL, ARM | ACKNOWLEDGE), /invalid timer command/);
  assert.throws(() => bus.write32(STATUS, 1), /read-only/);
  assert.throws(() => bus.read32(CONTROL), /write-only/);
  assert.throws(() => bus.read32(COUNT + 4), /unmapped/);
  assert.throws(() => bus.map(LOAD, 4, { read32: () => 1, write32() {} }), /overlapping/);
  clock.step();
  assert.deepEqual([bus.read32(LOAD), bus.read32(COUNT), bus.read32(STATUS)], [0, 0, 0]);
});

test('an aligned access to the final word of the 32-bit bus is valid', () => {
  const bus = new MmioBus();
  const lastWord = 0xfffffffc;
  let value = 0;
  bus.map(lastWord, 4, { read32: () => value, write32: (_offset, word) => { value = word; } });
  bus.write32(lastWord, 17);
  assert.equal(bus.read32(lastWord), 17);
  assert.throws(() => bus.map(lastWord, 8, { read32: () => 0, write32() {} }), /region length/);
});
