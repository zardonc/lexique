export const rejoinText = {
  en: { title: 'Reconfigure this replica', hint: 'Cloud membership changed. Uploads are paused; local records, review history and unsent edits remain available.',
    merge: 'Keep local data and merge with cloud', replace: 'Replace local data with latest cloud state', backup: 'Create complete backup',
    acknowledge: 'I understand the selected reconfiguration and want to continue', backupHint: 'Save a complete backup or explicitly acknowledge before continuing. A native backup is also retained during reconfiguration.',
    pending: 'Unsent operations', cloud: 'Cloud dataset' },
  zh: { title: '重新配置此副本', hint: '云端成员已变更。上传已暂停，本机记录、复习历史及未发修改仍然保留。',
    merge: '保留本机数据并与云端合并', replace: '用云端最新状态替换本机', backup: '创建完整备份',
    acknowledge: '我理解所选重配操作并确认继续', backupHint: '请先保存完整备份或明确确认继续。原生重配过程中也会保留完整备份。',
    pending: '未发操作', cloud: '云端数据集' },
  fr: { title: 'Reconfigurer cette réplique', hint: 'Les membres du cloud ont changé. Les envois sont suspendus ; les données locales, l’historique et les modifications non envoyées sont conservés.',
    merge: 'Conserver les données locales et fusionner', replace: 'Remplacer les données locales par le cloud actuel', backup: 'Créer une sauvegarde complète',
    acknowledge: 'Je comprends la reconfiguration choisie et confirme la poursuite', backupHint: 'Enregistrez une sauvegarde complète ou confirmez explicitement. Une sauvegarde native est aussi conservée pendant la reconfiguration.',
    pending: 'Opérations non envoyées', cloud: 'Jeu de données cloud' },
};
export function requiresRejoin(state: string | undefined) { return state === 'replica_retired'; }
