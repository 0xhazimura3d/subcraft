import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  computeDownloadPercent,
  formatReleaseDate,
  formatUpdateBytes,
  formatUpdateError,
  GITHUB_RELEASES_BASE_URL,
  normalizeVersionTag,
  releaseUrlForVersion,
} from '../updater';
import {
  buildLatestManifest,
  platformKeysForAsset,
} from '../../../scripts/generate-latest-json.mjs';

describe('updater helpers', () => {
  it('normalizes version tags and builds GitHub release URLs', () => {
    expect(normalizeVersionTag('1.2.0')).toBe('v1.2.0');
    expect(normalizeVersionTag('v1.2.0')).toBe('v1.2.0');
    expect(normalizeVersionTag('V2.0.1')).toBe('v2.0.1');

    expect(releaseUrlForVersion('1.2.0')).toBe(`${GITHUB_RELEASES_BASE_URL}/tag/v1.2.0`);
    expect(releaseUrlForVersion('v1.2.0')).toBe(`${GITHUB_RELEASES_BASE_URL}/tag/v1.2.0`);
    expect(releaseUrlForVersion('')).toBe(GITHUB_RELEASES_BASE_URL);
  });

  it('computes clamped download percentages safely', () => {
    expect(computeDownloadPercent(0, 100)).toBe(0);
    expect(computeDownloadPercent(50, 100)).toBe(50);
    expect(computeDownloadPercent(150, 100)).toBe(100);
    expect(computeDownloadPercent(50, null)).toBeNull();
    expect(computeDownloadPercent(50, 0)).toBeNull();
  });

  it('formats byte sizes cleanly', () => {
    expect(formatUpdateBytes(0)).toBe('0 B');
    expect(formatUpdateBytes(512)).toBe('512 B');
    expect(formatUpdateBytes(2048)).toBe('2.0 KB');
    expect(formatUpdateBytes(15 * 1024 * 1024)).toBe('15.0 MB');
  });

  it('formats ISO dates and handles invalid inputs', () => {
    expect(formatReleaseDate(null, true)).toBeNull();
    expect(formatReleaseDate('not-a-date', true)).toBeNull();
    expect(formatReleaseDate('2026-12-16T10:00:00Z', true)).toContain('2026');
  });

  it('maps updater errors to friendly English and Arabic messages', () => {
    expect(formatUpdateError(new Error('error sending request for url'), true)).toContain(
      'internet connection'
    );
    expect(formatUpdateError(new Error('error sending request for url'), false)).toContain(
      'الإنترنت'
    );
    expect(formatUpdateError(new Error('minisign signature verify failed'), true)).toContain(
      'signature verification'
    );
    expect(formatUpdateError(new Error('HTTP status 404'), false)).toContain('الإصدارات');
    expect(formatUpdateError(new Error('pkexec cancelled by user'), true)).toContain(
      'Administrator permission'
    );
  });
});

describe('generate-latest-json manifest builder', () => {
  it('maps all desktop bundle formats to Tauri v2 platform keys', () => {
    expect(platformKeysForAsset('SubCraft_1.1.0_x64-setup.exe')).toEqual([
      'windows-x86_64-nsis',
      'windows-x86_64',
    ]);
    expect(platformKeysForAsset('SubCraft_1.1.0_amd64.AppImage')).toEqual([
      'linux-x86_64-appimage',
      'linux-x86_64',
    ]);
    expect(platformKeysForAsset('SubCraft_1.1.0_amd64.deb')).toEqual(['linux-x86_64-deb']);
    expect(platformKeysForAsset('SubCraft-1.1.0-1.x86_64.rpm')).toEqual(['linux-x86_64-rpm']);
    expect(platformKeysForAsset('README.txt')).toEqual([]);
  });

  it('generates a complete multi-platform latest.json manifest from signed bundles', () => {
    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'subcraft-updater-test-'));
    try {
      const files = [
        'SubCraft_1.1.0_x64-setup.exe',
        'SubCraft_1.1.0_amd64.AppImage',
        'SubCraft_1.1.0_amd64.deb',
        'SubCraft-1.1.0-1.x86_64.rpm',
      ];
      for (const file of files) {
        fs.writeFileSync(path.join(tmpDir, file), 'binary-stub');
        fs.writeFileSync(path.join(tmpDir, `${file}.sig`), `sig-for-${file}\n`);
      }

      const manifest = buildLatestManifest({
        dir: tmpDir,
        repo: '0xhazimura3d/subcraft',
        tag: 'v1.1.0',
        notes: '- Added in-app auto-updater\n',
        pubDate: '2026-12-16T12:00:00.000Z',
      });

      expect(manifest.version).toBe('1.1.0');
      expect(manifest.notes).toBe('- Added in-app auto-updater');
      expect(manifest.pub_date).toBe('2026-12-16T12:00:00.000Z');
      expect(Object.keys(manifest.platforms).sort()).toEqual([
        'linux-x86_64',
        'linux-x86_64-appimage',
        'linux-x86_64-deb',
        'linux-x86_64-rpm',
        'windows-x86_64',
        'windows-x86_64-nsis',
      ]);
      expect(manifest.platforms['windows-x86_64-nsis']).toEqual({
        signature: 'sig-for-SubCraft_1.1.0_x64-setup.exe',
        url: 'https://github.com/0xhazimura3d/subcraft/releases/download/v1.1.0/SubCraft_1.1.0_x64-setup.exe',
      });
      expect(manifest.platforms['linux-x86_64-rpm']).toEqual({
        signature: 'sig-for-SubCraft-1.1.0-1.x86_64.rpm',
        url: 'https://github.com/0xhazimura3d/subcraft/releases/download/v1.1.0/SubCraft-1.1.0-1.x86_64.rpm',
      });
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });

  it('throws if a bundle is missing its .sig signature file', () => {
    const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'subcraft-updater-missing-sig-'));
    try {
      fs.writeFileSync(path.join(tmpDir, 'SubCraft_1.1.0_amd64.AppImage'), 'binary-stub');
      expect(() =>
        buildLatestManifest({
          dir: tmpDir,
          repo: '0xhazimura3d/subcraft',
          tag: 'v1.1.0',
        })
      ).toThrow(/Missing updater signature/);
    } finally {
      fs.rmSync(tmpDir, { recursive: true, force: true });
    }
  });
});
