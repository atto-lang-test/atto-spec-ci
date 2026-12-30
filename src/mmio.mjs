import { isAsyncFunction, isGeneratorFunction, isProxy } from 'node:util/types';

import { snapshotDataRecord } from './host-data-record.mjs';

const WORD_BYTES = 4;
const ADDRESS_SPACE = 2 ** 32;

// Bound async and generator functions keep their specialized prototype.
const deferredFunctionPrototypes = new Set([
  Object.getPrototypeOf(async function () {}),
  Object.getPrototypeOf(function* () {}),
  Object.getPrototypeOf(async function* () {}),
]);

function isSynchronousHandler(handler) {
  return typeof handler === 'function' && !isProxy(handler) &&
    !isAsyncFunction(handler) && !isGeneratorFunction(handler) &&
    !deferredFunctionPrototypes.has(Object.getPrototypeOf(handler));
}

function checkWord(value, label) {
  if (!Number.isInteger(value) || value < 0 || value >= ADDRESS_SPACE) {
    throw new RangeError(label + ' must be an unsigned 32-bit integer');
  }
  return value >>> 0;
}

function checkAddress(address) {
  const word = checkWord(address, 'address');
  if (word % WORD_BYTES !== 0) throw new RangeError('address must be word-aligned');
  return word;
}

export class MmioBus {
  #regions = [];
  #transferring = false;

  #checkIdle() {
    if (this.#transferring) throw new Error('MMIO bus already has an active transfer');
  }

  map(address, byteLength, handlers) {
    this.#checkIdle();
    const base = checkAddress(address);
    if (!Number.isInteger(byteLength) || byteLength <= 0 || byteLength % WORD_BYTES !== 0 ||
        byteLength > ADDRESS_SPACE - base) {
      throw new RangeError('invalid MMIO region length');
    }
    const end = base + byteLength;
    if (this.#regions.some(region => base < region.end && region.base < end)) {
      throw new RangeError('overlapping MMIO regions');
    }
    const handlersSnapshot = snapshotDataRecord(handlers, 'MMIO handlers');
    const read32 = handlersSnapshot.get('read32');
    const write32 = handlersSnapshot.get('write32');
    if (!isSynchronousHandler(read32) || !isSynchronousHandler(write32)) {
      throw new TypeError('MMIO region requires synchronous read32 and write32 handlers');
    }
    this.#regions.push({ base, end, read32, write32 });
  }

  #transfer(address, writeValue) {
    this.#checkIdle();
    const region = this.#regions.find(region => address >= region.base && address < region.end);
    if (!region) throw new RangeError('unmapped MMIO address');
    const { base, read32, write32 } = region;
    const offset = address - base;
    this.#transferring = true;
    try {
      if (writeValue === undefined) return checkWord(read32(offset), 'read value');
      if (write32(offset, writeValue) !== undefined) {
        throw new TypeError('MMIO write32 handler must return undefined synchronously');
      }
    } finally {
      this.#transferring = false;
    }
  }

  read32(address) {
    return this.#transfer(checkAddress(address));
  }

  write32(address, value) {
    this.#transfer(checkAddress(address), checkWord(value, 'write value'));
  }
}
