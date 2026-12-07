// The viewer bundle for liftradar.eu (liftradar's docs/3d-engine-plan.md, step 2): builds
// src/viewer.ts with the core's WebAssembly (vite.viewer.config.ts) into dist-viewer/, with its
// types (viewer/viewer.d.ts), and packs it as viewer.tar.gz.
//   npm run viewer                 build and pack, and say what liftradar's engine.json would pin
//   npm run viewer -- --release    and publish it on liftradar's release viewer-<commit>
// A release is of a commit that's on GitHub, with nothing changed: its tag names it. The engine's
// repo is private for now, so this release is on liftradar's public one, beside its ski tiles (ski-latest),
// where its deploy can download it.
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const web = join(dirname(fileURLToPath(import.meta.url)), '..');
const REPO = 'mironiasty/liftradar';
const release = process.argv.includes('--release');
const run = (cmd, args, opts = {}) => execFileSync(cmd, args, { cwd: web, encoding: 'utf8', ...opts });

const commit = run('git', ['rev-parse', '--short=12', 'HEAD']).trim();
if (release) {
  if (run('git', ['status', '--porcelain']).trim()) throw new Error('viewer: commit everything first, a release is of a commit');
  run('git', ['fetch', '-q', 'origin']);
  if (!run('git', ['branch', '-r', '--contains', 'HEAD']).trim()) throw new Error('viewer: push the commit first');
}

run('npm', ['run', 'wasm', '--silent'], { stdio: 'inherit' });
run('npx', ['vite', 'build', '-c', 'vite.viewer.config.ts'], { stdio: 'inherit' });
const out = join(web, 'dist-viewer');
copyFileSync(join(web, 'viewer/viewer.d.ts'), join(out, 'viewer.d.ts'));
const files = readdirSync(out).sort();
// No owner or macOS extras in the archive: liftradar pins its sha256, not how it was made.
run('tar', ['-czf', join(web, 'viewer.tar.gz'), '--no-xattrs', '--uid', '0', '--gid', '0', '-C', out, ...files], {
  env: { ...process.env, COPYFILE_DISABLE: '1' },
});
const sha256 = createHash('sha256')
  .update(readFileSync(join(web, 'viewer.tar.gz')))
  .digest('hex');
const tag = `viewer-${commit}`;
const pin = { tag, sha256 };
console.log(`viewer.tar.gz: ${files.join(', ')}`);

if (release) {
  run(
    'gh',
    [
      'release',
      'create',
      tag,
      `${join(web, 'viewer.tar.gz')}#viewer.tar.gz`,
      '-R',
      REPO,
      // A pre-release, never the repo's "Latest": that stays the ski tiles' (--latest=false isn't kept).
      '--prerelease',
      '--title',
      `Viewer ${commit}`,
      '--notes',
      `TrailRider's resort viewer (its web/src/viewer.ts) at ${commit}, for 3d.html. Pin it in engine.json:\n\n\`\`\`json\n${JSON.stringify(pin, null, 2)}\n\`\`\``,
    ],
    { stdio: 'inherit' },
  );
}
console.log(`engine.json${release ? '' : ' (once released with --release)'}:\n${JSON.stringify(pin, null, 2)}`);
