#!/usr/bin/env node
/**
 * Generates Tauri v2 `latest.json` updater manifest from a directory of
 * signed desktop release bundles (Windows NSIS .exe, Linux .AppImage/.deb/.rpm).
 *
 * Usage:
 *   node scripts/generate-latest-json.mjs \
 *     --dir release-assets \
 *     --repo 0xhazimura3d/subcraft \
 *     --tag v1.1.0 \
 *     --notes "Release notes..." \
 *     --out release-assets/latest.json
 */

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * Map a signed release bundle filename to its Tauri v2 updater platform keys.
 * Tauri v2 searches `{os}-{arch}-{bundle_type}` first, then `{os}-{arch}`.
 */
export function platformKeysForAsset(filename) {
  if (filename.endsWith('.exe')) {
    return ['windows-x86_64-nsis', 'windows-x86_64'];
  }
  if (filename.endsWith('.AppImage')) {
    return ['linux-x86_64-appimage', 'linux-x86_64'];
  }
  if (filename.endsWith('.deb')) {
    return ['linux-x86_64-deb'];
  }
  if (filename.endsWith('.rpm')) {
    return ['linux-x86_64-rpm'];
  }
  return [];
}

/**
 * Build the `latest.json` payload object from an asset directory.
 */
export function buildLatestManifest({ dir, repo, tag, notes = '', pubDate = new Date().toISOString() }) {
  const version = tag.replace(/^v/i, '');
  if (!version) {
    throw new Error(`Invalid release tag: "${tag}"`);
  }

  const entries = fs.readdirSync(dir).sort();
  const platforms = {};

  for (const filename of entries) {
    if (filename.endsWith('.sig') || filename === 'latest.json') continue;
    const keys = platformKeysForAsset(filename);
    if (keys.length === 0) continue;

    const sigPath = path.join(dir, `${filename}.sig`);
    if (!fs.existsSync(sigPath)) {
      throw new Error(
        `Missing updater signature "${filename}.sig" for "${filename}". Ensure TAURI_SIGNING_PRIVATE_KEY is configured in GitHub Secrets.`
      );
    }

    const signature = fs.readFileSync(sigPath, 'utf8').trim();
    if (!signature) {
      throw new Error(`Empty signature file: "${filename}.sig"`);
    }

    const url = `https://github.com/${repo}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(filename)}`;
    for (const key of keys) {
      platforms[key] = { signature, url };
    }
  }

  if (Object.keys(platforms).length === 0) {
    throw new Error(`No signed updater bundles found in "${dir}".`);
  }

  return {
    version,
    notes: notes.trim(),
    pub_date: pubDate,
    platforms,
  };
}

function parseCliArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg.startsWith('--')) {
      const key = arg.slice(2);
      const val = argv[i + 1];
      if (val === undefined || val.startsWith('--')) {
        out[key] = 'true';
      } else {
        out[key] = val;
        i++;
      }
    }
  }
  return out;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = parseCliArgs(process.argv.slice(2));
  const dir = args.dir || 'release-assets';
  const repo = args.repo || process.env.GITHUB_REPOSITORY;
  const tag = args.tag || process.env.GITHUB_REF_NAME;
  const notes = args.notes ?? process.env.RELEASE_NOTES ?? '';
  const outPath = args.out || path.join(dir, 'latest.json');

  if (!repo) {
    console.error('Error: --repo (or GITHUB_REPOSITORY) is required.');
    process.exit(1);
  }
  if (!tag) {
    console.error('Error: --tag (or GITHUB_REF_NAME) is required.');
    process.exit(1);
  }

  const manifest = buildLatestManifest({ dir, repo, tag, notes });
  fs.writeFileSync(outPath, `${JSON.stringify(manifest, null, 2)}\n`, 'utf8');
  console.log(
    `Generated ${outPath} for v${manifest.version} with platforms: ${Object.keys(manifest.platforms).join(', ')}`
  );
}
