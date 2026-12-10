import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const WORKFLOW_PATH = path.resolve(__dirname, '../../../.github/workflows/release.yml');

describe('Release workflow (.github/workflows/release.yml) — Issue #15', () => {
  const raw = fs.readFileSync(WORKFLOW_PATH, 'utf8');

  it('uses explicit macos-14 runner (not macos-latest) with universal-apple-darwin and app,dmg bundles', () => {
    expect(raw).not.toMatch(/platform:\s*macos-latest/);
    expect(raw).toMatch(/platform:\s*macos-14/);
    expect(raw).toMatch(/target:\s*universal-apple-darwin/);
    expect(raw).toMatch(/rust-targets:\s*aarch64-apple-darwin,x86_64-apple-darwin/);
    expect(raw).toMatch(/bundles:\s*"app,dmg"/);
  });

  it('preserves Windows and Linux matrix entries and fail-fast: false', () => {
    expect(raw).toMatch(/fail-fast:\s*false/);
    expect(raw).toMatch(/platform:\s*windows-latest/);
    expect(raw).toMatch(/bundles:\s*"msi,nsis"/);
    expect(raw).toMatch(/platform:\s*ubuntu-latest/);
    expect(raw).toMatch(/bundles:\s*"deb,rpm,appimage"/);
  });

  it('defines explicit timeout-minutes on test (>= 30) and build (>= 60) jobs', () => {
    const matches = [...raw.matchAll(/timeout-minutes:\s*(\d+)/g)].map((m) => Number(m[1]));
    expect(matches.length).toBeGreaterThanOrEqual(2);
    expect(Math.min(...matches)).toBeGreaterThanOrEqual(30);
    expect(Math.max(...matches)).toBeGreaterThanOrEqual(60);
  });

  it('supports workflow_dispatch with optional tag and platform inputs, tag checkout, and conditional matrix filtering', () => {
    expect(raw).toMatch(/workflow_dispatch:/);
    expect(raw).toMatch(/tag:\s*\n\s*description:/);
    expect(raw).toMatch(/platform:\s*\n\s*description:/);
    expect(raw).toMatch(/-\s*all\s*\n\s*-\s*macos\s*\n\s*-\s*windows\s*\n\s*-\s*linux/);

    // Matrix keys and build job filter
    expect(raw).toMatch(/key:\s*macos/);
    expect(raw).toMatch(/key:\s*windows/);
    expect(raw).toMatch(/key:\s*linux/);
    expect(raw).toMatch(/inputs\.platform\s*==\s*'all'.*matrix\.key/);

    // Checkout resolves refs/tags/{0} when inputs.tag is provided (in both test and build)
    const refMatches = raw.match(/format\('refs\/tags\/\{0\}',\s*inputs\.tag\)/g) || [];
    expect(refMatches.length).toBeGreaterThanOrEqual(2);

    // tauri-action resolves tagName/releaseName for workflow_dispatch with inputs.tag
    expect(raw).toMatch(/tagName:.*inputs\.tag/);
    expect(raw).toMatch(/releaseName:.*inputs\.tag/);
  });
});
