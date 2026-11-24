import { HardwareSourceError, lex } from './compiler.mjs';

const MAX_DEPTH = 64;
const IDENTIFIER = /^[A-Za-z_][A-Za-z0-9_]*$/;
const DECIMAL = /^[0-9]+(?:_[0-9]+)*$/;

function fail(code, token, message) {
  throw new HardwareSourceError(code, token.offset, message);
}

function checkDepth(token, depth) {
  if (depth > MAX_DEPTH) fail('DEVICE_DEPTH', token, 'device nesting limit exceeded');
}

function literal(token) {
  if (token.value === 'true' || token.value === 'false') {
    return { token, type: 'bool', value: token.value === 'true', depth: 0, constant: true };
  }
  if (!DECIMAL.test(token.value)) return undefined;
  const digits = token.value.replaceAll('_', '').replace(/^0+(?=\d)/, '');
  if (digits.length > 20) fail('DEVICE_RANGE', token, 'literal exceeds u64 bounds');
  return { token, value: BigInt(digits), depth: 0, constant: true };
}

function binary(token, left, right) {
  const depth = Math.max(left.depth, right.depth) + 1;
  checkDepth(token, depth);
  const comparison = token.value === 'eq' || token.value === 'neq';
  return {
    token, left, right, depth, comparison,
    type: comparison ? 'bool' : left.type ?? right.type,
    constant: left.constant && right.constant,
  };
}

function lowerExpression(node, type, dependencies) {
  const { token, binding, left, right } = node;
  if (node.type !== undefined && node.type !== type) {
    fail('DEVICE_TYPE', token, 'expression and its context require different types');
  }
  if (binding) {
    if (binding.kind === 'input') dependencies?.add(binding.name);
    return read => read(binding);
  }
  if (!left) {
    if (typeof node.value === 'bigint' &&
        (typeof type !== 'number' || node.value >= (1n << BigInt(type)))) {
      fail(typeof type === 'number' ? 'DEVICE_RANGE' : 'DEVICE_TYPE', token,
        'decimal literal requires a matching unsigned type and range');
    }
    return () => node.value;
  }

  const operandType = node.comparison ? left.type ?? right.type : type;
  if (operandType === undefined) {
    fail('DEVICE_TYPE', token, 'comparison requires a typed operand');
  }
  if (!node.comparison && typeof operandType !== 'number') {
    fail('DEVICE_TYPE', token, 'arithmetic requires unsigned operands');
  }
  const lhs = lowerExpression(left, operandType, dependencies);
  const rhs = lowerExpression(right, operandType, dependencies);
  const evaluate = lowerOperator(token, type, lhs, rhs);
  if (!node.constant) return evaluate;
  const value = evaluate();
  return () => value;
}

function lowerOperator(token, type, lhs, rhs) {
  switch (token.value) {
    case 'eq': return read => lhs(read) === rhs(read);
    case 'neq': return read => lhs(read) !== rhs(read);
    case 'wrapping_add': return read => BigInt.asUintN(type, lhs(read) + rhs(read));
    case 'wrapping_sub': return read => BigInt.asUintN(type, lhs(read) - rhs(read));
    case '+': return read => checked(lhs(read) + rhs(read));
    case '-': return read => checked(lhs(read) - rhs(read));
    default: throw new Error('unrecognized checked device operator');
  }

  function checked(value) {
    if (value < 0n || value >= (1n << BigInt(type))) {
      fail('DEVICE_OVERFLOW', token, 'unsigned arithmetic exceeded its declared width');
    }
    return value;
  }
}

class DeviceParser {
  #tokens;
  #cursor = 0;
  #bindings = new Map();

  constructor(source) {
    this.#tokens = lex(source, { deviceSyntax: true });
  }

  #peek() { return this.#tokens[this.#cursor]; }
  #take() { return this.#tokens[this.#cursor++]; }

  #accept(value) {
    if (this.#peek().value === value) return this.#take();
  }

  #expect(value) {
    const token = this.#take();
    if (token.value !== value) {
      fail('DEVICE_SYNTAX', token, 'expected ' + value + ', got ' + token.value);
    }
    return token;
  }

  #name() {
    const token = this.#take();
    if (!IDENTIFIER.test(token.value) || token.value === 'true' || token.value === 'false') {
      fail('DEVICE_NAME', token, 'expected an identifier');
    }
    return token;
  }

  #type(allowClock = false) {
    const token = this.#take();
    if (token.value === 'bool' || (allowClock && token.value === 'Clock')) return token.value;
    if (/^u(?:[1-9]|[1-5][0-9]|6[0-4])$/.test(token.value)) return Number(token.value.slice(1));
    fail('DEVICE_TYPE', token, 'expected bool, u1..u64' + (allowClock ? ', or Clock' : ''));
  }

  #bind(kind, type, token) {
    const name = token.value;
    if (this.#bindings.has(name)) fail('DEVICE_DUPLICATE', token, 'duplicate member ' + name);
    const binding = { kind, type, name };
    this.#bindings.set(name, binding);
    return binding;
  }

  #primary(depth) {
    const token = this.#take();
    checkDepth(token, depth);
    if (token.value === '(') {
      const expression = this.#expression(depth + 1);
      this.#expect(')');
      return expression;
    }
    if ((token.value === 'wrapping_add' || token.value === 'wrapping_sub') && this.#accept('(')) {
      const left = this.#expression(depth + 1);
      this.#expect(',');
      const right = this.#expression(depth + 1);
      this.#expect(')');
      return binary(token, left, right);
    }
    const constant = literal(token);
    if (constant) return constant;
    const binding = this.#bindings.get(token.value);
    if (binding?.kind !== 'input' && binding?.kind !== 'state') {
      fail('DEVICE_READ', token, 'expected a literal, data input, or state field');
    }
    return { token, type: binding.type, binding, depth: 0 };
  }

  #arithmetic(depth) {
    let node = this.#primary(depth);
    while (this.#peek().value === '+' || this.#peek().value === '-') {
      node = binary(this.#take(), node, this.#primary(depth));
    }
    return node;
  }

  #expression(depth = 0) {
    const left = this.#arithmetic(depth);
    if (this.#peek().value === 'eq' || this.#peek().value === 'neq') {
      return binary(this.#take(), left, this.#arithmetic(depth));
    }
    return left;
  }

  #conditional(depth) {
    checkDepth(this.#peek(), depth);
    const condition = lowerExpression(this.#expression(), 'bool');
    const yes = this.#block(depth);
    const no = this.#accept('else')
      ? (this.#accept('if') ? this.#conditional(depth + 1) : this.#block(depth))
      : undefined;

    // Branches are exclusive and can schedule the same field.
    return {
      writes: new Map([...yes.writes, ...(no?.writes ?? [])]),
      run(read, pending) {
        const branch = condition(read) ? yes : no;
        branch?.run(read, pending);
      },
    };
  }

  #nextWrite() {
    const name = this.#name();
    const binding = this.#bindings.get(name.value);
    if (binding?.kind !== 'state') fail('DEVICE_WRITE', name, 'next requires a state field');
    this.#expect('=');
    const evaluate = lowerExpression(this.#expression(), binding.type);
    this.#accept(';');
    return {
      writes: new Map([[binding.name, name]]),
      run(read, pending) { pending.set(binding.name, evaluate(read)); },
    };
  }

  #block(depth) {
    checkDepth(this.#peek(), depth);
    this.#expect('{');
    const operations = [];
    const writes = new Map();
    while (!this.#accept('}')) {
      let operation;
      if (this.#accept('if')) {
        operation = this.#conditional(depth + 1);
      } else {
        this.#expect('next');
        operation = this.#nextWrite();
      }
      for (const [name, token] of operation.writes) {
        if (writes.has(name)) fail('DEVICE_MULTIPLE_WRITE', token, 'multiple next writes to ' + name);
        writes.set(name, token);
      }
      operations.push(operation.run);
    }
    return {
      writes,
      run(read, pending) {
        for (const operation of operations) operation(read, pending);
      },
    };
  }

  parse() {
    this.#expect('define');
    this.#expect('device');
    const name = this.#name().value;
    this.#expect('as');
    const inputs = new Map();
    let clock;
    while (this.#accept('input')) {
      const type = this.#type(true);
      const token = this.#name();
      if (type === 'Clock') {
        if (clock) fail('DEVICE_CLOCK', token, 'exactly one Clock input is allowed');
        clock = this.#bind('clock', type, token);
      } else {
        const binding = this.#bind('input', type, token);
        inputs.set(binding.name, type);
      }
      this.#accept(';');
    }
    if (!clock) fail('DEVICE_CLOCK', this.#peek(), 'missing Clock input');

    this.#expect('state');
    this.#expect('{');
    const initialState = new Map();
    while (!this.#accept('}')) {
      this.#expect('let');
      const type = this.#type();
      const token = this.#name();
      this.#expect(':');
      const initializer = this.#take();
      const value = literal(initializer);
      if (!value) fail('DEVICE_INITIALIZER', initializer, 'state requires a literal initial value');
      initialState.set(token.value, lowerExpression(value, type)());
      this.#bind('state', type, token);
      this.#accept(';');
    }

    const outputs = new Map();
    while (this.#accept('output')) {
      const type = this.#type();
      const binding = this.#bind('output', type, this.#name());
      this.#expect('=');
      const dependencies = new Set();
      const evaluate = lowerExpression(this.#expression(), type, dependencies);
      outputs.set(binding.name, { type, dependencies, evaluate });
      this.#accept(';');
    }

    this.#expect('on');
    this.#expect('rising');
    this.#expect('(');
    const trigger = this.#name();
    if (trigger.value !== clock.name) fail('DEVICE_CLOCK', trigger, 'expected the declared Clock input');
    this.#expect(')');
    const { run } = this.#block(0);
    this.#expect('end');
    this.#expect('<eof>');
    return { name, inputs, initialState, outputs, run };
  }
}

export function parseVirtualDevice(source) {
  return new DeviceParser(source).parse();
}
