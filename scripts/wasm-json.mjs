const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

/** Frozen JSON ABI entries shared by browser hosts and native parity fixtures. */
export const JsonEntry = Object.freeze({
  schedule: 1, learningUsage: 2, reviewQueue: 3, commitManifest: 4, oplogSegment: 5,
  syncDecision: 6, importSnapshot: 7, buildSnapshot: 8, verifyCheckpoint: 9,
  selectCheckpoint: 10, hostContext: 11, buildOperation: 12, learningHost: 13,
  readBackup: 14, datasetMetadata: 15, verifyBatch: 16, membershipTransition: 17,
  selectMembership: 18, replicaAcknowledgment: 19, replicaRoster: 20,
  gcReplacement: 21, selectReplacement: 22, planGc: 23, verifyGcRecovery: 24,
  managedDeletions: 25, verifyGcReplay: 26,
});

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
