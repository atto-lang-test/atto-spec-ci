import { isProxy } from 'node:util/types';

export function snapshotDataRecord(record, label) {
  if (record === null || typeof record !== 'object' || isProxy(record) || Array.isArray(record)) {
    throw new TypeError(label + ' must be a plain data record');
  }
  const prototype = Object.getPrototypeOf(record);
  if (prototype !== null && prototype !== Object.prototype) {
    throw new TypeError(label + ' must be a plain data record');
  }

  const descriptors = Object.getOwnPropertyDescriptors(record);
  const snapshot = new Map();
  for (const key of Reflect.ownKeys(descriptors)) {
    if (typeof key !== 'string' || !Object.hasOwn(descriptors[key], 'value')) {
      throw new TypeError(label + ' requires own string-keyed data properties');
    }
    snapshot.set(key, descriptors[key].value);
  }
  return snapshot;
}
