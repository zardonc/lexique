import { expect, test } from '@playwright/test';
import { syncActionSchema, syncResponseSchema, syncViewSchema } from '../src/platform/sync';
import { syncCounter, syncTimestamp } from '../src/platform/sync-protocol';
import { syncView } from './sync-fixture';

test('sync IPC rejects ambiguous resolutions and accepts stable branch selection', () => {
  const selected = { action: 'resolve', conflict_id: 'conflict-one', selected_op_id: 'op-stable-one' };
  expect(syncActionSchema.safeParse(selected).success).toBe(true);
  expect(syncActionSchema.safeParse({ ...selected, result: { kind: 'category', value: { name: 'Temps', name_key: 'temps' } } }).success).toBe(false);
  expect(syncActionSchema.safeParse({ action: 'resolve', conflict_id: 'conflict-one' }).success).toBe(false);
  expect(syncActionSchema.safeParse({ action: 'manual', token: 'unexpected' }).success).toBe(false);
  expect(syncActionSchema.safeParse({ action: 'interval', minutes: 10 }).success).toBe(false);
});

test('sync status rejects unknown states and fields', () => {
  expect(syncViewSchema.safeParse({ state: 'pretend_success' }).success).toBe(false);
  expect(syncViewSchema.safeParse(syncView).success).toBe(true);
  expect(syncViewSchema.safeParse({ ...syncView, cleanup_pending: true }).success).toBe(true);
  expect(syncViewSchema.safeParse({ ...syncView, cleanup_pending: 'true' }).success).toBe(false);
  expect(syncViewSchema.safeParse({ ...syncView, cleanup_pending: undefined }).success).toBe(false);
  expect(syncViewSchema.safeParse({ ...syncView, token: 'unexpected-field' }).success).toBe(false);
  expect(syncViewSchema.safeParse({ ...syncView, interval_minutes: 60 }).success).toBe(false);
});

test('malformed decimal protocol values return validation failures without throwing', () => {
  for (const value of ['many', '01', '+1', '1.5', '18446744073709551616']) expect(syncCounter.safeParse(value).success).toBe(false);
  for (const value of ['many', '-0', '01', '9223372036854775808']) expect(syncTimestamp.safeParse(value).success).toBe(false);
  expect(syncCounter.safeParse('18446744073709551615').success).toBe(true);
  expect(syncTimestamp.safeParse('-9223372036854775808').success).toBe(true);
});

test('all response envelopes and nested payloads reject undeclared fields', () => {
  const response = { kind: 'status', data: syncView };
  expect(syncResponseSchema.safeParse(response).success).toBe(true);
  expect(syncResponseSchema.safeParse({ ...response, secret: 'unexpected-field' }).success).toBe(false);
  expect(syncResponseSchema.safeParse({ kind: 'accepted', data: { started: true, token: 'unexpected-field' } }).success).toBe(false);
  expect(syncResponseSchema.safeParse({ kind: 'media_anomalies', data: [{ path: 'file', reason: 'damaged', hidden: true }] }).success).toBe(false);
  expect(syncResponseSchema.safeParse({ kind: 'card_history', data: [{ record_type: 'newer_version', payload: {} }] }).success).toBe(false);
});

test('BYO requests require a valid client ID and secret together', () => {
  const configured = { action: 'client', client_id: 'fixture-desktop.apps.googleusercontent.com', client_secret: 'fixture-secret' };
  expect(syncActionSchema.safeParse(configured).success).toBe(true);
  expect(syncActionSchema.safeParse({ action: 'client', client_id: null, client_secret: null }).success).toBe(true);
  expect(syncActionSchema.safeParse({ action: 'client', client_id: 'invalid' }).success).toBe(false);
  for (const client_secret of ['', 'has whitespace', '秘密', 'x'.repeat(4097), null, undefined]) {
    expect(syncActionSchema.safeParse({ ...configured, client_secret }).success).toBe(false);
  }
  expect(syncActionSchema.safeParse({ ...configured, client_id: null }).success).toBe(false);
});
