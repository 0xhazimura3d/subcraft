export interface UpdaterPlatformEntry {
  signature: string;
  url: string;
}

export interface LatestManifest {
  version: string;
  notes: string;
  pub_date: string;
  platforms: Record<string, UpdaterPlatformEntry>;
}

export function platformKeysForAsset(filename: string): string[];

export function buildLatestManifest(options: {
  dir: string;
  repo: string;
  tag: string;
  notes?: string;
  pubDate?: string;
}): LatestManifest;
