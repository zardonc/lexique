export interface BrowserSpeechPreference { readonly enabled: boolean; readonly voice: string | null }
export interface BrowserSpeechState extends BrowserSpeechPreference {
  readonly ready: boolean; readonly supported: boolean; readonly voices: readonly SpeechSynthesisVoice[];
  readonly card: number | null; readonly phase: 'idle' | 'queued' | 'playing' | 'ended'; readonly played: boolean; readonly error: string;
}

const language = (tag: string) => tag.trim().replaceAll('_', '-').toLowerCase();
const french = (voice: SpeechSynthesisVoice) => /^fr(?:-|$)/.test(language(voice.lang));

/** Browser speech is a local capability; it never writes scheduling or pause operations. */
export class BrowserSpeech {
  private readonly listeners = new Set<() => void>();
  private readonly engine = typeof speechSynthesis === 'undefined' ? null : speechSynthesis;
  private session: { readonly card: number; readonly utterance: SpeechSynthesisUtterance; active: boolean } | null = null;
  private disposed = false;
  private value: BrowserSpeechState = { enabled: false, voice: null, ready: false,
    supported: this.engine !== null && typeof SpeechSynthesisUtterance !== 'undefined', voices: [],
    card: null, phase: 'idle', played: false, error: '' };
  constructor(private readonly preference: (input?: BrowserSpeechPreference) => Promise<BrowserSpeechPreference>, private readonly changed: () => void) {
    this.engine?.addEventListener('voiceschanged', this.refreshVoices);
    this.refreshVoices();
    void preference().then((value) => {
      if (this.disposed) return;
      if (typeof value.enabled !== 'boolean' || (value.voice !== null && typeof value.voice !== 'string')) throw new Error('Invalid browser speech preference');
      this.update({ ...value, ready: true }); this.changed();
    }).catch((cause: unknown) => { if (!this.disposed) this.update({ error: String(cause) }); });
  }
  readonly snapshot = () => this.value;
  readonly subscribe = (listener: () => void) => { this.listeners.add(listener); return () => { this.listeners.delete(listener); }; };
  private update(value: Partial<BrowserSpeechState>) { this.value = { ...this.value, ...value }; for (const listener of this.listeners) listener(); }
  readonly selected = () => this.value.voices.find((voice) => voice.voiceURI === this.value.voice) ?? this.value.voices[0] ?? null;
  readonly canQueue = () => this.value.ready && this.value.enabled && this.value.supported && this.selected() !== null;
  readonly canRate = (card: number) => this.canQueue() && this.value.card === card && this.value.played;
  private readonly refreshVoices = () => {
    try {
      const voices = (this.engine?.getVoices() ?? []).filter(french)
        .sort((a, b) => Number(language(b.lang) === 'fr-fr') - Number(language(a.lang) === 'fr-fr'));
      const previous = this.selected();
      this.update({ voices });
      if (previous && this.selected()?.voiceURI !== previous.voiceURI) this.cancel();
      this.changed();
    } catch (cause) { this.cancel(); this.update({ voices: [], error: String(cause) }); this.changed(); }
  };
  async choose(input: BrowserSpeechPreference) {
    this.cancel();
    try {
      const saved = await this.preference(input);
      if (this.disposed) return;
      this.update({ ...saved, error: '' }); this.changed();
    } catch (cause) { this.update({ error: String(cause) }); throw cause; }
  }
  play(card: number, text: string) {
    this.cancel(); this.update({ error: '' });
    if (!this.canQueue()) { this.update({ error: 'French browser speech is unavailable' }); return; }
    try {
      const voice = this.selected()!, utterance = new SpeechSynthesisUtterance(text.normalize('NFC'));
      utterance.voice = voice; utterance.lang = voice.lang.replaceAll('_', '-');
      const session = { card, utterance, active: true }; this.session = session;
      const current = () => this.session === session && session.active && this.canQueue();
      utterance.onstart = () => { if (current()) this.update({ played: true, phase: 'playing' }); };
      utterance.onend = () => { if (current()) { session.active = false; this.update({ phase: 'ended' }); } };
      utterance.onerror = (event) => {
        if (!current()) return;
        session.active = false;
        this.update({ played: false, phase: 'idle', error: event.error });
      };
      this.update({ card, played: false, phase: 'queued' });
      this.engine!.speak(utterance);
    } catch (cause) { this.cancel(); this.update({ error: String(cause) }); }
  }
  cancel(card?: number) {
    if (card !== undefined && this.session?.card !== card) return;
    const hadSession = this.session !== null;
    if (this.session) this.session.active = false;
    this.session = null; this.update({ card: null, played: false, phase: 'idle' });
    if (hadSession) {
      try { this.engine?.cancel(); }
      catch (cause) { this.update({ error: String(cause) }); }
    }
  }
  close() { this.disposed = true; this.cancel(); this.engine?.removeEventListener('voiceschanged', this.refreshVoices); this.listeners.clear(); }
}
