import { snapshotDataRecord } from './host-data-record.mjs';
import { parseVirtualDevice } from './virtual-device-parser.mjs';

const instances = new WeakMap();

function deviceInstance(device) {
  const instance = instances.get(device);
  if (!instance) throw new TypeError('expected an instance of a compiled virtual device');
  return instance;
}

function checkPortName(name) {
  if (typeof name !== 'string') throw new TypeError('port name must be a string');
}

function writableInputType(instance, name) {
  checkPortName(name);
  const type = instance.inputTypes.get(name);
  if (type === undefined) throw new RangeError('unknown data input: ' + name);
  if (instance.connections.has(name)) throw new Error('input is driven by a connection: ' + name);
  return type;
}

function checkInputValue(instance, name, value) {
  const type = writableInputType(instance, name);
  if (type === 'bool') {
    if (typeof value !== 'boolean') throw new TypeError('expected boolean input: ' + name);
  } else {
    if (typeof value !== 'bigint') throw new TypeError('expected BigInt input: ' + name);
    if (value < 0n || value >= (1n << BigInt(type))) {
      throw new RangeError('input exceeds its declared width: ' + name);
    }
  }
}

function checkPulseInput(instance, name) {
  if (writableInputType(instance, name) !== 'bool') {
    throw new TypeError('pulse requires a boolean data input: ' + name);
  }
}

function readValue(instance, binding, state, outputs, includePulses = true) {
  if (binding.kind === 'state') return state.get(binding.name);
  const source = instance.connections.get(binding.name);
  if (source) return outputs.get(source);
  if (includePulses && instance.pulses.has(binding.name)) return true;
  return instance.inputs.get(binding.name);
}

/** Lower a checked device definition to a host class with per-instance state. */
export function compileVirtualDevice(source) {
  const definition = parseVirtualDevice(source);

  return class VirtualDevice {
    static get deviceName() { return definition.name; }

    constructor() {
      const instance = {
        inputs: new Map([...definition.inputs].map(([name, type]) => [
          name, type === 'bool' ? false : 0n,
        ])),
        state: new Map(definition.initialState),
        pulses: new Set(),
        connections: new Map(),
        outputs: new Map(),
        inputTypes: definition.inputs,
        run: definition.run,
      };
      for (const [name, output] of definition.outputs) {
        instance.outputs.set(name, { ...output, instance });
      }
      instances.set(this, instance);
    }

    setInput(name, value) {
      const instance = deviceInstance(this);
      checkInputValue(instance, name, value);
      instance.inputs.set(name, value);
    }

    pulseInput(name, levels) {
      const instance = deviceInstance(this);
      checkPulseInput(instance, name);
      if (levels !== undefined) {
        const snapshot = snapshotDataRecord(levels, 'pulse input levels');
        for (const [input, value] of snapshot) checkInputValue(instance, input, value);
        for (const [input, value] of snapshot) instance.inputs.set(input, value);
      }
      instance.pulses.add(name);
    }

    cancelPulse(name) {
      const instance = deviceInstance(this);
      checkPulseInput(instance, name);
      return instance.pulses.delete(name);
    }

    readOutput(name) {
      const instance = deviceInstance(this);
      checkPortName(name);
      const output = instance.outputs.get(name);
      if (!output) throw new RangeError('unknown output: ' + name);
      if (instance.sampleOutput) return instance.sampleOutput(output);
      return output.evaluate(binding => readValue(instance, binding, instance.state));
    }
  };
}

function orderOutputs(outputs) {
  const indegree = new Map();
  const dependents = new Map(outputs.map(output => [output, []]));
  for (const output of outputs) {
    let incoming = 0;
    for (const name of output.dependencies) {
      const source = output.instance.connections.get(name);
      if (source) {
        dependents.get(source).push(output);
        incoming++;
      }
    }
    indegree.set(output, incoming);
  }
  const order = outputs.filter(output => indegree.get(output) === 0);
  for (const output of order) {
    for (const dependent of dependents.get(output)) {
      const remaining = indegree.get(dependent) - 1;
      indegree.set(dependent, remaining);
      if (remaining === 0) order.push(dependent);
    }
  }
  if (order.length !== outputs.length) throw new Error('combinational cycle in device connections');
  return order;
}

export class VirtualClock {
  #instances = new Set();
  #order = [];
  #cycle = 0n;

  get cycle() { return this.#cycle; }

  attach(device) {
    const instance = deviceInstance(device);
    if (instance.sampleOutput) throw new Error('device already belongs to a clock');
    instance.sampleOutput = output => this.#sampleOutputs().get(output);
    this.#instances.add(instance);
    for (const output of instance.outputs.values()) this.#order.push(output);
  }

  connect(sourceDevice, outputName, sinkDevice, inputName) {
    checkPortName(outputName);
    checkPortName(inputName);
    const source = deviceInstance(sourceDevice);
    const sink = deviceInstance(sinkDevice);
    if (!this.#instances.has(source) || !this.#instances.has(sink)) {
      throw new Error('both devices must belong to this clock');
    }
    const output = source.outputs.get(outputName);
    if (!output || sink.inputTypes.get(inputName) !== output.type) {
      throw new TypeError('connection requires an output and matching data input');
    }
    if (sink.connections.has(inputName)) throw new Error('input already has a connection');
    if (sink.pulses.has(inputName)) throw new Error('input has a pending pulse');
    sink.connections.set(inputName, output);
    try {
      this.#order = orderOutputs(this.#order);
    } catch (error) {
      sink.connections.delete(inputName);
      throw error;
    }
  }

  #sampleOutputs(nextStates) {
    const sampled = new Map();
    for (const output of this.#order) {
      const instance = output.instance;
      const state = nextStates?.get(instance) ?? instance.state;
      const read = binding => readValue(instance, binding, state, sampled, !nextStates);
      sampled.set(output, output.evaluate(read));
    }
    return sampled;
  }

  step() {
    const sampled = this.#sampleOutputs();
    const nextStates = new Map();
    for (const instance of this.#instances) {
      const nextState = new Map(instance.state);
      const read = binding => readValue(instance, binding, instance.state, sampled);
      instance.run(read, nextState);
      nextStates.set(instance, nextState);
    }

    // Settle the outputs against pending state before publishing the edge.
    // A checked arithmetic error leaves all devices and the cycle unchanged.
    this.#sampleOutputs(nextStates);
    for (const [instance, state] of nextStates) {
      instance.state = state;
      instance.pulses.clear();
    }
    this.#cycle++;
  }
}
