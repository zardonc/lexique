import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { z } from 'zod';

export const ocrOnnxItemKindSchema = z.enum(['runtime', 'pack']);
export type OcrOnnxItemKind = z.infer<typeof ocrOnnxItemKindSchema>;

export const ocrModelProgressPhaseSchema = z.enum([
  'downloading', 'verifying', 'extracting', 'switching', 'completed', 'cancelled', 'failed',
]);
export type OcrModelProgressPhase = z.infer<typeof ocrModelProgressPhaseSchema>;

export const ocrModelProgressEventSchema = z.object({
  item_id: z.string().min(1).max(128),
  kind: ocrOnnxItemKindSchema,
  version: z.string().min(1).max(128),
  phase: ocrModelProgressPhaseSchema,
  downloaded_bytes: z.number().int().nonnegative().safe(),
  total_bytes: z.number().int().nonnegative().safe().nullable(),
  percent: z.number().int().min(0).max(100),
  message: z.string().max(2000).nullable(),
}).strict().readonly();
export type OcrModelProgressEvent = z.infer<typeof ocrModelProgressEventSchema>;

export const ocrOnnxItemStatusSchema = z.object({
  id: z.string().min(1).max(128),
  kind: ocrOnnxItemKindSchema,
  tier: z.enum(['mobile', 'server']).nullable(),
  language: z.enum(['latin', 'ch']).nullable(),
  installed_version: z.string().max(128).nullable(),
  available_version: z.string().max(128).nullable(),
  update_available: z.boolean(),
  size: z.number().int().nonnegative().safe().nullable(),
  download_available: z.boolean(),
}).strict().readonly();
export type OcrOnnxItemStatus = z.infer<typeof ocrOnnxItemStatusSchema>;

export const ocrOnnxStatusSchema = z.object({
  platform: z.string().min(1).max(64),
  manifest_version: z.string().max(128).nullable(),
  manifest_cached: z.boolean(),
  runtime: ocrOnnxItemStatusSchema,
  packs: z.array(ocrOnnxItemStatusSchema).max(16).readonly(),
  runtime_restart_required: z.boolean().optional(),
  runtime_pending_delete: z.boolean().optional(),
}).strict().readonly();
export type OcrOnnxStatus = z.infer<typeof ocrOnnxStatusSchema>;

const itemIdSchema = z.string().min(1).max(128).regex(/^[A-Za-z0-9._-]+$/);

export const ocrModelRuntime = {
  async ocrOnnxStatus(): Promise<OcrOnnxStatus | null> {
    if (!isTauri()) return null;
    return ocrOnnxStatusSchema.parse(await invoke('ocr_onnx_status'));
  },
  async ocrOnnxCheckUpdates(): Promise<OcrOnnxStatus | null> {
    if (!isTauri()) return null;
    return ocrOnnxStatusSchema.parse(await invoke('ocr_onnx_check_updates'));
  },
  async ocrOnnxDownload(kind: OcrOnnxItemKind, id: string): Promise<OcrOnnxStatus | null> {
    if (!isTauri()) return null;
    return ocrOnnxStatusSchema.parse(await invoke('ocr_onnx_download', {
      kind: ocrOnnxItemKindSchema.parse(kind),
      id: itemIdSchema.parse(id),
    }));
  },
  async ocrOnnxCancelDownload(id?: string): Promise<void> {
    if (!isTauri()) return;
    await invoke('ocr_onnx_cancel_download', { id: id === undefined ? null : itemIdSchema.parse(id) });
  },
  async ocrOnnxImportZip(kind: OcrOnnxItemKind, id: string): Promise<OcrOnnxStatus | null> {
    if (!isTauri()) return null;
    return ocrOnnxStatusSchema.parse(await invoke('ocr_onnx_import_zip', {
      kind: ocrOnnxItemKindSchema.parse(kind),
      id: itemIdSchema.parse(id),
    }));
  },
  async ocrOnnxDelete(kind: OcrOnnxItemKind, id: string): Promise<OcrOnnxStatus | null> {
    if (!isTauri()) return null;
    return ocrOnnxStatusSchema.parse(await invoke('ocr_onnx_delete', {
      kind: ocrOnnxItemKindSchema.parse(kind),
      id: itemIdSchema.parse(id),
    }));
  },
  async onOcrModelProgress(callback: (event: OcrModelProgressEvent) => void, failed: (cause: unknown) => void): Promise<() => void> {
    if (!isTauri()) return () => {};
    return listen('ocr-model-progress', (event) => {
      const parsed = ocrModelProgressEventSchema.safeParse(event.payload);
      if (parsed.success) callback(parsed.data); else failed(parsed.error);
    });
  },
};
