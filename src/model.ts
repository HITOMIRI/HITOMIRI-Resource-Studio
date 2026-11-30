import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

export type Kind = 'hit' | 'system' | 'character' | 'titles' | 'nameplate' | 'voice';
export type Language = 'ja' | 'en' | 'zh-CN';
export const languages: Record<Language, string> = { ja: '日本語', en: 'English', 'zh-CN': '简体中文' };
export interface Locale { name: string; illustrator: string; description: string; notice: string }
export interface Clip {
  asset: string; trimStart: number; trimEnd: number | null; gainDb: number; cueGain?: number | null;
  loopFrames: [number, number] | null; loopStartMs: number | null; preserveRate: boolean;
}
export interface Picture { asset: string; zoom: number; x: number; y: number; originalSize: boolean }
export interface Form { locales: Partial<Record<Language, Locale>>; pictures: Partial<Record<Size, Picture>> }
export interface Trophy { id: string; rarity: number; text: string; description: string }
export type Size = 'sm' | 'md' | 'lg';
export type ImageSize = Size | 'nameplate' | 'voice';
export interface Project {
  schemaVersion: number; kind: Kind; id: string; name: string; formatVersion: number; category: string;
  displayCategory: string; defaultSkill: string; clips: Record<string, Clip>; cover: Picture | null;
  forms: Form[]; titles: Trophy[]; locales: Partial<Record<Language, Locale>>; voiceVolume: number; longVoice: boolean;
}
export type ProjectPatch = Partial<Project> | ((current: Project) => Partial<Project>);
export interface OpenProject { root: string; project: Project }
export interface Slot { id: string; group: string; label: string; version: number; looping: boolean }
export interface Report { files: string[]; issues: { severity: 'error' | 'warning'; target: string; message: string }[] }
export interface Wave { sourceSeconds: number; frames: number; rate: number; peaks: number[]; clipped: boolean }

export const clipGain = { min: -60, max: 24, step: 0.5 };

export const sizes: Record<ImageSize, { label: string; width: number; height: number }> = {
  sm: { label: '头像', width: 128, height: 128 },
  md: { label: '卡片', width: 420, height: 295 },
  lg: { label: '立绘', width: 1024, height: 1300 },
  nameplate: { label: '名牌', width: 576, height: 228 },
  voice: { label: '封面', width: 370, height: 254 },
};
export const emptyLocale: Locale = { name: '', illustrator: '', description: '', notice: '' };
export const emptyTrophy: Trophy = { id: '', rarity: 0, text: '', description: '' };
export const newClip = (asset: string): Clip => ({
  asset, trimStart: 0, trimEnd: null, gainDb: 0, loopFrames: null, loopStartMs: null, preserveRate: false,
});
export const newPicture = (asset: string): Picture => ({ asset, zoom: 1, x: 0, y: 0, originalSize: false });

export async function pickDirectory(title: string) {
  return open({ title, directory: true });
}
export async function pickFile(title: string, extensions: string[]) {
  return open({ title, filters: [{ name: extensions.join(' / ').toUpperCase(), extensions }] });
}
export function errorText(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
export async function putAsset(root: string, audio: boolean, source?: string) {
  const path = source ?? await pickFile(audio ? '选择音频' : '选择图片', audio ? ['wav', 'mp3', 'ogg'] : ['png', 'jpg', 'jpeg']);
  return path ? invoke<string>('copy_asset', { root, source: path, audio }) : null;
}
export const baseName = (root: string) => root.split(/[\\/]/).filter(Boolean).at(-1) ?? root;
