import assert from 'node:assert/strict';
import test from 'node:test';

import { compileSource, HardwareSourceError } from '../src/compiler.mjs';
import { compileVirtualDevice, VirtualClock } from '../src/virtual-device.mjs';

const pairSource = `define device Pair as
  input Clock clk
  input bool swap
  state {
    let u8 a: 255
    let u8 b: 2
  }
  output u8 first = a
  output u8 second = b
  on rising(clk) {
    if swap {
      next a = b
      next b = a
    } else {
      next a = wrapping_add(a, 1)
    }
  }
end`;

test('each compiled class instance owns its state and every next write reads old state', () => {
  const Pair = compileVirtualDevice(pairSource);
  const first = new Pair();
  const second = new Pair();
  assert.equal(Pair.deviceName, 'Pair');
  assert.ok(first instanceof Pair);
  const clock = new VirtualClock();
  clock.attach(first);
  clock.attach(second);
  first.pulseInput('swap');

  clock.step();
  assert.deepEqual([first.readOutput('first'), first.readOutput('second')], [2n, 255n]);
  assert.deepEqual([second.readOutput('first'), second.readOutput('second')], [0n, 2n]);
  clock.step();
  assert.deepEqual([first.readOutput('first'), first.readOutput('second')], [3n, 255n]);
  assert.equal(clock.cycle, 2n);
});

test('attached registers see the previous outputs regardless of registration order', () => {
  const Register = compileVirtualDevice(`define device Register as
    input Clock clk
    input bool seed
    input u8 initial
    input u8 data
    state { let u8 q: 0 }
    output u8 out = q
    on rising(clk) {
      if seed { next q = initial } else { next q = data }
    }
  end`);
  for (const reverse of [false, true]) {
    const a = new Register();
    const b = new Register();
    const clock = new VirtualClock();
    for (const device of reverse ? [b, a] : [a, b]) clock.attach(device);
    clock.connect(a, 'out', b, 'data');
    clock.connect(b, 'out', a, 'data');
    assert.throws(() => a.setInput('data', 7n), /driven by a connection/);
    a.setInput('initial', 23n);
    b.setInput('initial', 41n);
    a.pulseInput('seed');
    b.pulseInput('seed');
    clock.step();
    assert.deepEqual([a.readOutput('out'), b.readOutput('out')], [23n, 41n]);
    clock.step();
    assert.deepEqual([a.readOutput('out'), b.readOutput('out')], [41n, 23n]);
  }
});

test('combinational connections settle in dependency order and reject feedback atomically', () => {
  const Wire = compileVirtualDevice(`define device Wire as
    input Clock clk
    input u8 data
    input bool enabled
    state {}
    output u8 out = data
    on rising(clk) {}
  end`);
  const a = new Wire();
  const b = new Wire();
  const c = new Wire();
  const clock = new VirtualClock();
  for (const device of [c, b, a]) clock.attach(device);
  clock.connect(b, 'out', c, 'data');
  clock.connect(a, 'out', b, 'data');
  a.setInput('data', 87n);
  assert.equal(c.readOutput('out'), 87n);
  assert.throws(() => clock.connect(c, 'out', a, 'data'), /combinational cycle/);
  assert.throws(() => clock.connect(c, 'out', a, 'enabled'), /matching data input/);
  a.setInput('data', 29n);
  assert.equal(c.readOutput('out'), 29n);
  assert.throws(() => new VirtualClock().attach(a), /already belongs/);
  assert.throws(() => clock.attach(Object.create(Wire.prototype)), /compiled virtual device/);
});

test('a failing output settles no state, edge, or pending pulse and the edge can be retried', () => {
  const Checked = compileVirtualDevice(`define device Checked as
    input Clock clk
    input bool trigger
    input u8 increment
    state { let u8 n: 254 }
    output u8 out = n + increment
    on rising(clk) {
      if trigger { next n = n + 1 }
    }
  end`);
  const Pair = compileVirtualDevice(pairSource);
  const pair = new Pair();
  const checked = new Checked();
  const clock = new VirtualClock();
  clock.attach(pair);
  clock.attach(checked);
  checked.setInput('increment', 1n);
  checked.pulseInput('trigger');

  assert.throws(() => clock.step(), { code: 'DEVICE_OVERFLOW' });
  assert.equal(pair.readOutput('first'), 255n);
  assert.equal(checked.readOutput('out'), 255n);
  assert.equal(clock.cycle, 0n);
  checked.setInput('increment', 0n);
  clock.step();
  assert.equal(pair.readOutput('first'), 0n);
  assert.equal(checked.readOutput('out'), 255n);
  clock.step();
  assert.equal(checked.readOutput('out'), 255n);
  assert.equal(clock.cycle, 2n);
});

test('the device compiler rejects illegal state, timing, types, and effects', () => {
  for (const [from, to, code] of [
    ['input Clock clk', 'input u8 clk', 'DEVICE_CLOCK'],
    ['input Clock clk', 'input Clock other\n    input Clock clk', 'DEVICE_CLOCK'],
    ['rising(clk)', 'rising(swap)', 'DEVICE_CLOCK'],
    ['let u8 a: 255', 'let u8 a: 256', 'DEVICE_RANGE'],
    ['let u8 a: 255', 'let u8 a: true', 'DEVICE_TYPE'],
    ['let u8 b: 2', 'let u8 a: 2', 'DEVICE_DUPLICATE'],
    ['if swap', 'if a', 'DEVICE_TYPE'],
    ['if swap', 'if 1 eq 2', 'DEVICE_TYPE'],
    ['next a = b', 'next swap = true', 'DEVICE_WRITE'],
    ['next a = b', 'next a = 0; next a = b', 'DEVICE_MULTIPLE_WRITE'],
    ['next a = b', 'next a = 255 + 1', 'DEVICE_OVERFLOW'],
    ['next a = b', 'await wait()', 'HDL_TASK_UNSUPPORTED'],
    ['output u8 second = b', 'output u8 second = first', 'DEVICE_READ'],
  ]) {
    assert.throws(() => compileVirtualDevice(pairSource.replace(from, to)), { code }, to);
  }
  assert.throws(() => compileSource(pairSource), { code: 'HDL_DEVICE_TARGET' });
});

test('device literals preserve all 64 bits and nested comments stay inert', () => {
  const Wide = compileVirtualDevice(`define /* outer /* nested */ // still outer */ device Wide as
    input Clock clk
    state { let u64 word: 18_446_744_073_709_551_615 }
    output u64 out = word
    on rising(clk) { next word = wrapping_add(word, 1) }
  end`);
  const device = new Wide();
  const clock = new VirtualClock();
  clock.attach(device);
  assert.equal(device.readOutput('out'), 0xffffffffffffffffn);
  clock.step();
  assert.equal(device.readOutput('out'), 0n);
});

test('a pulse and its data levels are admitted together', () => {
  const Command = compileVirtualDevice(`define device Command as
    input Clock clk
    input bool valid
    input u8 data
    input u8 tag
    state {}
    output bool pending = valid
    output u8 payload = data
    on rising(clk) {}
  end`);
  const device = new Command();
  let getterCalls = 0;
  const accessor = { get data() { getterCalls++; return 17n; } };
  assert.throws(() => device.pulseInput('valid', accessor), /data properties/);
  assert.equal(getterCalls, 0);
  assert.throws(() => device.pulseInput('valid', { data: 17n, tag: 256n }), /declared width/);
  assert.equal(device.readOutput('payload'), 0n);
  assert.equal(device.readOutput('pending'), false);

  const levels = { data: 17n, tag: 255n };
  device.pulseInput('valid', levels);
  levels.data = 21n;
  assert.throws(() => device.pulseInput('valid', { data: 37n, tag: false }), /BigInt/);
  assert.equal(device.readOutput('payload'), 17n);
  assert.equal(device.readOutput('pending'), true);
});

test('port admission rejects non-string names without coercion', () => {
  let coercions = 0;
  const name = { toString() { coercions++; return 'swap'; } };
  const Pair = compileVirtualDevice(pairSource);
  const device = new Pair();
  const clock = new VirtualClock();
  clock.attach(device);
  assert.throws(() => device.setInput(name, true), /port name must be a string/);
  assert.throws(() => device.pulseInput(name), /port name must be a string/);
  assert.throws(() => device.cancelPulse(name), /port name must be a string/);
  assert.throws(() => device.readOutput(name), /port name must be a string/);
  assert.throws(() => clock.connect(device, name, device, 'swap'), /port name must be a string/);
  assert.equal(coercions, 0);
});

test('a faulting pulse can be cancelled before retrying the uncommitted edge', () => {
  const Checked = compileVirtualDevice(`define device Checked as
    input Clock clk
    input bool trigger
    state { let u8 n: 255 }
    output u8 count = n
    output bool pending = trigger
    on rising(clk) { if trigger { next n = n + 1 } }
  end`);
  const device = new Checked();
  const clock = new VirtualClock();
  clock.attach(device);
  device.pulseInput('trigger');
  assert.throws(() => clock.step(), { code: 'DEVICE_OVERFLOW' });
  assert.equal(clock.cycle, 0n);
  assert.equal(device.readOutput('pending'), true);
  assert.equal(device.cancelPulse('trigger'), true);
  assert.equal(device.cancelPulse('trigger'), false);
  clock.step();
  assert.equal(clock.cycle, 1n);
  assert.equal(device.readOutput('count'), 255n);
  assert.equal(device.readOutput('pending'), false);
});

test('every truncated device declaration fails with a source diagnostic', () => {
  for (let length = 0; length < pairSource.length; length++) {
    const prefix = pairSource.slice(0, length);
    assert.throws(() => compileVirtualDevice(prefix), error =>
      error instanceof HardwareSourceError && error.offset >= 0 && error.offset <= prefix.length);
  }
  assert.throws(() => compileVirtualDevice(' '.repeat(128 * 1024 + 1)), { code: 'HDL_SOURCE_LIMIT' });
});
