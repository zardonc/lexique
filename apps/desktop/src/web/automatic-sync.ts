import type { WebRuntimeAdapter } from './runtime';
const isolated = new Set(['replica_retired', 'membership_changed']);

/** Local transactions are durable before any of these network triggers run. */
export class AutomaticSync {
  private timer: number | undefined;
  private stop: (() => void) | undefined;
  private running = false;
  private stopped = false;
  private signature = '';
  private foregroundAt = Date.now();
  private pending = 0;
  private pullRequested = false;
  private uploadRequested = false;
  constructor(private readonly host: WebRuntimeAdapter, private readonly onError: (message: string) => void,
    private readonly onRecovered: () => void = () => {}) {}
  async start() {
    window.addEventListener('online', this.online);
    window.addEventListener('beforeunload', this.leave);
    document.addEventListener('visibilitychange', this.visibility);
    this.running = true;
    await this.changed();
    this.stop = await this.host.sync.subscribe(() => { void this.changed(); }, () => { void this.changed(); });
    this.running = false;
    await this.run('pull');
  }
  private async changed() {
    try {
      const state = await this.host.pendingWork(); this.pending = state.pending;
      if (this.stopped || state.signature === this.signature) return;
      if (this.running) {
        if (state.ratings >= 10) {
          this.signature = state.signature;
          this.uploadRequested = true;
        }
        return;
      }
      this.signature = state.signature; window.clearTimeout(this.timer);
      if (!state.pending) return;
      if (state.ratings >= 10) { void this.run('upload'); return; }
      this.timer = window.setTimeout(() => { void this.run('upload'); }, 15_000);
    } catch (cause) { this.onError(`Could not read pending synchronization work: ${String(cause)}`); }
  }
  completed() { void this.run('upload'); }
  committed() { return this.changed(); }
  private async run(mode: 'pull' | 'upload') {
    if (this.stopped || !navigator.onLine) return;
    if (this.running) {
      if (mode === 'pull') this.pullRequested = true;
      else this.uploadRequested = true;
      return;
    }
    this.running = true; window.clearTimeout(this.timer);
    try { await this.synchronize(mode); }
    catch (cause) { this.onError(`Automatic ${mode} synchronization failed: ${String(cause)}`); }
    finally { this.running = false; await this.next(); }
  }
  private async synchronize(mode: 'pull' | 'upload') {
    if (!await this.host.checkAccount()) return;
    const view = await this.host.sync.refresh();
    if (!view.folder_id || isolated.has(view.state)) return;
    if (mode === 'upload' && !view.pending) return;
    if (mode === 'pull') await this.host.sync.manual(); else await this.host.sync.upload();
    this.onRecovered();
  }
  private async next() {
    if (this.stopped) return;
    if (this.pullRequested) { this.pullRequested = false; await this.run('pull'); }
    else if (this.uploadRequested) {
      this.uploadRequested = false;
      await this.run('upload');
    }
    else await this.retryPending();
  }
  private async retryPending() {
    try { const state = await this.host.pendingWork(); this.pending = state.pending; this.signature = state.signature;
      const view = await this.host.sync.status(); if (isolated.has(view.state)) return;
      if (state.pending) this.timer = window.setTimeout(() => { void this.run('upload'); }, 15_000);
    } catch (cause) { this.onError(`Could not schedule synchronization retry: ${String(cause)}`); }
  }
  private online = () => { this.foregroundAt = Date.now(); void this.run('pull'); };
  private visibility = () => {
    if (document.visibilityState === 'hidden') {
      if (this.pending) void this.run('upload');
      return;
    }
    if (Date.now() - this.foregroundAt < 60_000) return;
    this.foregroundAt = Date.now(); void this.run('pull');
  };
  private leave = (event: BeforeUnloadEvent) => { if (this.pending) { event.preventDefault(); event.returnValue = ''; } };
  close() {
    this.stopped = true; window.clearTimeout(this.timer); this.stop?.();
    window.removeEventListener('online', this.online); window.removeEventListener('beforeunload', this.leave);
    document.removeEventListener('visibilitychange', this.visibility);
  }
}
