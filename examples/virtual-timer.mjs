import { readFileSync } from 'node:fs';

import { MmioBus } from '../src/mmio.mjs';
import { compileVirtualDevice, VirtualClock } from '../src/virtual-device.mjs';

export const TIMER_BASE = 0x1000;
export const TIMER_REGISTER = Object.freeze({
  LOAD: 0x00,
  CONTROL: 0x04,
  STATUS: 0x08,
  COUNT: 0x0c,
});
export const TIMER_COMMAND = Object.freeze({ ARM: 1, ACKNOWLEDGE: 2 });

const Timer = compileVirtualDevice(readFileSync(new URL('./virtual-timer.atto', import.meta.url), 'utf8'));

export function createVirtualTimer() {
  const device = new Timer();
  const clock = new VirtualClock();
  const bus = new MmioBus();
  clock.attach(device);

  let load = 0;
  bus.map(TIMER_BASE, 16, {
    read32(offset) {
      switch (offset) {
        case TIMER_REGISTER.LOAD: return load;
        case TIMER_REGISTER.STATUS: return Number(device.readOutput('irq'));
        case TIMER_REGISTER.COUNT: return Number(device.readOutput('count'));
        default: throw new RangeError('timer register is write-only');
      }
    },
    write32(offset, value) {
      switch (offset) {
        case TIMER_REGISTER.LOAD:
          load = value;
          return;
        case TIMER_REGISTER.CONTROL:
          switch (value) {
            case TIMER_COMMAND.ARM:
              device.setInput('reload', BigInt(load));
              device.pulseInput('arm');
              return;
            case TIMER_COMMAND.ACKNOWLEDGE:
              device.pulseInput('acknowledge');
              return;
            default: throw new RangeError('invalid timer command');
          }
        default: throw new RangeError('timer register is read-only');
      }
    },
  });
  return { bus, clock, device };
}
