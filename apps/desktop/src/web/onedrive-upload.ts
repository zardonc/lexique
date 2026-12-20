import { authorizationGeneration, ReloginRequired } from './cloud-auth';
import { commitWrites, readStores } from './database';
import { readState } from './state';
import type { WebContext } from './state';
import { sha256 } from './sync-types';
import type { Binding } from './sync-types';
import { signedLink, itemId } from './onedrive';
import type { OneDrive } from './onedrive';
import { DriveError } from './google-drive';

const ALIGNMENT = 327_680, SMALL = 4 * 1024 * 1024, CHUNK = 10 * ALIGNMENT;
interface Upload {
  readonly key: string; readonly uploadUrl: string; readonly expirationDateTime: string;
  readonly nextExpectedRanges: readonly string[]; readonly size: number; readonly sha256: string;
}
interface Target { readonly context: WebContext; readonly drive: OneDrive; readonly binding: Binding; readonly parent: string; readonly name: string; readonly path: string; readonly generation: number }
interface Attempt { readonly target: Target; readonly expected: Uint8Array; readonly digest: string; readonly generation: number; readonly key: string }
const endpoint = (target: Target) => `me/drive/items/${encodeURIComponent(itemId(target.parent))}:/${encodeURIComponent(target.name)}:/createUploadSession`;
function requireAuthorization(attempt: Attempt) {
  if (attempt.generation !== authorizationGeneration()) throw new ReloginRequired('OneDrive upload stopped because authorization was cleared.');
}
async function save(attempt: Attempt, value?: Upload) {
  requireAuthorization(attempt); const { db } = attempt.target.context, state = await readState(db);
  requireAuthorization(attempt);
  await commitWrites(db, state.local.revision, [value ? { store: 'sync_upload_sessions', value } : { store: 'sync_upload_sessions', remove: attempt.key }]);
}
async function verify(attempt: Attempt): Promise<boolean> {
  const { drive, parent, name } = attempt.target;
  const matches = await drive.find({ parent, name }); if (!matches.length) return false;
  if (matches.length !== 1 || matches[0].mimeType === 'application/vnd.google-apps.folder') throw new Error('Immutable OneDrive object path collision');
  const actual = await drive.bytes(matches[0].id);
  if (actual.length !== attempt.expected.length || await sha256(actual) !== attempt.digest) throw new Error('Immutable OneDrive object contains different bytes');
  await save(attempt); return true;
}
function progress(value: Record<string, unknown>, initial: Upload): Upload {
  const expirationDateTime = value.expirationDateTime ?? initial.expirationDateTime;
  if (typeof expirationDateTime !== 'string' || !Number.isFinite(Date.parse(expirationDateTime)) || !Array.isArray(value.nextExpectedRanges) ||
    value.nextExpectedRanges.some((range) => typeof range !== 'string')) throw new Error('Invalid OneDrive upload progress');
  const result = { ...initial, expirationDateTime, nextExpectedRanges: value.nextExpectedRanges as string[] }; fragment(result); return result;
}
function fragment(upload: Upload) {
  const ranges = upload.nextExpectedRanges.map((range) => {
    if (!/^\d+-\d*$/u.test(range)) throw new Error('Invalid OneDrive missing range');
    const [first, last] = range.split('-'), start = Number(first), limit = last ? Number(last) + 1 : upload.size;
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(limit) || start < 0 || start >= limit || limit > upload.size) throw new Error('Invalid OneDrive missing range');
    return { start, limit };
  }).sort((a, b) => a.start - b.start);
  const range = ranges[0]; if (!range) throw new Error('OneDrive upload has no missing range');
  const end = upload.size <= SMALL ? range.limit : Math.min(range.start + CHUNK, range.limit);
  if (upload.size > SMALL && (range.start % ALIGNMENT || end < upload.size && (end - range.start) % ALIGNMENT)) throw new Error('OneDrive upload range is not 320 KiB aligned');
  return { start: range.start, end };
}
async function transfer(attempt: Attempt, upload: Upload, init: RequestInit = {}) {
  requireAuthorization(attempt);
  // uploadUrl is preauthenticated. Bearer tokens and cookies must never accompany it.
  try { return await fetch(signedLink(upload.uploadUrl), { ...init, mode: 'cors', credentials: 'omit', cache: 'no-store', redirect: 'error', signal: AbortSignal.timeout(15_000) }); }
  catch (cause) { throw new Error('OneDrive transfer interrupted; upload progress was retained for retry.', { cause }); }
}
async function create(attempt: Attempt): Promise<Upload> {
  requireAuthorization(attempt);
  const response = await attempt.target.drive.request(endpoint(attempt.target), { method: 'POST', headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ item: { '@microsoft.graph.conflictBehavior': 'fail', name: attempt.target.name } }) });
  if (!response.ok) throw new DriveError(response.status, `OneDrive upload session creation failed (${response.status})`);
  const value = await response.json();
  const upload = progress({ ...value, nextExpectedRanges: value.nextExpectedRanges ?? ['0-'] }, { key: attempt.key,
    uploadUrl: signedLink(value.uploadUrl), expirationDateTime: '', nextExpectedRanges: [], size: attempt.expected.length, sha256: attempt.digest });
  await save(attempt, upload); return upload;
}
async function recover(attempt: Attempt, saved: Upload): Promise<Upload | undefined> {
  if (saved.size !== attempt.expected.length || saved.sha256 !== attempt.digest) throw new Error('Pending immutable OneDrive upload contains different bytes');
  if (!Number.isFinite(Date.parse(saved.expirationDateTime))) throw new Error('Invalid saved OneDrive upload expiration');
  if (Date.parse(saved.expirationDateTime) <= Date.now()) { await save(attempt); return undefined; }
  const response = await transfer(attempt, saved);
  if ([404, 410].includes(response.status)) { await save(attempt); return undefined; }
  if (!response.ok) throw new DriveError(response.status, `OneDrive upload status failed (${response.status})`);
  const updated = progress(await response.json(), saved); await save(attempt, updated); return updated;
}
async function send(attempt: Attempt, upload: Upload): Promise<Upload | undefined> {
  const { start, end } = fragment(upload);
  const response = await transfer(attempt, upload, { method: 'PUT', headers: { 'Content-Type': 'application/octet-stream',
    'Content-Range': `bytes ${start}-${end - 1}/${upload.size}` }, body: new Uint8Array(attempt.expected.slice(start, end)) });
  if ([200, 201].includes(response.status)) {
    if (!await verify(attempt)) throw new Error('Completed OneDrive upload is missing; progress was retained.'); return undefined;
  }
  if (response.status === 416) return await recover(attempt, upload) ?? await create(attempt);
  if ([404, 410].includes(response.status)) { await save(attempt); return create(attempt); }
  if (response.status !== 202) throw new DriveError(response.status, `OneDrive upload failed (${response.status}); progress was retained.`);
  const updated = progress(await response.json(), upload); await save(attempt, updated); return updated;
}
export async function uploadObject(target: Target, expected: Uint8Array) {
  if (!expected.length || expected.length > 64 * 1024 * 1024) throw new Error('OneDrive object must be nonempty and at most 64 MiB');
  const attempt: Attempt = { target, expected, digest: await sha256(expected), generation: target.generation,
    key: JSON.stringify(['onedrive', target.binding.account_sub, target.binding.remote_root_id, target.path]) };
  if (await verify(attempt)) return;
  const rows = (await readStores(target.context.db, ['sync_upload_sessions'])).get('sync_upload_sessions') as Upload[];
  const saved = rows.find((row) => row.key === attempt.key);
  let upload = saved ? await recover(attempt, saved) : undefined;
  if (!upload) upload = await create(attempt);
  for (let fragments = 0; upload; fragments++) {
    if (fragments >= 1024) throw new Error('OneDrive upload made no complete progress; session was retained.');
    upload = await sendVerified(attempt, upload);
  }
}
async function sendVerified(attempt: Attempt, upload: Upload) {
  try { return await send(attempt, upload); }
  catch (cause) { if (cause instanceof ReloginRequired) throw cause; if (await verify(attempt)) return undefined; throw cause; }
}
