import type { ConflictValue, SyncCardHistory, SyncConflict } from '../src/platform/sync-protocol';
import { syncView } from './sync-fixture';

export const vocabularyValue: Extract<ConflictValue, { kind: 'vocabulary' }> = { kind: 'vocabulary', value: { headword: 'école', reference: null, digest: [], import_source: null,
  notes: 'Note gauche', example_fr: 'Je vais à l’école.', example_zh: '我去学校。', example_source: null, example_sense: null,
  more_examples: [{ fr: 'Une école.', zh: '一所学校。', source: null, sense: null }], created_at: '1000', updated_at: '2000' } };
export const noteConflict: SyncConflict = { conflict_id: 'note-conflict', conflict_kind: 'note_content', entity: { entity_kind: 'vocabulary', sync_id: '4'.repeat(32), generation: '1', parent_op_id: null }, base: null,
  branch_a: { op_ids: ['note-op-left'], value: vocabularyValue }, branch_b: { op_ids: ['note-op-right'], value: { ...vocabularyValue, value: { ...vocabularyValue.value, notes: 'Note droite', example_fr: 'L’école est grande.' } } } };
export const categoryConflict: SyncConflict = { conflict_id: 'category-conflict', conflict_kind: 'category_rename', entity: { entity_kind: 'category', sync_id: '5'.repeat(32), generation: '1', parent_op_id: null }, base: null,
  branch_a: { op_ids: ['rename-op-left'], value: { kind: 'category', value: { name: 'Temps', name_key: 'temps' } } },
  branch_b: { op_ids: ['rename-op-right'], value: { kind: 'category', value: { name: 'Verbes', name_key: 'verbes' } } } };
export const cardConflict: SyncConflict = { conflict_id: 'card-conflict', conflict_kind: 'card_progress', entity: { entity_kind: 'card', sync_id: '6'.repeat(32), generation: '1', parent_op_id: null }, base: null,
  branch_a: { op_ids: ['rating-op-left'], value: { kind: 'card_progress', value: { phase: 'review', memory: { stability: 12, difficulty: 4 }, last_review_at: '1796112000', due_at: '1796198400' } } },
  branch_b: { op_ids: ['rating-op-right'], value: { kind: 'card_progress', value: { phase: 'relearning', memory: { stability: 2, difficulty: 6 }, last_review_at: '1796112000', due_at: '1796112600' } } } };
export const grammarConflict: SyncConflict = { conflict_id: 'grammar-conflict', conflict_kind: 'note_content', entity: { entity_kind: 'grammar', sync_id: 'grammar-fixture', generation: '1', parent_op_id: null }, base: null,
  branch_a: { op_ids: ['grammar-op-left'], value: { kind: 'grammar', value: { title: 'Passé composé', body: 'Texte gauche', created_at: '1000', updated_at: '2000' } } },
  branch_b: { op_ids: ['grammar-op-right'], value: { kind: 'grammar', value: { title: 'Temps passé', body: 'Texte droite', created_at: '1000', updated_at: '3000' } } } };
export const cardHistory: readonly SyncCardHistory[] = [cardConflict.branch_a, cardConflict.branch_b].map((branch, index) => {
  if (branch.value.kind !== 'card_progress') throw new Error('Expected card fixture');
  return { record_type: 'rating', payload: { op_id: branch.op_ids[0], replica_id: (index === 0 ? '7' : '8').repeat(32), seq: '1', card_sync_id: cardConflict.entity.sync_id, parent_op_id: 'common-rating', active: true,
    rating: { rating: index === 0 ? 'good' : 'again', reviewed_at: '1796112000', timezone: 'UTC', learning_day: '2026-12-01', quota: 'review', before_state: { phase: 'review', memory: null, last_review_at: null, due_at: null },
      result: { card: branch.value.value, elapsed_days: 1, step_seconds: null, interval_days: 1, model: { version: 'fixture-model', parameters: [1] }, retention_percent: 90, timezone_database: 'fixture-timezone' } } } };
});
export function resolution(conflict: SyncConflict, result: ConflictValue, selected?: string) {
  return { kind: 'resolution', data: { protocol_version: 1, dataset_id: syncView.dataset_id, epoch: 1, replica_id: syncView.replica_id,
    seq: '1', op_id: 'resolution-op', tx_group_id: 'resolution-tx', entity: conflict.entity, created_at: '2026-12-01T11:00:00Z',
    operation: { op_type: 'conflict.resolve', payload: { conflict_id: conflict.conflict_id, branch_a_op_ids: conflict.branch_a.op_ids, branch_b_op_ids: conflict.branch_b.op_ids, result,
      ...(selected ? { selected_branch: selected } : {}) } } } };
}
