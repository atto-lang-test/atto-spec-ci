const WORD_BYTES = 4;
const ADDRESS_SPACE = 2 ** 32;

function checkWord(value, label) {
  if (!Number.isInteger(value) || value < 0 || value >= ADDRESS_SPACE) {
    throw new RangeError(label + ' must be an unsigned 32-bit integer');
  }
}

function checkAddress(address) {
  checkWord(address, 'address');
  if (address % WORD_BYTES !== 0) throw new RangeError('address must be word-aligned');
}

export class MmioBus {
  #regions = [];

  map(base, byteLength, { read32, write32 }) {
    checkAddress(base);
    if (!Number.isInteger(byteLength) || byteLength <= 0 || byteLength % WORD_BYTES !== 0 ||
        byteLength > ADDRESS_SPACE - base) {
      throw new RangeError('invalid MMIO region length');
    }
    if (typeof read32 !== 'function' || typeof write32 !== 'function') {
      throw new TypeError('MMIO region requires read32 and write32 handlers');
    }
    const end = base + byteLength;
    if (this.#regions.some(region => base < region.end && region.base < end)) {
      throw new RangeError('overlapping MMIO regions');
    }
    this.#regions.push({ base, end, read32, write32 });
  }

  #region(address) {
    checkAddress(address);
    const region = this.#regions.find(region => address >= region.base && address < region.end);
    if (!region) throw new RangeError('unmapped MMIO address');
    return region;
  }

  read32(address) {
    const region = this.#region(address);
    const value = region.read32(address - region.base);
    checkWord(value, 'read value');
    return value;
  }

  write32(address, value) {
    const region = this.#region(address);
    checkWord(value, 'write value');
    region.write32(address - region.base, value);
  }
}
