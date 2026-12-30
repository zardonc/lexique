export function invokeJson(instance: WebAssembly.Instance, entry: number, input: string | Uint8Array): unknown;
export const JsonEntry: Readonly<{
  schedule: 1; learningUsage: 2; reviewQueue: 3; commitManifest: 4; oplogSegment: 5;
  syncDecision: 6; importSnapshot: 7; buildSnapshot: 8; verifyCheckpoint: 9;
  selectCheckpoint: 10; hostContext: 11; buildOperation: 12; learningHost: 13;
  readBackup: 14; datasetMetadata: 15; verifyBatch: 16; membershipTransition: 17;
  selectMembership: 18; replicaAcknowledgment: 19; replicaRoster: 20;
  gcReplacement: 21; selectReplacement: 22; planGc: 23; verifyGcRecovery: 24;
  managedDeletions: 25; verifyGcReplay: 26;
}>;
export type JsonEntry = typeof JsonEntry[keyof typeof JsonEntry];
