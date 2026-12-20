const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

/** Copy request/result synchronously; views and pointers expire after each call. */
export function invokeJson(instance, entry, input) {
  const api = instance.exports;
  const bytes = typeof input === 'string' ? encoder.encode(input) : input;
  const limit = api.abi_input_limit(entry);
  if (!limit || !bytes.length || bytes.length > limit) throw new Error('Input exceeds entry byte limit');
  try {
    const pointer = api.abi_request(entry, bytes.length) >>> 0;
    if (!pointer || pointer + bytes.length > api.memory.buffer.byteLength) throw new Error('Invalid request pointer');
    new Uint8Array(api.memory.buffer, pointer, bytes.length).set(bytes);
    const length = api.abi_execute(entry, pointer, bytes.length) >>> 0;
    const result = api.abi_result() >>> 0;
    if (length !== api.abi_result_len() || length > api.abi_output_limit(entry) || !result || result + length > api.memory.buffer.byteLength) throw new Error('Invalid result pointer or output length');
    const output = new Uint8Array(api.memory.buffer, result, length).slice();
    return JSON.parse(decoder.decode(output));
  } finally { api.abi_release(); }
}
