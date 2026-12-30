import { createVirtualTimer, TIMER_BASE, TIMER_COMMAND, TIMER_REGISTER } from './virtual-timer.mjs';

const { bus, clock } = createVirtualTimer();
const { LOAD, CONTROL, STATUS, COUNT } = TIMER_REGISTER;

function report(event) {
  const count = bus.read32(TIMER_BASE + COUNT);
  const irq = bus.read32(TIMER_BASE + STATUS);
  console.log(`cycle ${clock.cycle}  ${event.padEnd(12)}  count=${count}  irq=${irq}`);
}

bus.write32(TIMER_BASE + LOAD, 3);
bus.write32(TIMER_BASE + CONTROL, TIMER_COMMAND.ARM);
report('before edge');
clock.step();
report('armed');
for (let edge = 0; edge < 3; edge++) {
  clock.step();
  report('countdown');
}
bus.write32(TIMER_BASE + CONTROL, TIMER_COMMAND.ACKNOWLEDGE);
clock.step();
report('acknowledged');
